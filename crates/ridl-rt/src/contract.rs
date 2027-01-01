//! Identity, and the interaction descriptors generated code writes.
//!
//! A descriptor is a zero-sized marker type with constants. The descriptors
//! are the per-member form of the ordinal table of ADR-0013 decision 3,
//! extended with the interface number and the catalog hash.
//!
//! Three computations read a member's timing from the descriptors: its call
//! deadline ([`Member::call_deadline`]), its rate floor
//! ([`Member::rate_floor`]) and its staleness bound
//! ([`Member::staleness_bound`]).
//!
//! The size table of an interface in one encoding is [`Sizes`], which
//! generated code implements once per interface per codec; [`reservation`]
//! and [`table_budget`] read it.

use core::fmt;
use core::marker::PhantomData;

use crate::encoding::Encoding;
use crate::sample::Duration;

/// A member's ordinal: its position in the interface body, counted from 1
/// (ridl §11). An ordinal is never 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Ordinal(pub u32);

/// An interface's number in its catalog: the number the lock file froze, or a
/// provisional number. An interface number is never 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct InterfaceNo(pub u32);

/// An instance number: positive in production, with debug identities available
/// only under the `debug` feature.
///
/// The twin of N is -N, and the listener is `i32::MIN`.
///
/// The field is private so construction always checks the production range.
///
/// ```compile_fail,E0423
/// use ridl_rt::contract::InstanceNo;
/// let _ = InstanceNo(-1);
/// ```
#[cfg_attr(
    not(feature = "debug"),
    doc = r#"
The listener is unavailable without the `debug` feature.

```compile_fail,E0599
use ridl_rt::contract::InstanceNo;
let _ = InstanceNo::LISTENER;
```

Creating a twin requires the `debug` feature.

```compile_fail,E0599
use ridl_rt::contract::InstanceNo;
let _ = InstanceNo::new(1).unwrap().twin();
```

Testing for a twin requires the `debug` feature.

```compile_fail,E0599
use ridl_rt::contract::InstanceNo;
let _ = InstanceNo::new(1).unwrap().is_twin();
```

Testing for the listener requires the `debug` feature.

```compile_fail,E0599
use ridl_rt::contract::InstanceNo;
let _ = InstanceNo::new(1).unwrap().is_listener();
```
"#
)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct InstanceNo(i32);

impl InstanceNo {
    /// The debug listener, which observes every catalog of its machine.
    #[cfg(feature = "debug")]
    pub const LISTENER: Self = Self(i32::MIN);

    /// The debug twin of a positive instance, or `None` for a twin or listener.
    #[cfg(feature = "debug")]
    pub const fn twin(self) -> Option<Self> {
        if self.0 > 0 {
            Some(Self(-self.0))
        } else {
            None
        }
    }

    /// Whether this number is a debug twin, excluding the listener.
    #[cfg(feature = "debug")]
    pub const fn is_twin(self) -> bool {
        self.0 < 0 && self.0 != i32::MIN
    }

    /// Whether this number is the debug listener.
    #[cfg(feature = "debug")]
    pub const fn is_listener(self) -> bool {
        self.0 == i32::MIN
    }

    /// A positive instance number, or `None` for zero and negative numbers.
    pub const fn new(n: i32) -> Option<Self> {
        if n > 0 {
            Some(Self(n))
        } else {
            None
        }
    }

    /// The signed instance number.
    pub const fn get(self) -> i32 {
        self.0
    }
}

/// The catalog hash: SHA-256 over the catalog's interfaces, their numbers, and
/// the types they reach.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CatalogHash(pub [u8; 32]);

/// The hash of one interface, including its nested instances.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct InterfaceHash(pub [u8; 32]);

/// A catalog: the interfaces of one unit — one package manifest and the
/// source packages in its directory tree.
///
/// Two `CatalogRef`s are equal only when both the names and the hashes are
/// equal, because two units with the same contents can have the same hash.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CatalogRef {
    /// The unit name.
    pub name: &'static str,
    /// The catalog hash.
    pub hash: CatalogHash,
}

/// The five interaction kinds of the language.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    /// A `signal`.
    Signal = 1,
    /// An `event`.
    Event = 2,
    /// A `command`.
    Command = 3,
    /// A `query`.
    Query = 4,
    /// A `fixed`.
    Fixed = 5,
}

/// The default ceiling of a `signal` and an `event`, in bytes of encoded
/// payload: one 4,096-byte page minus 256 bytes of header (ADR-0030 decision
/// 16).
///
/// The three ceilings are values of the catalog rule, exported so that a
/// transport resolves the limit of a member whose descriptor row carries
/// none; a member's limit is the one a `[limits.interaction]` entry gives it,
/// else the default ceiling of its kind. They are not a guard of a codec: no
/// `encode` or `verify` compares a length with them. The checker holds the
/// same values in `ridl_core::limits`, and a test keeps the two equal.
pub const SIGNAL_EVENT_CEILING: usize = 3_840;

/// The default ceiling of a `command` and a `query`, in bytes of encoded
/// payload: four 4,096-byte pages minus 256 bytes of header (ADR-0030
/// decision 16). See [`SIGNAL_EVENT_CEILING`].
pub const CALL_CEILING: usize = 16_128;

/// The default ceiling of a `fixed`, in bytes of encoded payload: sixteen
/// 4,096-byte pages minus 256 bytes of header (ADR-0030 decision 16). See
/// [`SIGNAL_EVENT_CEILING`].
pub const FIXED_CEILING: usize = 65_280;

/// The default ceiling of an interaction of `kind`, in bytes of encoded
/// payload (ADR-0030 decision 16): the limit of a member that no
/// `[limits.interaction]` entry gives one.
pub const fn default_ceiling(kind: Kind) -> usize {
    match kind {
        Kind::Signal | Kind::Event => SIGNAL_EVENT_CEILING,
        Kind::Command | Kind::Query => CALL_CEILING,
        Kind::Fixed => FIXED_CEILING,
    }
}

/// An interface's descriptor.
pub trait Interface {
    /// The hash of the interface's own contract, its nested instances included.
    /// `None` in code generated before interface hashes existed. A comparison must never treat two `None` values as equal.
    const HASH: Option<InterfaceHash> = None;
    /// The catalog the interface belongs to.
    const CATALOG: &'static CatalogRef;
    /// The interface number in that catalog.
    const NUMBER: InterfaceNo;
    /// `true` when the number is provisional, not yet frozen in the lock file.
    const PROVISIONAL: bool;
    /// The interface name.
    const NAME: &'static str;
    /// The members, in ordinal order. A reserved ordinal has no row, so the
    /// index of a row is not its ordinal minus one.
    const MEMBERS: &'static [Member];
    /// The instances of the interface's nested members, in the order of the
    /// catalog rows; empty for an interface without one.
    const NESTED: &'static [NestedInstance] = &[];
}

/// One instance of a nested interface member: the catalog row the instance
/// has, beside the row of the interface that declares the member.
///
/// An instance has its own interface number, and its members are the members
/// of the nested interface, so a port reaches a member of an instance by the
/// instance number and the member's ordinal.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct NestedInstance {
    /// The instance's interface number in the catalog.
    pub number: InterfaceNo,
    /// The name of the instance's catalog row.
    pub name: &'static str,
    /// The members of the nested interface, which is
    /// [`Interface::MEMBERS`] of that interface.
    pub members: &'static [Member],
}

impl NestedInstance {
    /// Builds the descriptor of one instance.
    pub const fn new(number: InterfaceNo, name: &'static str, members: &'static [Member]) -> Self {
        Self {
            number,
            name,
            members,
        }
    }
}

/// A nested member of an interface: the descriptor that generated code
/// implements once for each nested member.
pub trait NestedMember {
    /// The interface that declares the member.
    type Outer: Interface;
    /// The interface that the member nests.
    type Iface: Interface;
    /// The interface numbers of the instances, in index order. The named form
    /// has one.
    const INSTANCES: &'static [InterfaceNo];
}

/// One instance of the nested member `N`.
///
/// A value always holds a number from [`NestedMember::INSTANCES`] of `N`: the
/// type has no public field and no constructor other than [`Instance::new`].
pub struct Instance<N: NestedMember> {
    number: InterfaceNo,
    member: PhantomData<fn() -> N>,
}

impl<N: NestedMember> Instance<N> {
    /// The instance `index`, or `None` for an index of `N::INSTANCES.len()` or
    /// more.
    pub const fn new(index: usize) -> Option<Self> {
        if index < N::INSTANCES.len() {
            Some(Self {
                number: N::INSTANCES[index],
                member: PhantomData,
            })
        } else {
            None
        }
    }

    /// The interface number of the instance.
    pub const fn number(self) -> InterfaceNo {
        self.number
    }
}

// Written by hand: a derive would require `N` to implement the trait.
impl<N: NestedMember> Clone for Instance<N> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<N: NestedMember> Copy for Instance<N> {}

impl<N: NestedMember> fmt::Debug for Instance<N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Instance").field(&self.number).finish()
    }
}

/// An interaction's descriptor: the part every kind has.
pub trait Interaction {
    /// The interface that declares the interaction.
    type Iface: Interface;
    /// The interaction's row in `Iface::MEMBERS`.
    const MEMBER: &'static Member;
    /// The index of `MEMBER` in `Iface::MEMBERS`, which is also the
    /// interaction's row in every size table of the interface
    /// ([`Sizes::RESERVATIONS`]), so a row is reached without a scan.
    const ROW: usize;
}

/// The size table of an interface in encoding `E`: what a face and a runtime
/// need to hold one table of calls in flight, or one payload whose type is
/// not known before it is read, in that encoding.
///
/// Generated code implements it once per interface per codec the package
/// carries. Every number derives from
/// [`Payload::MAX_SIZE`](crate::payload::Payload::MAX_SIZE), which is the one
/// source of a payload's bound, so a table cannot drift from its codec. An
/// encoding the package does not carry has no table, so naming it is a
/// compile error at the call site (`Cabin: Sizes<Podbuf>` is not satisfied
/// when the package's manifest does not name `podbuf` among its encodings),
/// not a run-time error.
///
/// Two buffers are interface-wide because the face fills them before it
/// knows the payload type: a server reads a claim into one buffer and then
/// matches the ordinal, and
/// [`EventSource::next`](crate::port::EventSource::next) writes one
/// occurrence of any subscribed event into a buffer and reports its ordinal
/// afterwards. Each has an associated type here, because a generic array
/// length is not expressible on stable Rust and generic code must be able to
/// name the buffer.
pub trait Sizes<E: Encoding>: Interface {
    /// Row `i` is the bytes one in-flight instance of `MEMBERS[i]` reserves:
    /// the sum of `MAX_SIZE` over the member's payloads — one payload for most
    /// kinds, the request and then the reply for a `query`, none for a
    /// `fixed`, whose row is `0` because a fixed value is never in flight.
    /// The rows are parallel to [`Interface::MEMBERS`].
    ///
    /// The codegen model's `Interaction.reservation` and
    /// `Interface.table_budget` count a `fixed` member as `0` for the same
    /// reason, so the two sums give the same number for every interface.
    const RESERVATIONS: &'static [u64];
    /// The largest `MAX_SIZE` over the argument and reply payloads of the
    /// interface's commands and queries, and over the `MAX_BUFFER_SIZE` of
    /// each interface it nests ([`Interface::NESTED`]); `0` when there is
    /// none. The outer interface's claim buffer receives the calls of its
    /// instances too.
    const MAX_BUFFER_SIZE: usize;
    /// The largest `MAX_SIZE` over the interface's event payloads, and over
    /// the `EVENT_SOURCE_BUFFER_SIZE` of each interface it nests; `0` when
    /// there is none. The outer interface's event buffer receives the events
    /// of its instances too.
    const EVENT_SOURCE_BUFFER_SIZE: usize;
    /// `[u8; Self::MAX_BUFFER_SIZE]`: the server's claim buffer, which
    /// receives a call before its member is known.
    type ClaimBuffer: AsRef<[u8]> + AsMut<[u8]> + Copy;
    /// `[u8; Self::EVENT_SOURCE_BUFFER_SIZE]`: the client's next-event
    /// buffer, which `EventSource::next` fills before the event is known.
    type EventBuffer: AsRef<[u8]> + AsMut<[u8]> + Copy;
    /// A zeroed `ClaimBuffer`.
    const CLAIM_BUFFER: Self::ClaimBuffer;
    /// A zeroed `EventBuffer`.
    const EVENT_BUFFER: Self::EventBuffer;
}

/// The bytes one in-flight instance of interaction `X` reserves in encoding
/// `E`: its row ([`Interaction::ROW`]) of the interface's size table
/// ([`Sizes::RESERVATIONS`]).
///
/// Infallible: a row exists for every member, because a codec is emitted for
/// every payload type of the package or the build fails. A `const fn`, so a
/// runtime may size a static table from it.
pub const fn reservation<X, E>() -> u64
where
    X: Interaction,
    X::Iface: Sizes<E>,
    E: Encoding,
{
    <X::Iface as Sizes<E>>::RESERVATIONS[X::ROW]
}

/// The in-flight byte budget of interface `I`'s table in encoding `E`: the
/// sum of its rows ([`Sizes::RESERVATIONS`]), saturating. A table serving
/// several interfaces adds the budget of each.
///
/// Infallible, for the reason [`reservation`] gives. A `const fn`, so a
/// runtime whose set of interfaces is known statically sizes a `static` table
/// from it at compile time, with no allocator.
pub const fn table_budget<I: Sizes<E>, E: Encoding>() -> u64 {
    let rows = I::RESERVATIONS;
    let mut total: u64 = 0;
    let mut i = 0;
    while i < rows.len() {
        total = total.saturating_add(rows[i]);
        i += 1;
    }
    total
}

/// A `signal` (ridl §4).
pub trait Signal: Interaction {
    /// The value type.
    type Payload;
    /// The channel's init value (ridl §4.4).
    fn init() -> Self::Payload;
}

/// An `event` (ridl §5).
pub trait Event: Interaction {
    /// The occurrence type.
    type Payload;
}

/// A `fixed` (ridl §8).
pub trait Fixed: Interaction {
    /// The provisioned value type.
    type Payload;
}

/// A `command` (ridl §6).
pub trait Command: Interaction {
    /// The argument type.
    type Args;
    /// Evaluates the command's `require` clauses. `Ok` when every clause is
    /// true or the command declares none. `Err` when a clause is false, which
    /// the provider reports as
    /// [`Contract::PreconditionFailed`](crate::error::Contract::PreconditionFailed).
    #[allow(
        clippy::result_unit_err,
        reason = "the failing method decides the contract error, so the error carries no value"
    )]
    fn require(args: &Self::Args) -> Result<(), ()>;
}

/// A `query` (ridl §7).
pub trait Query: Interaction {
    /// The argument type.
    type Args;
    /// The reply type.
    type Reply;
    /// Evaluates the query's `require` clauses. `Ok` when every clause is
    /// true or the query declares none. `Err` when a clause is false, which
    /// the provider reports as
    /// [`Contract::PreconditionFailed`](crate::error::Contract::PreconditionFailed).
    #[allow(
        clippy::result_unit_err,
        reason = "the failing method decides the contract error, so the error carries no value"
    )]
    fn require(args: &Self::Args) -> Result<(), ()>;
    /// Evaluates the query's `ensure` clauses. `Ok` when every clause is true
    /// or the query declares none. `Err` when a clause is false, which the
    /// provider reports as
    /// [`Contract::ContractBroken`](crate::error::Contract::ContractBroken).
    #[allow(
        clippy::result_unit_err,
        reason = "the failing method decides the contract error, so the error carries no value"
    )]
    fn ensure(args: &Self::Args, reply: &Self::Reply) -> Result<(), ()>;
}

/// One member of an interface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Member {
    /// The member's ordinal.
    pub ordinal: Ordinal,
    /// The member's kind.
    pub kind: Kind,
    /// The member's name.
    pub name: &'static str,
    /// The member's timing, as the IR resolved it. `None` when the IR carries
    /// no timing: a `fixed`, or a `command` or `query` in a catalog built
    /// before commands and queries took a default response bound.
    pub timing: Option<Timing>,
    /// One entry per payload: two for a `query` (the request, then the
    /// reply), one for every other kind. A `fixed` has its one entry here
    /// although its row of [`Sizes::RESERVATIONS`] is `0`.
    pub payloads: &'static [PayloadInfo],
    /// One entry per stream of the member, in ascending [`StreamNo`]. A
    /// member with no stream has an empty slice.
    pub streams: &'static [StreamInfo],
}

impl Member {
    /// The call deadline: the `max` of the member's `timing`, which on a
    /// `command` or a `query` is the response bound (ridl §9.3).
    ///
    /// A `command` or a `query` in a catalog built by this version always has
    /// a `max`: an untimed member takes the package's default response bound
    /// (ridl §9.1). `None` remains for a catalog built before that default
    /// existed, where such a member has no timing or a timing without `max`.
    /// This function takes no position on what a caller does with `None`.
    ///
    /// The function reads `max` whatever the member's `kind`. On a `signal`
    /// `max` is the staleness bound (twice the period under a strict period,
    /// see [`Timing::staleness_bound`]) and on an `event` the time to live
    /// (ridl §9), neither of which is a call deadline, so call it on a
    /// `command` or a `query`.
    pub fn call_deadline(&self) -> Option<Duration> {
        self.timing.and_then(|timing| timing.max)
    }

    /// The rate floor of the member's `timing` ([`Timing::rate_floor`]).
    /// `None` when the member has no timing (see [`Member::timing`]) or when
    /// its timing declares no `min`.
    pub const fn rate_floor(&self) -> Option<Duration> {
        match self.timing {
            Some(timing) => timing.rate_floor(),
            None => None,
        }
    }

    /// The staleness bound of the member's `timing`
    /// ([`Timing::staleness_bound`]): `max`, or twice the period under a
    /// strict period. `None` when the member has no timing (see
    /// [`Member::timing`]) or when its timing declares no `max`.
    pub const fn staleness_bound(&self) -> Option<Duration> {
        match self.timing {
            Some(timing) => timing.staleness_bound(),
            None => None,
        }
    }

    /// The staleness bound of the member's `timing` with a consumer's
    /// `tolerance` added ([`Timing::staleness_bound_with`]). `None` when the
    /// member has no timing (see [`Member::timing`]) or when its timing
    /// declares no `max`. With [`Tolerance::EXACT`] the result is that of
    /// [`Member::staleness_bound`].
    pub const fn staleness_bound_with(&self, tolerance: &Tolerance) -> Option<Duration> {
        match self.timing {
            Some(timing) => timing.staleness_bound_with(tolerance),
            None => None,
        }
    }
}

/// The form of a timing annotation (ridl §9).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimingMode {
    /// `@Xms`: a strict period, on a signal only (ridl §9.2).
    StrictPeriodic,
    /// `@[min..max]`, where either side may be absent. A signal or event with
    /// no annotation takes the default range of ridl §9.1, which is this mode
    /// too: a descriptor never reports an untimed member.
    Range,
}

/// A member's timing (ridl §9).
///
/// `max` is the staleness bound of a signal, the time to live of an event, and
/// the response bound of a call. Under a strict period the staleness bound is
/// twice `max` ([`Timing::staleness_bound`]).
///
/// Under `StrictPeriodic`, `min` and `max` both hold the period.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timing {
    /// The form of the annotation.
    pub mode: TimingMode,
    /// The lower bound. `None` when the IR leaves it unset.
    pub min: Option<Duration>,
    /// The upper bound. `None` when the IR leaves it unset.
    pub max: Option<Duration>,
}

impl Timing {
    /// The rate floor: `min`, the shortest interval between two publications
    /// of a signal or two raises of an event (ridl §9). `None` when the range
    /// declares no lower bound, as in `@[..2s]`. Under `StrictPeriodic` it is
    /// the period.
    ///
    /// The function reads `min` whatever the member's kind; on a `command` or
    /// a `query`, `min` is the interval a caller keeps between two calls.
    pub const fn rate_floor(&self) -> Option<Duration> {
        self.min
    }

    /// The staleness bound: the longest a signal's value stays fresh without
    /// a new publication (ridl §9). `None` when `max` is absent, as in
    /// `@[200ms..]`.
    ///
    /// Under `Range` it is `max`. Under `StrictPeriodic` it is twice the
    /// period, so that a consumer tolerates one lost sample before it reports
    /// the value stale; the doubling saturates at the end of the `i64` range.
    ///
    /// The function reads `max` whatever the member's kind; on an `event`
    /// `max` is the time to live, and on a `command` or a `query` it is the
    /// response bound, which [`Member::call_deadline`] reads.
    pub const fn staleness_bound(&self) -> Option<Duration> {
        match (self.mode, self.max) {
            (TimingMode::StrictPeriodic, Some(period)) => {
                Some(Duration(period.0.saturating_mul(2)))
            }
            (_, max) => max,
        }
    }

    /// The staleness bound with a consumer's `tolerance` added.
    ///
    /// With `max` the declared upper bound (the period under a strict
    /// period) and `allowance` the larger of the tolerance's allowance ratio
    /// times `max` and its allowance floor: under `Range` the bound is
    /// `max + allowance`, and under `StrictPeriodic` it is the tolerance's
    /// periodic factor times the period, plus `allowance`. `None` when the
    /// timing declares no `max`. The products and the sum saturate at the ends
    /// of the `i64` range. With [`Tolerance::EXACT`] the result is that of
    /// [`Timing::staleness_bound`].
    pub const fn staleness_bound_with(&self, tolerance: &Tolerance) -> Option<Duration> {
        let Some(max) = self.max else {
            return None;
        };
        let max = max.0 as i128;
        let ratio_part = max * tolerance.ratio_milli as i128 / 1000;
        let floor = tolerance.floor_us as i128;
        let allowance = if ratio_part > floor {
            ratio_part
        } else {
            floor
        };
        let base = match self.mode {
            TimingMode::Range => max,
            TimingMode::StrictPeriodic => max * tolerance.factor_milli as i128 / 1000,
        };
        let sum = base + allowance;
        let clamped = if sum > i64::MAX as i128 {
            i64::MAX
        } else if sum < i64::MIN as i128 {
            i64::MIN
        } else {
            sum as i64
        };
        Some(Duration(clamped))
    }
}

/// What a consumer adds to the staleness bound of a signal.
///
/// The allowance is the larger of the allowance ratio times `max` and the
/// allowance floor, where `max` is the declared upper bound (the period under
/// a strict period). A range bound becomes `max + allowance`. A strict bound
/// becomes the periodic factor times the period, plus the allowance. The bound
/// is read through [`Timing::staleness_bound_with`],
/// [`Member::staleness_bound_with`] and
/// [`Freshness::of_with`](crate::sample::Freshness::of_with).
///
/// The ratio and the factor are stored in thousandths and the floor in
/// microseconds, so the type is `Eq` and the arithmetic is exact. A setter
/// refuses a negative ratio, a negative floor, a value that is not finite, and
/// a factor below 1. A ratio or a factor above 4 294 967.295 is stored as that
/// limit, the largest value of `u32` thousandths.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tolerance {
    ratio_milli: u32,
    floor_us: i64,
    factor_milli: u32,
}

impl Tolerance {
    /// Allowance ratio 0.10, allowance floor 10 ms and periodic factor 2.
    pub const DEFAULT: Tolerance = Tolerance {
        ratio_milli: 100,
        floor_us: 10_000,
        factor_milli: 2000,
    };

    /// No allowance and periodic factor 2: the bound of the contract alone,
    /// which [`Timing::staleness_bound`] returns.
    pub const EXACT: Tolerance = Tolerance {
        ratio_milli: 0,
        floor_us: 0,
        factor_milli: 2000,
    };

    /// Sets the allowance ratio, rounded to the nearest thousandth.
    ///
    /// Refuses a value that is not a number or is infinite
    /// ([`ToleranceError::NotFinite`]), and a negative value
    /// ([`ToleranceError::NegativeRatio`]).
    pub fn allowance_ratio(self, ratio: f32) -> Result<Self, ToleranceError> {
        if !ratio.is_finite() {
            return Err(ToleranceError::NotFinite);
        }
        if ratio < 0.0 {
            return Err(ToleranceError::NegativeRatio);
        }
        Ok(Self {
            ratio_milli: (ratio * 1000.0 + 0.5) as u32,
            ..self
        })
    }

    /// Sets the allowance floor.
    ///
    /// Refuses a negative duration ([`ToleranceError::NegativeFloor`]).
    pub fn allowance_floor(self, floor: Duration) -> Result<Self, ToleranceError> {
        if floor.0 < 0 {
            return Err(ToleranceError::NegativeFloor);
        }
        Ok(Self {
            floor_us: floor.0,
            ..self
        })
    }

    /// Sets the periodic factor, rounded to the nearest thousandth.
    ///
    /// Refuses a value that is not a number or is infinite
    /// ([`ToleranceError::NotFinite`]), and a value whose rounded form is
    /// below 1 ([`ToleranceError::FactorBelowOne`]), because a healthy
    /// periodic signal would then be stale before each sample.
    pub fn periodic_factor(self, factor: f32) -> Result<Self, ToleranceError> {
        if !factor.is_finite() {
            return Err(ToleranceError::NotFinite);
        }
        if factor < 0.0 {
            return Err(ToleranceError::FactorBelowOne);
        }
        let milli = (factor * 1000.0 + 0.5) as u32;
        if milli < 1000 {
            return Err(ToleranceError::FactorBelowOne);
        }
        Ok(Self {
            factor_milli: milli,
            ..self
        })
    }
}

/// Why a [`Tolerance`] setter refused a value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ToleranceError {
    /// The allowance ratio is negative.
    NegativeRatio,
    /// The allowance floor is negative.
    NegativeFloor,
    /// The periodic factor, rounded to the nearest thousandth, is below 1.
    FactorBelowOne,
    /// The ratio or the factor is not a number, or is infinite.
    NotFinite,
}

impl core::fmt::Display for ToleranceError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(match self {
            ToleranceError::NegativeRatio => "the allowance ratio is negative",
            ToleranceError::NegativeFloor => "the allowance floor is negative",
            ToleranceError::FactorBelowOne => "the periodic factor is below 1",
            ToleranceError::NotFinite => "the value is not a finite number",
        })
    }
}

#[cfg(feature = "std")]
impl std::error::Error for ToleranceError {}

/// One payload of a member.
///
/// A payload's size in an encoding is not here: it is the member's row of the
/// interface's size table ([`Sizes::RESERVATIONS`]), which derives from the
/// payload type's own `MAX_SIZE` for that encoding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PayloadInfo {
    /// The payload type's name.
    pub type_name: &'static str,
}

/// The number of a stream on its call (ridl §12).
///
/// A stream is numbered on the call, so a call may declare several stream
/// parameters. `0` names the reply stream
/// ([`REPLY_STREAM`](crate::port::REPLY_STREAM)); `k` from `1` names the
/// `k`-th stream parameter, counting only the stream parameters, in
/// declaration order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StreamNo(pub u8);

/// The form of a stream (ridl §12).
///
/// A member with no stream has no form: its [`Member::streams`] is empty.
/// The enum is `#[non_exhaustive]`, because generated code only constructs
/// it, so a later form is not a breaking change.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StreamForm {
    /// A stream of elements of a named type: `<T>`.
    Elements,
    /// A stream of bytes: `<bytes>`.
    Bytes,
    /// A stream of text: `<string>`.
    Text,
}

/// One stream of a member.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StreamInfo {
    /// The stream's number on the call.
    pub no: StreamNo,
    /// The stream's form.
    pub form: StreamForm,
    /// The canonical name of the element type under [`StreamForm::Elements`];
    /// `""` under [`StreamForm::Bytes`] and [`StreamForm::Text`].
    pub element: &'static str,
}

#[cfg(test)]
mod tests {
    use super::{CatalogHash, CatalogRef, Interface, InterfaceNo, Kind};
    use crate::contract::{Member, Ordinal, Timing, TimingMode};
    use crate::sample::Duration;

    fn timing(min: Option<i64>, max: Option<i64>) -> Timing {
        Timing {
            mode: TimingMode::Range,
            min: min.map(Duration),
            max: max.map(Duration),
        }
    }

    fn member(kind: Kind, timing: Option<Timing>) -> Member {
        Member {
            ordinal: Ordinal(1),
            kind,
            name: "member",
            timing,
            payloads: &[],
            streams: &[],
        }
    }

    /// An interface that declares no nested member.
    struct Plain;

    static PLAIN_CATALOG: CatalogRef = CatalogRef {
        name: "plain",
        hash: CatalogHash([3; 32]),
    };

    impl Interface for Plain {
        const CATALOG: &'static CatalogRef = &PLAIN_CATALOG;
        const NUMBER: InterfaceNo = InterfaceNo(1);
        const PROVISIONAL: bool = false;
        const NAME: &'static str = "Plain";
        const MEMBERS: &'static [Member] = &[];
    }

    #[test]
    fn an_interface_has_no_nested_instance_by_default() {
        assert_eq!(Plain::HASH, None);
        assert!(<Plain as Interface>::NESTED.is_empty());
    }

    #[test]
    fn the_rate_floor_is_min_and_a_range_staleness_bound_is_max() {
        let both = timing(Some(100_000), Some(1_000_000));
        assert_eq!(both.rate_floor(), Some(Duration(100_000)));
        assert_eq!(both.staleness_bound(), Some(Duration(1_000_000)));
        let floor_only = timing(Some(200_000), None);
        assert_eq!(floor_only.rate_floor(), Some(Duration(200_000)));
        assert_eq!(floor_only.staleness_bound(), None);
        let bound_only = timing(None, Some(2_000_000));
        assert_eq!(bound_only.rate_floor(), None);
        assert_eq!(bound_only.staleness_bound(), Some(Duration(2_000_000)));
    }

    #[test]
    fn a_strict_period_doubles_the_staleness_bound() {
        let strict = Timing {
            mode: TimingMode::StrictPeriodic,
            min: Some(Duration(10_000)),
            max: Some(Duration(10_000)),
        };
        assert_eq!(strict.rate_floor(), Some(Duration(10_000)));
        assert_eq!(strict.staleness_bound(), Some(Duration(20_000)));
        assert_eq!(
            timing(None, Some(500_000)).staleness_bound(),
            Some(Duration(500_000))
        );
    }

    #[test]
    fn a_member_reads_its_bounds_from_its_timing() {
        let signal = member(Kind::Signal, Some(timing(Some(20_000), Some(100_000))));
        assert_eq!(signal.rate_floor(), Some(Duration(20_000)));
        assert_eq!(signal.staleness_bound(), Some(Duration(100_000)));
        let fixed = member(Kind::Fixed, None);
        assert_eq!(fixed.rate_floor(), None);
        assert_eq!(fixed.staleness_bound(), None);
        // A one-sided timing, on a kind other than a signal: each accessor
        // reads its own side and does not fall back to the other.
        let floor_only = member(Kind::Command, Some(timing(Some(20_000), None)));
        assert_eq!(floor_only.rate_floor(), Some(Duration(20_000)));
        assert_eq!(floor_only.staleness_bound(), None);
        let bound_only = member(Kind::Event, Some(timing(None, Some(500_000))));
        assert_eq!(bound_only.rate_floor(), None);
        assert_eq!(bound_only.staleness_bound(), Some(Duration(500_000)));
    }

    #[test]
    fn the_bounds_are_usable_in_a_const_item() {
        const SIGNAL: Member = Member {
            ordinal: Ordinal(1),
            kind: Kind::Signal,
            name: "member",
            timing: Some(Timing {
                mode: TimingMode::StrictPeriodic,
                min: Some(Duration(10_000)),
                max: Some(Duration(10_000)),
            }),
            payloads: &[],
            streams: &[],
        };
        const FLOOR: Option<Duration> = SIGNAL.rate_floor();
        const BOUND: Option<Duration> = SIGNAL.staleness_bound();
        const PERIOD: Option<core::time::Duration> = match FLOOR {
            Some(floor) => floor.to_core(),
            None => None,
        };
        assert_eq!(FLOOR, Some(Duration(10_000)));
        assert_eq!(BOUND, Some(Duration(20_000)));
        assert_eq!(PERIOD, Some(core::time::Duration::from_millis(10)));
    }

    #[test]
    fn catalog_refs_are_equal_only_when_name_and_hash_are_equal() {
        let base = CatalogRef {
            name: "vehicle",
            hash: CatalogHash([1; 32]),
        };
        let same = CatalogRef {
            name: "vehicle",
            hash: CatalogHash([1; 32]),
        };
        let other_hash = CatalogRef {
            name: "vehicle",
            hash: CatalogHash([2; 32]),
        };
        let other_name = CatalogRef {
            name: "cabin",
            hash: CatalogHash([1; 32]),
        };
        assert_eq!(base, same);
        assert_ne!(base, other_hash);
        assert_ne!(base, other_name);
    }

    #[test]
    fn each_kind_has_its_default_ceiling() {
        use super::{default_ceiling, CALL_CEILING, FIXED_CEILING, SIGNAL_EVENT_CEILING};
        assert_eq!(SIGNAL_EVENT_CEILING, 4_096 - 256);
        assert_eq!(CALL_CEILING, 4 * 4_096 - 256);
        assert_eq!(FIXED_CEILING, 16 * 4_096 - 256);
        assert_eq!(default_ceiling(Kind::Signal), 3_840);
        assert_eq!(default_ceiling(Kind::Event), 3_840);
        assert_eq!(default_ceiling(Kind::Command), 16_128);
        assert_eq!(default_ceiling(Kind::Query), 16_128);
        assert_eq!(default_ceiling(Kind::Fixed), 65_280);
    }

    #[test]
    fn kind_values_are_the_language_order_from_one() {
        assert_eq!(Kind::Signal as u8, 1);
        assert_eq!(Kind::Event as u8, 2);
        assert_eq!(Kind::Command as u8, 3);
        assert_eq!(Kind::Query as u8, 4);
        assert_eq!(Kind::Fixed as u8, 5);
    }
}

//! The member table of a catalog: which interactions it holds, under which
//! kind, with which bound, and with which payload limit.
//!
//! An entry also records whether its timing is a strict period (`@Xms`). A
//! table built with `new` and `insert` alone marks no entry, so a strict signal
//! has a staleness bound of `max`; `set_strict_period`, or `from_descriptor`
//! with the `descriptor` feature, marks it and makes the bound `2 × max`.

use std::collections::BTreeMap;
use std::time::Duration;

use ridl_rt::contract::{CatalogHash, InterfaceNo, Kind, Ordinal, Timing, TimingMode, Tolerance};
use ridl_rt::sample::Duration as SampleDuration;

use crate::frame::Target;

/// The members of one catalog, as the server needs them to refuse an
/// interaction the catalog does not hold (frame specification §6.4).
///
/// The table names its unit and carries the catalog hash, so that
/// [`Described::new`](super::Described::new) can check it against the ports
/// it is paired with. Each entry maps an interface number and an ordinal to
/// the member's kind, its `max` bound and its payload limit, the largest
/// number of payload bytes the member carries in either direction: the
/// arguments of a `request` to it, and the value the session sends for it
/// (a `publish`, an `occurrence` or a `reply`). A member with no limit has
/// the default ceiling of its kind. A retired
/// interface and a reserved ordinal have no entry. The embedder builds the
/// table with [`new`](Self::new) and [`insert`](Self::insert), or, with the
/// `descriptor` feature, with `from_descriptor` from the bytes of a catalog
/// descriptor.
#[derive(Clone, Debug)]
pub struct MemberTable {
    name: String,
    hash: CatalogHash,
    members: BTreeMap<(InterfaceNo, Ordinal), Entry>,
    compatible: Vec<CatalogHash>,
}

/// One member of the table.
#[derive(Clone, Copy, Debug)]
struct Entry {
    kind: Kind,
    max: Option<Duration>,
    limit: Option<u32>,
    reply_stream: bool,
    parameter_streams: u8,
    strict_period: bool,
}

impl MemberTable {
    /// An empty table for the unit `name` with catalog hash `hash`.
    pub fn new(name: impl Into<String>, hash: CatalogHash) -> Self {
        Self {
            name: name.into(),
            hash,
            members: BTreeMap::new(),
            compatible: Vec::new(),
        }
    }

    /// Inserts or replaces the entry under `(iface, ord)`; returns the entry
    /// it replaced. Keeps a replaced entry's payload limit; an entry under a
    /// new key has no payload limit. Clears the reply stream mark, the
    /// parameter stream count and the strict period mark.
    pub fn insert(
        &mut self,
        iface: InterfaceNo,
        ord: Ordinal,
        kind: Kind,
        max: Option<Duration>,
    ) -> Option<(Kind, Option<Duration>)> {
        let entry = Entry {
            kind,
            max,
            limit: self.limit(iface, ord),
            reply_stream: false,
            parameter_streams: 0,
            strict_period: false,
        };
        self.members
            .insert((iface, ord), entry)
            .map(|replaced| (replaced.kind, replaced.max))
    }

    /// Sets the payload limit of the entry under `(iface, ord)`; returns
    /// `false`, and stores nothing, when the table holds no entry under the key.
    pub fn set_limit(&mut self, iface: InterfaceNo, ord: Ordinal, limit: u32) -> bool {
        match self.members.get_mut(&(iface, ord)) {
            Some(entry) => {
                entry.limit = Some(limit);
                true
            }
            None => false,
        }
    }

    /// The payload limit of a member, or `None` for a key the catalog does not
    /// hold and for a member with no limit.
    pub fn limit(&self, iface: InterfaceNo, ord: Ordinal) -> Option<u32> {
        self.members
            .get(&(iface, ord))
            .and_then(|entry| entry.limit)
    }

    /// The member limit, or the default ceiling of the target kind.
    pub(crate) fn payload_limit(&self, target: Target) -> usize {
        self.limit(target.iface, target.ord)
            .map_or(ridl_rt::contract::default_ceiling(target.kind), |n| {
                n as usize
            })
    }

    /// Marks the member under `(iface, ord)` as one with a strict period
    /// (`@Xms`), whose `max` holds the period `X`; stores nothing when the
    /// table holds no entry under the key. A later [`insert`](Self::insert)
    /// under the same key clears the mark.
    pub fn set_strict_period(&mut self, iface: InterfaceNo, ord: Ordinal) {
        if let Some(entry) = self.members.get_mut(&(iface, ord)) {
            entry.strict_period = true;
        }
    }

    /// Whether the member under `(iface, ord)` is marked with a strict period;
    /// `false` for an unmarked member and for a key the catalog does not hold.
    pub fn strict_period(&self, iface: InterfaceNo, ord: Ordinal) -> bool {
        self.members
            .get(&(iface, ord))
            .is_some_and(|entry| entry.strict_period)
    }

    /// The staleness bound of a signal: its `max`, or twice its `max` for a
    /// member marked with a strict period. It is computed on the `Duration`
    /// given to [`insert`](Self::insert), with no rounding. `None` for a key
    /// the catalog does not hold and for a member with no `max`.
    pub fn staleness_bound(&self, iface: InterfaceNo, ord: Ordinal) -> Option<Duration> {
        let entry = self.members.get(&(iface, ord))?;
        let max = entry.max?;
        if entry.strict_period {
            Some(max.saturating_mul(2))
        } else {
            Some(max)
        }
    }

    /// The staleness bound of a signal with a consumer's `tolerance` added,
    /// by the rule of
    /// [`ridl_rt::contract::Timing::staleness_bound_with`]. That rule works in
    /// whole microseconds, so a sub-microsecond part of the `Duration` passed
    /// to [`insert`](Self::insert) is dropped, and a `max` above `i64::MAX`
    /// microseconds is clamped. For a whole-microsecond `max` and
    /// [`Tolerance::EXACT`] the result is that of
    /// [`staleness_bound`](Self::staleness_bound), except that the result
    /// saturates at `i64::MAX` microseconds, which a strict entry whose doubled
    /// `max` is above that limit reaches. `None` for a key the
    /// catalog does not hold and for a member with no `max`.
    pub fn staleness_bound_with(
        &self,
        iface: InterfaceNo,
        ord: Ordinal,
        tolerance: &Tolerance,
    ) -> Option<Duration> {
        let entry = self.members.get(&(iface, ord))?;
        let max = entry.max?;
        let micros = i64::try_from(max.as_micros()).unwrap_or(i64::MAX);
        let timing = Timing {
            mode: if entry.strict_period {
                TimingMode::StrictPeriodic
            } else {
                TimingMode::Range
            },
            min: None,
            max: Some(SampleDuration(micros)),
        };
        let bound = timing.staleness_bound_with(tolerance)?;
        Some(Duration::from_micros(u64::try_from(bound.0).unwrap_or(0)))
    }

    /// Marks the member under `(iface, ord)` as one whose reply is a stream;
    /// stores nothing when the table holds no entry under the key. A later
    /// [`insert`](Self::insert) under the same key clears the mark.
    pub fn set_reply_stream(&mut self, iface: InterfaceNo, ord: Ordinal) {
        if let Some(entry) = self.members.get_mut(&(iface, ord)) {
            entry.reply_stream = true;
        }
    }

    /// Whether the member under `(iface, ord)` replies with a stream: `false`
    /// for a member that does not, and for a key the catalog does not hold.
    pub fn reply_stream(&self, iface: InterfaceNo, ord: Ordinal) -> bool {
        self.members
            .get(&(iface, ord))
            .is_some_and(|entry| entry.reply_stream)
    }

    /// Sets the number of parameter streams on an existing member.
    /// A later insertion under the same key clears the count.
    pub fn set_parameter_streams(&mut self, iface: InterfaceNo, ord: Ordinal, count: u8) {
        if let Some(entry) = self.members.get_mut(&(iface, ord)) {
            entry.parameter_streams = count;
        }
    }

    /// The parameter stream count, or 0 for an unknown member.
    pub fn parameter_streams(&self, iface: InterfaceNo, ord: Ordinal) -> u8 {
        self.members
            .get(&(iface, ord))
            .map_or(0, |entry| entry.parameter_streams)
    }

    /// Adds an earlier catalog hash this catalog is compatible with (§6.1).
    /// The own hash and a hash already listed are not added.
    pub fn add_compatible(&mut self, hash: CatalogHash) {
        if hash != self.hash && !self.compatible.contains(&hash) {
            self.compatible.push(hash);
        }
    }

    /// The compatible hashes, in insertion order.
    pub fn compatible(&self) -> &[CatalogHash] {
        &self.compatible
    }

    /// Whether an `attach` naming `hash` is accepted: the own hash or a compatible one.
    pub fn accepts(&self, hash: &CatalogHash) -> bool {
        *hash == self.hash || self.compatible.contains(hash)
    }

    /// The unit name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The catalog hash.
    pub fn hash(&self) -> &CatalogHash {
        &self.hash
    }

    /// The kind and the `max` of a member, or `None` for a key the catalog
    /// does not hold. A signal's staleness bound is
    /// [`staleness_bound`](Self::staleness_bound), which differs from `max`
    /// under a strict period.
    pub fn member(&self, iface: InterfaceNo, ord: Ordinal) -> Option<(Kind, Option<Duration>)> {
        self.members
            .get(&(iface, ord))
            .map(|entry| (entry.kind, entry.max))
    }

    /// Every member in interface and ordinal order, with its bound and limit.
    pub fn iter(&self) -> impl Iterator<Item = (Target, Option<Duration>, Option<u32>)> + '_ {
        self.members.iter().map(|(&(iface, ord), entry)| {
            (
                Target {
                    kind: entry.kind,
                    iface,
                    ord,
                },
                entry.max,
                entry.limit,
            )
        })
    }

    /// Every member, in key order, with its payload limit when it has one.
    pub(crate) fn entries(&self) -> impl Iterator<Item = (Target, Option<u32>)> + '_ {
        self.iter().map(|(target, _, limit)| (target, limit))
    }

    /// The number of members.
    pub fn len(&self) -> usize {
        self.members.len()
    }

    /// Whether the table holds no member.
    pub fn is_empty(&self) -> bool {
        self.members.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ridl_rt::contract::Tolerance;

    #[test]
    fn the_staleness_bound_keeps_a_sub_microsecond_max() {
        let (i, range, strict) = (InterfaceNo(1), Ordinal(1), Ordinal(2));
        let max = Duration::from_nanos(500);
        let mut t = MemberTable::new("ws.test", CatalogHash([7; 32]));
        t.insert(i, range, Kind::Signal, Some(max));
        t.insert(i, strict, Kind::Signal, Some(max));
        t.set_strict_period(i, strict);
        assert_eq!(t.staleness_bound(i, range), Some(Duration::from_nanos(500)));
        assert_eq!(
            t.staleness_bound(i, strict),
            Some(Duration::from_nanos(1000))
        );
    }

    #[test]
    fn the_bound_with_a_tolerance_rounds_down_and_clamps() {
        let (i, o) = (InterfaceNo(1), Ordinal(1));
        let mut t = MemberTable::new("ws.test", CatalogHash([7; 32]));
        t.insert(i, o, Kind::Signal, Some(Duration::from_nanos(1500)));
        assert_eq!(
            t.staleness_bound_with(i, o, &Tolerance::EXACT),
            Some(Duration::from_micros(1))
        );
        t.insert(i, o, Kind::Signal, Some(Duration::MAX));
        assert_eq!(
            t.staleness_bound_with(i, o, &Tolerance::EXACT),
            Some(Duration::from_micros(i64::MAX as u64))
        );
    }

    #[test]
    fn the_exact_tolerance_equals_the_staleness_bound_for_whole_microseconds() {
        let (i, range, strict) = (InterfaceNo(1), Ordinal(1), Ordinal(2));
        let period = Duration::from_millis(10);
        let mut t = MemberTable::new("ws.test", CatalogHash([7; 32]));
        t.insert(i, range, Kind::Signal, Some(period));
        t.insert(i, strict, Kind::Signal, Some(period));
        t.set_strict_period(i, strict);
        assert_eq!(t.staleness_bound(i, range), Some(period));
        assert_eq!(t.staleness_bound(i, strict), Some(period * 2));
        for o in [range, strict] {
            assert_eq!(
                t.staleness_bound_with(i, o, &Tolerance::EXACT),
                t.staleness_bound(i, o)
            );
        }
        assert_eq!(
            t.staleness_bound_with(i, range, &Tolerance::DEFAULT),
            Some(Duration::from_millis(20))
        );
        assert_eq!(
            t.staleness_bound_with(i, strict, &Tolerance::DEFAULT),
            Some(Duration::from_millis(30))
        );
        assert_eq!(
            t.staleness_bound_with(i, Ordinal(9), &Tolerance::DEFAULT),
            None
        );
    }

    #[test]
    fn a_later_insert_clears_the_strict_period_mark() {
        let (i, o) = (InterfaceNo(1), Ordinal(1));
        let period = Duration::from_millis(10);
        let mut t = MemberTable::new("ws.test", CatalogHash([7; 32]));
        t.insert(i, o, Kind::Signal, Some(period));
        t.set_strict_period(i, o);
        assert_eq!(t.staleness_bound(i, o), Some(period * 2));
        t.insert(i, o, Kind::Signal, Some(period));
        assert!(!t.strict_period(i, o));
        assert_eq!(t.staleness_bound(i, o), Some(period));
    }

    #[test]
    fn marking_a_missing_key_stores_nothing() {
        let (i, o) = (InterfaceNo(1), Ordinal(1));
        let mut t = MemberTable::new("ws.test", CatalogHash([7; 32]));
        t.set_strict_period(i, o);
        assert!(t.is_empty());
        assert!(!t.strict_period(i, o));
        assert_eq!(t.staleness_bound(i, o), None);
    }

    #[test]
    fn a_new_table_is_empty_and_knows_no_member() {
        let t = MemberTable::new("ws.test", CatalogHash([7; 32]));
        assert_eq!(
            (t.name(), t.hash(), t.len(), t.is_empty()),
            ("ws.test", &CatalogHash([7; 32]), 0, true)
        );
        assert_eq!(t.member(InterfaceNo(1), Ordinal(1)), None);
    }

    #[test]
    fn insert_replaces_the_entry_under_the_same_key() {
        let mut t = MemberTable::new("ws.test", CatalogHash([7; 32]));
        assert_eq!(
            t.insert(InterfaceNo(1), Ordinal(1), Kind::Signal, None),
            None
        );
        assert_eq!(
            t.insert(
                InterfaceNo(1),
                Ordinal(1),
                Kind::Event,
                Some(Duration::from_secs(1))
            ),
            Some((Kind::Signal, None))
        );
        assert_eq!(
            t.member(InterfaceNo(1), Ordinal(1)),
            Some((Kind::Event, Some(Duration::from_secs(1))))
        );
        assert_eq!(t.len(), 1);
    }

    #[test]
    fn a_limit_is_set_on_an_existing_entry_only() {
        let mut t = MemberTable::new("ws.test", CatalogHash([7; 32]));
        assert!(!t.set_limit(InterfaceNo(1), Ordinal(1), 64));
        assert_eq!(t.limit(InterfaceNo(1), Ordinal(1)), None);
        assert_eq!(t.len(), 0);
        t.insert(InterfaceNo(1), Ordinal(1), Kind::Command, None);
        assert_eq!(t.limit(InterfaceNo(1), Ordinal(1)), None);
        assert!(t.set_limit(InterfaceNo(1), Ordinal(1), 64));
        assert_eq!(t.limit(InterfaceNo(1), Ordinal(1)), Some(64));
        assert_eq!(t.limit(InterfaceNo(1), Ordinal(2)), None);
    }

    #[test]
    fn insert_under_the_same_key_keeps_the_limit() {
        let mut t = MemberTable::new("ws.test", CatalogHash([7; 32]));
        assert_eq!(
            t.insert(
                InterfaceNo(1),
                Ordinal(1),
                Kind::Command,
                Some(Duration::from_secs(1))
            ),
            None
        );
        assert_eq!(t.limit(InterfaceNo(1), Ordinal(1)), None);
        t.set_limit(InterfaceNo(1), Ordinal(1), 64);
        t.insert(InterfaceNo(1), Ordinal(2), Kind::Command, None);
        t.set_limit(InterfaceNo(1), Ordinal(2), 128);
        assert_eq!(
            t.insert(
                InterfaceNo(1),
                Ordinal(1),
                Kind::Query,
                Some(Duration::from_secs(2))
            ),
            Some((Kind::Command, Some(Duration::from_secs(1))))
        );
        assert_eq!(t.limit(InterfaceNo(1), Ordinal(1)), Some(64));
        assert_eq!(t.limit(InterfaceNo(1), Ordinal(2)), Some(128));
        t.insert(InterfaceNo(1), Ordinal(3), Kind::Command, None);
        assert_eq!(t.limit(InterfaceNo(1), Ordinal(3)), None);
        assert_eq!(
            t.member(InterfaceNo(1), Ordinal(1)),
            Some((Kind::Query, Some(Duration::from_secs(2))))
        );
    }

    #[test]
    fn a_reply_stream_is_set_on_an_existing_entry_and_cleared_by_insert() {
        let mut t = MemberTable::new("ws.test", CatalogHash([7; 32]));
        t.set_reply_stream(InterfaceNo(1), Ordinal(1));
        assert!(!t.reply_stream(InterfaceNo(1), Ordinal(1)));
        t.insert(InterfaceNo(1), Ordinal(1), Kind::Query, None);
        assert!(!t.reply_stream(InterfaceNo(1), Ordinal(1)));
        t.set_reply_stream(InterfaceNo(1), Ordinal(1));
        assert!(t.reply_stream(InterfaceNo(1), Ordinal(1)));
        assert!(!t.reply_stream(InterfaceNo(1), Ordinal(2)));
        t.insert(InterfaceNo(1), Ordinal(1), Kind::Query, None);
        assert!(!t.reply_stream(InterfaceNo(1), Ordinal(1)));
    }

    #[test]
    fn parameter_streams_are_set_on_an_existing_entry_and_cleared_by_insert() {
        let mut t = MemberTable::new("ws.test", CatalogHash([7; 32]));
        t.set_parameter_streams(InterfaceNo(1), Ordinal(1), 2);
        assert_eq!(t.parameter_streams(InterfaceNo(1), Ordinal(1)), 0);
        t.insert(InterfaceNo(1), Ordinal(1), Kind::Query, None);
        assert_eq!(t.parameter_streams(InterfaceNo(1), Ordinal(1)), 0);
        t.set_parameter_streams(InterfaceNo(1), Ordinal(1), 2);
        assert_eq!(t.parameter_streams(InterfaceNo(1), Ordinal(1)), 2);
        assert_eq!(t.parameter_streams(InterfaceNo(1), Ordinal(2)), 0);
        t.insert(InterfaceNo(1), Ordinal(1), Kind::Query, None);
        assert_eq!(t.parameter_streams(InterfaceNo(1), Ordinal(1)), 0);
    }

    #[test]
    fn accepts_the_own_hash_and_each_compatible_one_and_lists_each_once() {
        let mut t = MemberTable::new("ws.test", CatalogHash([7; 32]));
        assert!(t.accepts(&CatalogHash([7; 32])));
        assert!(!t.accepts(&CatalogHash([6; 32])));
        t.add_compatible(CatalogHash([6; 32]));
        t.add_compatible(CatalogHash([6; 32]));
        t.add_compatible(CatalogHash([7; 32]));
        assert_eq!(t.compatible(), &[CatalogHash([6; 32])]);
        assert!(t.accepts(&CatalogHash([6; 32])));
        assert!(!t.accepts(&CatalogHash([5; 32])));
    }
}

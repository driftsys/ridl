//! The comparison walk over two resolved IR v2 packages.
//!
//! The walk matches package declarations, services, and interactions by name
//! within their container, and interfaces — declared ones and the inline
//! shapes of services alike — by the number each carries from its unit's
//! `interfaces.lock` (lock design §7; see [`Matching`] and
//! `diff_interfaces`). It then compares
//! the aspects that carry contract identity — ordinals, payloads, timings,
//! returns, parameters, contracts, widths, constraints, and inits — emitting
//! one [`Change`](crate::Change) per difference with an honest path.
//!
//! Ordinal analysis (ridl §11) is done on the surviving interactions of an
//! interface. A new slot is [`InteractionAppended`](crate::Category::InteractionAppended)
//! when it sits after every pre-existing slot and
//! [`InteractionInserted`](crate::Category::InteractionInserted) otherwise; a
//! surviving interaction whose *relative* order changed is
//! [`InteractionReordered`](crate::Category::InteractionReordered).
//!
//! A surviving interaction whose *absolute* ordinal shifted while its relative
//! order held is not reported a second time. That suppression is sound only
//! because every cause of such a shift is itself reported as breaking, so the
//! report verdict can never come out compatible while a wire identity moved
//! (ADR-0008 decision 14 lists "shifts or reuses a wire identity" first among
//! breaking changes). The causes are exhaustive:
//!
//! 1. an interaction added ahead of it — `InteractionInserted`;
//! 2. an interaction removed ahead of it with no tombstone —
//!    `InteractionRemoved`;
//! 3. an interaction retired to a tombstone in its own slot — no shift at all;
//! 4. an interaction retired to a tombstone written out of its slot —
//!    `InteractionRemoved`, because the freed slot is what the survivors slide
//!    into;
//! 5. a tombstone dropped ahead of it — `InteractionRemoved`, a permanent wire
//!    reservation cannot be released;
//! 6. a tombstone moved — `InteractionReordered`;
//! 7. a tombstone minted ahead of it for a name the old snapshot never held —
//!    `InteractionInserted`.
//!
//! Cases 4 through 7 are why tombstones carry their ordinal through the
//! comparison rather than being compared as a bare set of names: a retirement
//! is compatible, so a tombstone edit that shifts a wire identity would
//! otherwise reach no `Change` at all and the classifier downstream would have
//! nothing left to judge.

use std::collections::{BTreeMap, BTreeSet};

use ridl_ir::{projection, v2};

use crate::classify::{struct_slots, union_slots, value_slots};
use crate::{Category, Change, Verdict, emit, emit_old_slot, frozen, frozen_number};

/// Walks two matched packages, appending every difference to `changes`.
/// `matching` is the unit-wide pass 1 of the interface walk over the two
/// sets the pair comes from ([`Matching::new`]).
pub(crate) fn walk_packages<'a>(
    old: &'a v2::Package,
    new: &'a v2::Package,
    matching: &Matching<'a>,
    changes: &mut Vec<Change>,
) {
    let pkg = new.name.as_str();
    diff_decls(pkg, &old.decls, &new.decls, changes);
    diff_interfaces(pkg, old, new, matching, changes);
    diff_instances(old, matching, changes);
    diff_services(pkg, &old.services, &new.services, changes);
}

// ==========================================================================
// Package-level typl declarations.
// ==========================================================================

fn diff_decls(pkg: &str, old: &[v2::Decl], new: &[v2::Decl], changes: &mut Vec<Change>) {
    let old_by: BTreeMap<&str, &v2::Decl> = old.iter().map(|d| (d.name.as_str(), d)).collect();
    let new_by: BTreeMap<&str, &v2::Decl> = new.iter().map(|d| (d.name.as_str(), d)).collect();

    for (name, old_decl) in &old_by {
        match new_by.get(name) {
            Some(new_decl) => diff_decl(pkg, name, old_decl, new_decl, changes),
            None => emit(
                changes,
                format!("{pkg}/{name}"),
                Category::DeclRemoved,
                Some(decl_kind_name(old_decl).to_string()),
                None,
            ),
        }
    }
    for (name, new_decl) in &new_by {
        if !old_by.contains_key(name) {
            emit(
                changes,
                format!("{pkg}/{name}"),
                Category::DeclAdded,
                None,
                Some(decl_kind_name(new_decl).to_string()),
            );
        }
    }
}

pub(crate) fn diff_decl(
    pkg: &str,
    name: &str,
    old: &v2::Decl,
    new: &v2::Decl,
    changes: &mut Vec<Change>,
) {
    let path = format!("{pkg}/{name}");
    if envelope_differs(old, new) || member_docs_differ(&old.kind, &new.kind) {
        emit(changes, path.clone(), Category::DocOnly, None, None);
    }
    emit_visibility(changes, path.clone(), old.visibility, new.visibility);

    use v2::decl::Kind;
    match (
        &without_member_docs(&old.kind),
        &without_member_docs(&new.kind),
    ) {
        (Some(Kind::TypeDef(a)), Some(Kind::TypeDef(b))) => diff_type_def(&path, a, b, changes),
        (Some(Kind::ConstDef(a)), Some(Kind::ConstDef(b))) => {
            if a != b {
                emit(
                    changes,
                    path,
                    Category::InitChanged,
                    Some(const_str(a)),
                    Some(const_str(b)),
                );
                if let Some(change) = changes.last_mut() {
                    change.pattern_sides = (a.regex.is_some(), b.regex.is_some());
                }
            }
        }
        (Some(Kind::StructDef(a)), Some(Kind::StructDef(b))) => {
            if !structs_equal(a, b) {
                diff_composite(
                    &path,
                    struct_slots(a),
                    struct_slots(b),
                    "ordinal",
                    || !structs_equal(&struct_ignoring_order(a), &struct_ignoring_order(b)),
                    || {
                        shared_fields_differ(a, b)
                            || tombstones_differ(
                                (&struct_slots(a), &struct_tombstones(a)),
                                (&struct_slots(b), &struct_tombstones(b)),
                            )
                    },
                    changes,
                );
            }
        }
        // An enum value or enum-set bit takes its identity from the explicit
        // number it declares (typl §8, §9), so a body that differs only in
        // order — the live members, and for an enum the reserved list — moves
        // nothing on any wire. The catalog hash covers that order when an
        // interface reaches the enum, so the hash changes then; the change is
        // reported as `EnumReordered` on the container.
        (Some(Kind::EnumDef(a)), Some(Kind::EnumDef(b))) => {
            emit_openness(changes, &path, a.open, b.open);
            let (a, b) = (
                v2::EnumDef {
                    open: false,
                    ..a.clone()
                },
                v2::EnumDef {
                    open: false,
                    ..b.clone()
                },
            );
            if a != b {
                let (old_sorted, new_sorted) = (enum_ignoring_order(&a), enum_ignoring_order(&b));
                if old_sorted == new_sorted {
                    emit(changes, path, Category::EnumReordered, None, None);
                } else {
                    diff_composite(
                        &path,
                        value_slots(&a.values),
                        value_slots(&b.values),
                        "value",
                        || {
                            let old_rest = v2::EnumDef {
                                values: without_numbers(old_sorted.values),
                                ..old_sorted
                            };
                            let new_rest = v2::EnumDef {
                                values: without_numbers(new_sorted.values),
                                ..new_sorted
                            };
                            old_rest != new_rest
                        },
                        // A value holds a name and a number only, and the
                        // classifier reads the numbers.
                        || {
                            tombstones_differ(
                                (&value_slots(&a.values), &a.reserved),
                                (&value_slots(&b.values), &b.reserved),
                            )
                        },
                        changes,
                    );
                }
            }
        }
        (Some(Kind::EnumSetDef(a)), Some(Kind::EnumSetDef(b))) => {
            emit_openness(changes, &path, a.open, b.open);
            let (a, b) = (
                v2::EnumSetDef {
                    open: false,
                    ..a.clone()
                },
                v2::EnumSetDef {
                    open: false,
                    ..b.clone()
                },
            );
            if a != b {
                let (old_sorted, new_sorted) =
                    (enum_set_ignoring_order(&a), enum_set_ignoring_order(&b));
                if old_sorted == new_sorted {
                    emit(changes, path, Category::EnumReordered, None, None);
                } else {
                    diff_composite(
                        &path,
                        value_slots(&a.bits),
                        value_slots(&b.bits),
                        "bit",
                        || {
                            let old_rest = v2::EnumSetDef {
                                bits: without_numbers(old_sorted.bits),
                                ..old_sorted
                            };
                            let new_rest = v2::EnumSetDef {
                                bits: without_numbers(new_sorted.bits),
                                ..new_sorted
                            };
                            old_rest != new_rest
                        },
                        // The added bits decide the width, and the classifier
                        // reads the numbers.
                        || a.backing_enum != b.backing_enum,
                        changes,
                    );
                }
            }
        }
        (Some(Kind::UnionDef(a)), Some(Kind::UnionDef(b))) => {
            if a != b {
                diff_composite(
                    &path,
                    union_slots(a),
                    union_slots(b),
                    "ordinal",
                    || union_ignoring_order(a) != union_ignoring_order(b),
                    || {
                        shared_arms_differ(a, b)
                            || tombstones_differ(
                                (&union_slots(a), &a.reserved),
                                (&union_slots(b), &b.reserved),
                            )
                    },
                    changes,
                );
            }
        }
        (old_kind, new_kind) => {
            if kind_discriminant(old_kind) != kind_discriminant(new_kind) {
                emit(
                    changes,
                    path,
                    Category::KindChanged,
                    Some(kind_name_opt(old_kind).to_string()),
                    Some(kind_name_opt(new_kind).to_string()),
                );
            }
        }
    }
}

fn diff_type_def(path: &str, a: &v2::TypeDef, b: &v2::TypeDef, changes: &mut Vec<Change>) {
    if a.backing != b.backing || a.width != b.width {
        emit(
            changes,
            path.to_string(),
            Category::WidthChanged,
            Some(type_repr_str(a)),
            Some(type_repr_str(b)),
        );
    }
    if !crate::classify::constraints_equal(a.constraint.as_ref(), b.constraint.as_ref()) {
        emit(
            changes,
            path.to_string(),
            Category::ConstraintChanged,
            Some(constraint_str(a.constraint.as_ref())),
            Some(constraint_str(b.constraint.as_ref())),
        );
    }
    if a.declared_init != b.declared_init || a.init != b.init {
        emit(
            changes,
            path.to_string(),
            Category::InitChanged,
            Some(type_init_str(a)),
            Some(type_init_str(b)),
        );
    }
}

/// The [`Category::EnumOpened`] or [`Category::EnumClosed`] line of an enum or
/// enum set whose `open` keyword differs between the two sides, at the
/// declaration's path; nothing when it is the same.
fn emit_openness(changes: &mut Vec<Change>, path: &str, old_open: bool, new_open: bool) {
    let category = match (old_open, new_open) {
        (false, true) => Category::EnumOpened,
        (true, false) => Category::EnumClosed,
        _ => return,
    };
    emit(changes, path.to_string(), category, None, None);
}

/// A coarse comparison of a composite type body (struct fields, enum values,
/// enum-set bits, union arms) by member name, each member paired with its
/// slot. A member present on one side is an addition or removal. Beside one,
/// the container's `ConstraintChanged` is reported when `rest_differs` says that
/// the bodies differ in something else than a slot, and a reorder reports no
/// `MemberReordered`. The classifier reads the bodies themselves to decide an
/// addition's direction, so the append-only rule of typl §7.4 is judged there.
///
/// The caller calls this only for two bodies that differ. With the same member
/// names on both sides, a member whose slot changed is one `MemberReordered`
/// each, carrying the old and new slot — with the container's
/// `ConstraintChanged` as well when `differs_beyond_slots` says the bodies
/// still differ once the moved slots are set aside — and a body changed in
/// place with every slot untouched is the container's `ConstraintChanged`
/// alone. The slot is the ordinal for a struct field or union arm, which is
/// the wire identity (typl §7.4), so a field a moved tombstone shifted is
/// reported even though the live names kept their order. An enum value or
/// enum-set bit takes its identity from the explicit number it declares (typl
/// §8, §9), so its slot here is that number, and a member whose number changed
/// is reported with the old and new number. A body of an enum or an enum set
/// that differs only in order is `EnumReordered`, which `diff_decl` reports
/// without calling this function. `slot` names the unit in the rendered
/// detail.
///
/// **Known limitation (carried debt).** A bare deletion and typl §7.4's
/// sanctioned "delete by tombstone" both arrive at the classifier as
/// `DeclRemoved`, which classifies breaking. That errs in the
/// safe direction, but it makes a sanctioned retirement gate CI, so a team that
/// retires a struct field correctly still has to override the gate. Closing it
/// means matching removals against the container's `reserved` entries — the IR
/// carries everything needed (`Reserved.name` for struct and union bodies,
/// `Reserved.value` for enum bodies). Recorded for a later epic rather than
/// taken here, because the stability policy's normative table scopes its tombstone row to
/// interactions. Do not close this alone: driftsys/ridl#302 records a
/// FlatBuffers union-discriminant coupling that must move with it.
fn diff_composite(
    path: &str,
    old: Vec<(String, i64)>,
    new: Vec<(String, i64)>,
    slot: &str,
    differs_beyond_slots: impl FnOnce() -> bool,
    rest_differs: impl FnOnce() -> bool,
    changes: &mut Vec<Change>,
) {
    let old_set: BTreeSet<&String> = old.iter().map(|(name, _)| name).collect();
    let new_set: BTreeSet<&String> = new.iter().map(|(name, _)| name).collect();
    let mut structural = false;
    for (name, _) in &new {
        if !old_set.contains(name) {
            emit(
                changes,
                format!("{path}/{name}"),
                Category::DeclAdded,
                None,
                Some(name.clone()),
            );
            structural = true;
        }
    }
    for (name, _) in &old {
        if !new_set.contains(name) {
            emit(
                changes,
                format!("{path}/{name}"),
                Category::DeclRemoved,
                Some(name.clone()),
                None,
            );
            structural = true;
        }
    }
    if structural {
        if rest_differs() {
            emit(
                changes,
                path.to_string(),
                Category::ConstraintChanged,
                None,
                None,
            );
        }
        return;
    }
    // The member names match on both sides, so the difference is a moved slot,
    // a member changed in place, or both. A moved slot is its own category:
    // for struct fields and union arms the ordinal is wire identity, and for
    // an enum value or enum-set bit the slot is the explicit number. Reporting
    // a moved slot as a constraint edit sends the reader looking for a
    // constraint that did not change (driftsys/ridl#314). None of this changes
    // removal matching, so the carried debt above — and driftsys/ridl#302's
    // coupling — stays exactly as it is.
    let mut moved = false;
    for (name, new_slot) in &new {
        let (_, old_slot) = old
            .iter()
            .find(|(old_name, _)| old_name == name)
            .expect("the name sets are equal, so every new name appears in the old body");
        if old_slot != new_slot {
            moved = true;
            emit(
                changes,
                format!("{path}/{name}"),
                Category::MemberReordered,
                Some(format!("{slot} {old_slot}")),
                Some(format!("{slot} {new_slot}")),
            );
        }
    }
    // With no slot moved, the bodies differ in content only: a member changed
    // in place, or a tombstone list changed without shifting a live member. A
    // moved slot can also arrive in the same edit as a change to a member's
    // content or to the container itself. `differs_beyond_slots` tells the two
    // apart — for a struct or a union it compares the bodies with member order
    // removed, for an enum or an enum set with order and numbers removed: when
    // they still differ, the container's `ConstraintChanged` is reported as
    // well, after the per-member lines, so the content change is not hidden
    // behind the moved slots.
    if !moved || differs_beyond_slots() {
        emit(
            changes,
            path.to_string(),
            Category::ConstraintChanged,
            None,
            None,
        );
    }
}

// ==========================================================================
// Interfaces and interactions.
// ==========================================================================

/// A shape's place in the walk's maps: its form — `false` for a declared
/// interface, `true` for a service's inline shape — then its identity name.
/// The form comes first so that a declared interface and an inline shape
/// spelled the same (`interface cabin` beside `service cabin`) are two keys,
/// and so that the declared interfaces sort before the inline shapes.
type ShapeKey<'a> = (bool, &'a str);

/// A shape's place across a set of packages: its package's name, then its
/// [`ShapeKey`].
type ShapeAddress<'a> = (&'a str, ShapeKey<'a>);

/// A new-side shape with the package that holds it.
type Held<'a> = (&'a v2::Package, v2::InterfaceShape<'a>);

fn shape_key<'a>(shape: &v2::InterfaceShape<'a>) -> ShapeKey<'a> {
    (shape.is_inline(), shape.name)
}

fn shapes_by_key(package: &v2::Package) -> BTreeMap<ShapeKey<'_>, v2::InterfaceShape<'_>> {
    package
        .shapes()
        .map(|shape| (shape_key(&shape), shape))
        .collect()
}

/// Pass 1 of the interface walk (see `diff_interfaces`), run once over both
/// sets before any package pair is walked: an old shape with a frozen number
/// matches the new shape that carries the number in the old package's unit,
/// in whichever package of the unit it now sits. Running it unit-wide is
/// what makes a shape whose number moved to another package one interface
/// in every pair's walk — the pair that now holds it does not report it as
/// `DeclAdded`, and the pair that held it reports the move — and what claims
/// a new shape at most once in the unit.
///
/// The unit of a package is [`v2::unit_of`]: its `unit` field, else its name,
/// for a snapshot written before the field existed. A package the new side
/// lists under one unit and the old side under another is not matched by
/// number: the numbers were allocated in different lock files.
///
/// The retired numbers of a unit are the union over the unit's packages on
/// the new side. The checker carries a retired entry on the package its lock
/// key names, or on the unit's anchor package when that package is gone, and
/// either sanctions the removal.
pub(crate) struct Matching<'a> {
    /// An old shape with a frozen number, to the new shape that carries the
    /// number in its unit.
    pairs: BTreeMap<ShapeAddress<'a>, Held<'a>>,
    /// The new shapes `pairs` claimed.
    taken: BTreeSet<ShapeAddress<'a>>,
    /// The retired numbers of each unit on the new side.
    retired: BTreeMap<&'a str, BTreeSet<u32>>,
    /// The nested-member instances, paired in the same run.
    instances: InstanceMatching<'a>,
}

impl<'a> Matching<'a> {
    /// Matches the frozen numbers of `old` within their units on `new`. Both
    /// sides are read in package name order, then shape key order, so the
    /// result does not depend on the order of the slices.
    pub(crate) fn new(old: &[&'a v2::Package], new: &[&'a v2::Package]) -> Self {
        // Each unit's frozen numbers on the new side. Two new shapes of one
        // unit cannot carry one frozen number — the checker refuses the lock
        // that would give them one (RIDL-410) — so the first is kept.
        let mut by_number: BTreeMap<(&str, u32), Held<'a>> = BTreeMap::new();
        let mut retired: BTreeMap<&str, BTreeSet<u32>> = BTreeMap::new();
        for package in by_name(new) {
            let unit = v2::unit_of(package);
            for shape in shapes_by_key(package).into_values() {
                if frozen(shape.interface) {
                    by_number
                        .entry((unit, shape.interface.number))
                        .or_insert((package, shape));
                }
            }
            retired
                .entry(unit)
                .or_default()
                .extend(package.retired.iter().map(|entry| entry.number));
        }

        // One frozen number in two old packages of a unit is a corrupt
        // snapshot set — the unit's lock holds each number once — and is read
        // the way two new shapes with one number are: the first claims it.
        let mut pairs = BTreeMap::new();
        let mut taken = BTreeSet::new();
        for package in by_name(old) {
            let unit = v2::unit_of(package);
            for (key, shape) in shapes_by_key(package) {
                if !frozen(shape.interface) {
                    continue;
                }
                if let Some(&held) = by_number.get(&(unit, shape.interface.number))
                    && taken.insert((held.0.name.as_str(), shape_key(&held.1)))
                {
                    pairs.insert((package.name.as_str(), key), held);
                }
            }
        }
        Self {
            pairs,
            taken,
            retired,
            instances: InstanceMatching::new(old, new),
        }
    }

    /// Whether `number` is retired in `unit` on the new side.
    fn retires(&self, unit: &str, number: u32) -> bool {
        self.retired
            .get(unit)
            .is_some_and(|numbers| numbers.contains(&number))
    }

    /// The qualified name on the new side of the declared interface that
    /// pass 1 paired with the old interface `name` of the package `package`.
    fn paired_name(&self, package: &str, name: &str) -> Option<String> {
        self.pairs
            .get(&(package, (false, name)))
            .map(|(held_by, shape)| format!("{}.{}", held_by.name, shape.name))
    }

    /// Pairs old shapes by frozen number, then unmatched shapes by name and form.
    pub(crate) fn pairs_for(
        &self,
        old: &'a v2::Package,
        new: Option<&'a v2::Package>,
    ) -> BTreeMap<ShapeKey<'a>, Held<'a>> {
        let new_shapes = new.map(shapes_by_key).unwrap_or_default();
        let mut pairs = BTreeMap::new();
        let mut taken: BTreeSet<ShapeKey<'_>> = new_shapes
            .keys()
            .copied()
            .filter(|key| new.is_some_and(|p| self.taken.contains(&(p.name.as_str(), *key))))
            .collect();
        for (old_key, old_shape) in shapes_by_key(old) {
            if frozen(old_shape.interface) {
                if let Some(held) = self.pairs.get(&(old.name.as_str(), old_key)) {
                    pairs.insert(old_key, *held);
                }
            } else if let Some(new_shape) = new_shapes.get(&old_key)
                && taken.insert(old_key)
                && let Some(new) = new
            {
                pairs.insert(old_key, (new, *new_shape));
            }
        }
        pairs
    }
}

/// A new-side instance with the package that holds it.
type HeldInstance<'a> = (&'a v2::Package, v2::InstanceSlot<'a>);

/// Pairs the nested-member instances of two package sets (ADR-0037), run
/// once before any package pair is walked, as [`Matching`] is for shapes.
///
/// An old instance pairs in two steps. First by path: the same package and
/// the same lock key text ([`v2::Package::instance_name`]). Then, for an old
/// instance with a frozen number that step left unpaired, by that number: the
/// new instance of the same unit that carries it and that no path claimed. The
/// second step is what lets a member renamed with its numbers kept stay one
/// instance. An old instance that neither step pairs has no counterpart; the
/// caller reads [`InstanceMatching::retires`] to tell a sanctioned removal
/// from a lost number.
///
/// Both sides are read in package name order, so the result does not depend on
/// the order of the slices.
pub(crate) struct InstanceMatching<'a> {
    /// An old instance, by its package name and lock key text, to the new
    /// instance paired with it.
    pairs: BTreeMap<(&'a str, String), HeldInstance<'a>>,
    /// The retired numbers of each unit on the new side.
    retired: BTreeMap<&'a str, BTreeSet<u32>>,
    /// The interfaces some nested member of the new side names.
    targets: BTreeSet<String>,
}

impl<'a> InstanceMatching<'a> {
    /// Pairs the instances of `old` with those of `new`.
    pub(crate) fn new(old: &[&'a v2::Package], new: &[&'a v2::Package]) -> Self {
        let mut held: BTreeMap<(&str, String), HeldInstance<'a>> = BTreeMap::new();
        let mut retired: BTreeMap<&str, BTreeSet<u32>> = BTreeMap::new();
        let mut targets: BTreeSet<String> = BTreeSet::new();
        for package in by_name(new) {
            for shape in package.shapes() {
                for member in &shape.interface.interactions {
                    if let Some(v2::decl::Kind::NestedMember(nested)) = &member.kind {
                        targets.insert(qualified_target(&package.name, &nested.interface_ref));
                    }
                }
            }
            for slot in package.instances() {
                held.insert(
                    (package.name.as_str(), package.instance_name(&slot)),
                    (package, slot),
                );
            }
            retired
                .entry(v2::unit_of(package))
                .or_default()
                .extend(package.retired.iter().map(|entry| entry.number));
        }

        let mut pairs = BTreeMap::new();
        let mut taken: BTreeSet<(&str, String)> = BTreeSet::new();
        let mut unpaired = Vec::new();
        for package in by_name(old) {
            for slot in package.instances() {
                let name = package.instance_name(&slot);
                let key = (package.name.as_str(), name);
                if let Some(&found) = held.get(&key) {
                    taken.insert(key.clone());
                    pairs.insert(key, found);
                } else if frozen_number(slot.instance.number, slot.instance.provisional) {
                    unpaired.push((package, key, slot.instance.number));
                }
            }
        }

        // Each unit's frozen numbers among the new instances no path claimed.
        // The checker refuses a lock that gives two instances of a unit one
        // number (RIDL-410), so the first is kept.
        let mut by_number: BTreeMap<(&str, u32), (&str, String)> = BTreeMap::new();
        for (key, (package, slot)) in &held {
            if !taken.contains(key)
                && frozen_number(slot.instance.number, slot.instance.provisional)
            {
                by_number
                    .entry((v2::unit_of(package), slot.instance.number))
                    .or_insert_with(|| key.clone());
            }
        }
        for (package, key, number) in unpaired {
            let Some(target) = by_number.get(&(v2::unit_of(package), number)) else {
                continue;
            };
            if taken.insert(target.clone()) {
                pairs.insert(key, held[target]);
            }
        }
        Self {
            pairs,
            retired,
            targets,
        }
    }

    /// The new instance paired with the old instance named `name` of the
    /// package `package`, with the package that holds it.
    pub(crate) fn pair(&self, package: &str, name: &str) -> Option<HeldInstance<'a>> {
        self.pairs.get(&(package, name.to_string())).copied()
    }

    /// Whether some nested member of the new side names the interface with the
    /// qualified name `name`.
    pub(crate) fn is_nested_target(&self, name: &str) -> bool {
        self.targets.contains(name)
    }

    /// Whether `number` is retired in `unit` on the new side.
    pub(crate) fn retires(&self, unit: &str, number: u32) -> bool {
        self.retired
            .get(unit)
            .is_some_and(|numbers| numbers.contains(&number))
    }
}

/// The packages of `set`, in name order.
fn by_name<'a>(set: &[&'a v2::Package]) -> Vec<&'a v2::Package> {
    let mut packages: Vec<&v2::Package> = set.to_vec();
    packages.sort_by_key(|package| package.name.as_str());
    packages
}

/// The interface walk, over every shape of the package — the declared
/// interfaces and the inline shapes of its services alike — matched by the
/// number each carries from its unit's `interfaces.lock` (lock design §7), in
/// three passes:
///
/// 1. an old shape with a frozen, non-zero number matches the new shape with
///    the same frozen number in the old package's unit, whatever either is
///    named and whichever package of the unit now holds it — [`Matching`],
///    run before the pair is walked;
/// 2. an old shape with no identity — `number` 0, from a snapshot published
///    before the lock existed, or a provisional number — matches by name and
///    form among the new shapes of this package that pass 1 left unmatched;
/// 3. an old shape still unmatched is `InterfaceRetired` when its frozen
///    number is in the retired entries of its unit on the new side and
///    `DeclRemoved` otherwise; a new shape still unmatched is `DeclAdded`.
///
/// A frozen old number therefore never matches a new provisional shape: a
/// rename keeps its number, so a provisional shape is always a new interface.
///
/// A matched pair whose catalog names differ — a rename, or a move to another
/// package of the unit — is `InterfaceRenamed`, compatible, with the two
/// catalog names as its sides, and its body is then diffed as any other
/// pair's; every change path carries the new side's package and name, so the
/// desk check's index finds a span, and the classifier re-finds the old side
/// by number. The envelope and the visibility of a declared interface are
/// compared here; an inline shape's are its service's, which `diff_service`
/// compares under the same path, so an inline shape whose service is added or
/// removed is reported at both levels: once as the service, once as the
/// interface whose number went with it.
///
/// Changes come out in the old side's key order — the declared interfaces by
/// name, then the inline shapes by service name — and the additions in the new
/// side's key order.
fn diff_interfaces<'a>(
    pkg: &str,
    old: &'a v2::Package,
    new: &'a v2::Package,
    matching: &Matching<'a>,
    changes: &mut Vec<Change>,
) {
    let old_shapes = shapes_by_key(old);
    let new_shapes = shapes_by_key(new);

    // Old key to the new shape and its package, and the new keys of this
    // package taken so far: by pass 1, from any pair of the unit, then by
    // pass 2 here.
    let pairs = matching.pairs_for(old, Some(new));
    let mut taken: BTreeSet<ShapeKey<'_>> = new_shapes
        .keys()
        .copied()
        .filter(|key| matching.taken.contains(&(new.name.as_str(), *key)))
        .collect();
    taken.extend(
        pairs
            .values()
            .filter_map(|(package, shape)| (package.name == new.name).then_some(shape_key(shape))),
    );

    for (old_key, old_shape) in &old_shapes {
        let Some((new_package, new_shape)) = pairs.get(old_key) else {
            let number = old_shape.interface.number;
            let sanctioned =
                frozen(old_shape.interface) && matching.retires(v2::unit_of(old), number);
            if sanctioned {
                emit(
                    changes,
                    format!("{pkg}/{}", old_shape.name),
                    Category::InterfaceRetired,
                    Some("interface".to_string()),
                    Some("retired".to_string()),
                );
            } else {
                emit(
                    changes,
                    format!("{pkg}/{}", old_shape.name),
                    Category::DeclRemoved,
                    Some("interface".to_string()),
                    None,
                );
            }
            // Each instance of the shape's nested members is an interface of
            // the unit, whose number is lost unless the lock retires it.
            for slot in old.instances() {
                if std::ptr::eq(slot.shape.interface, old_shape.interface)
                    && is_lost(&matching.instances, old, &slot, None)
                {
                    emit_instance_removed(
                        changes,
                        &format!("{pkg}/{}/{}", old_shape.name, instance_suffix(&slot)),
                    );
                }
            }
            continue;
        };
        // The path carries the package that holds the new side, which is
        // `pkg` unless the number moved to another package of the unit.
        let held_by = new_package.name.as_str();
        let name = new_shape.name;
        let old_catalog_name = old.catalog_name(old_shape);
        let new_catalog_name = new_package.catalog_name(new_shape);
        if old_catalog_name != new_catalog_name {
            emit(
                changes,
                format!("{held_by}/{name}"),
                Category::InterfaceRenamed,
                Some(old_catalog_name),
                Some(new_catalog_name),
            );
        }
        emit_number(
            changes,
            format!("{held_by}/{name}"),
            old_shape.interface,
            new_shape.interface,
        );
        if !new_shape.is_inline() {
            if interface_envelope_differs(old_shape.interface, new_shape.interface) {
                emit(
                    changes,
                    format!("{held_by}/{name}"),
                    Category::DocOnly,
                    None,
                    None,
                );
            }
            emit_visibility(
                changes,
                format!("{held_by}/{name}"),
                old_shape.visibility(),
                new_shape.visibility(),
            );
        }
        let nested = NestedScope {
            matching,
            old,
            new: new_package,
            old_shape: *old_shape,
            new_shape: *new_shape,
        };
        diff_interface(
            held_by,
            name,
            old_shape.interface,
            new_shape.interface,
            &nested,
            changes,
        );
    }
    for (new_key, new_shape) in &new_shapes {
        if !taken.contains(new_key) {
            emit(
                changes,
                format!("{pkg}/{}", new_shape.name),
                Category::DeclAdded,
                None,
                Some("interface".to_string()),
            );
        }
    }
}

/// Compares the number and the provisional flag of a matched interface pair
/// (driftsys/ridl#700). Both are covered by the catalog hash. A number that
/// differs is [`Category::InterfaceNumberChanged`], whatever the two flags; the
/// same number frozen in place by `ridl lock` is [`Category::InterfaceFrozen`].
/// A number 0 on either side, from a snapshot written before the lock existed,
/// was never allocated, so it is not compared: on the old side for a diff
/// forward from such a snapshot, on the new side for a diff in reverse. Two
/// frozen numbers are matched by number and never differ here.
fn emit_number(changes: &mut Vec<Change>, path: String, old: &v2::Interface, new: &v2::Interface) {
    emit_number_pair(
        changes,
        path,
        (old.number, old.provisional),
        (new.number, new.provisional),
    );
}

/// [`emit_number`] over a number and its provisional flag, which an interface
/// and a nested instance both carry.
fn emit_number_pair(changes: &mut Vec<Change>, path: String, old: (u32, bool), new: (u32, bool)) {
    if old.0 == 0 || new.0 == 0 {
        return;
    }
    let category = if old.0 != new.0 {
        Category::InterfaceNumberChanged
    } else if old.1 && !new.1 {
        Category::InterfaceFrozen
    } else {
        return;
    };
    emit(
        changes,
        path,
        category,
        Some(number_detail(old.0, old.1)),
        Some(number_detail(new.0, new.1)),
    );
}

/// A number as a change detail: `2`, or `2 (provisional)`.
fn number_detail(number: u32, provisional: bool) -> String {
    if provisional {
        format!("{number} (provisional)")
    } else {
        number.to_string()
    }
}

/// The instance walk of one old package: each nested-member instance that
/// [`InstanceMatching`] paired has its number compared with `emit_number_pair`
/// as a shape's is. The path is `<package>/<shape>/<member>[.<index>]`, with
/// the package that holds the new side. An instance with no counterpart is
/// not reported here.
fn diff_instances<'a>(old: &'a v2::Package, matching: &Matching<'a>, changes: &mut Vec<Change>) {
    for slot in old.instances() {
        let name = old.instance_name(&slot);
        let Some((held_by, new_slot)) = matching.instances.pair(&old.name, &name) else {
            continue;
        };
        emit_number_pair(
            changes,
            format!(
                "{}/{}/{}",
                held_by.name,
                new_slot.shape.name,
                instance_suffix(&new_slot)
            ),
            (slot.instance.number, slot.instance.provisional),
            (new_slot.instance.number, new_slot.instance.provisional),
        );
    }
}

/// The core interaction walk for one matched interface (used for both a
/// top-level interface and a service's inline shape).
fn diff_interface(
    pkg: &str,
    iface: &str,
    old: &v2::Interface,
    new: &v2::Interface,
    nested: &NestedScope<'_, '_>,
    changes: &mut Vec<Change>,
) {
    let old_live = live_interactions(old);
    let new_live = live_interactions(new);
    let old_reserved = reserved_names(old);
    let new_reserved = reserved_names(new);

    let old_live_names: BTreeSet<&str> = old_live.iter().map(|(name, ..)| *name).collect();
    let new_live_map: BTreeMap<&str, (u32, &v2::Decl)> = new_live
        .iter()
        .map(|(name, ord, decl)| (*name, (*ord, *decl)))
        .collect();

    // (name, old ordinal, new ordinal) for interactions present on both sides.
    let mut matched: Vec<(&str, u32, u32)> = Vec::new();
    // The new names of nested members renamed with their numbers kept.
    let mut renamed_new: BTreeSet<&str> = BTreeSet::new();

    for (name, old_ord, old_decl) in &old_live {
        let member_path = format!("{pkg}/{iface}/{name}");
        if let Some((new_ord, new_decl)) = new_live_map.get(name) {
            matched.push((name, *old_ord, *new_ord));
            diff_interaction(iface, &member_path, old_decl, new_decl, changes);
            diff_nested(nested, &member_path, old_decl, new_decl, changes);
        } else if let Some((new_name, new_ord, new_decl)) =
            nested.renamed_to(old_decl, &old_live_names)
        {
            // A nested member whose instances all kept their numbers under
            // another name, in the same slot: the sanctioned rename
            // (`ridl lock --rename`). It is one row, not a removal and an
            // addition.
            renamed_new.insert(new_name);
            matched.push((name, *old_ord, new_ord));
            let new_path = format!("{pkg}/{iface}/{new_name}");
            emit(
                changes,
                new_path.clone(),
                Category::NestedMemberRenamed,
                Some((*name).to_string()),
                Some(new_name.to_string()),
            );
            diff_interaction(iface, &new_path, old_decl, new_decl, changes);
            diff_nested(nested, &new_path, old_decl, new_decl, changes);
        } else if let Some(reserved_ord) = new_reserved.get(name) {
            // A tombstone must hold the retired interaction's own ordinal
            // (ridl §11). A tombstone placed elsewhere lets the surviving
            // interactions slide into the freed slot — a wire break that the
            // relative-order check below cannot see.
            if *reserved_ord == *old_ord {
                // A nested member's instances are interfaces of the unit: the
                // tombstone retires the slot, and the lock must retire each
                // instance number as well (ADR-0037).
                let live = nested.unretired(old_decl, None);
                if live.is_empty() {
                    emit_old_slot(
                        changes,
                        member_path,
                        Category::InteractionRetired,
                        Some(interaction_desc(old_decl)),
                        Some("reserved".to_string()),
                        *old_ord,
                        false,
                    );
                } else {
                    for suffix in live {
                        emit_instance_removed(changes, &format!("{member_path}{suffix}"));
                    }
                }
            } else {
                emit_old_slot(
                    changes,
                    member_path,
                    Category::InteractionRemoved,
                    Some(format!(
                        "{} at ordinal {old_ord}",
                        interaction_desc(old_decl)
                    )),
                    Some(format!("reserved at ordinal {reserved_ord}")),
                    *old_ord,
                    false,
                );
            }
        } else {
            emit_old_slot(
                changes,
                member_path,
                Category::InteractionRemoved,
                Some(interaction_desc(old_decl)),
                None,
                *old_ord,
                false,
            );
        }
    }

    // A tombstone is a permanent wire reservation (ridl §11). Dropping one, or
    // moving it, lets every later interaction slide down into the freed slot —
    // a wire break invisible to the relative-order check below.
    for (name, old_ord) in &old_reserved {
        if new_live_map.contains_key(name) {
            continue; // handled as ReservedNameRedeclared below.
        }
        match new_reserved.get(name) {
            Some(new_ord) if new_ord == old_ord => {}
            Some(new_ord) => emit(
                changes,
                format!("{pkg}/{iface}/{name}"),
                Category::InteractionReordered,
                Some(format!("reserved at ordinal {old_ord}")),
                Some(format!("reserved at ordinal {new_ord}")),
            ),
            None => emit_old_slot(
                changes,
                format!("{pkg}/{iface}/{name}"),
                Category::InteractionRemoved,
                Some(format!("reserved at ordinal {old_ord}")),
                None,
                *old_ord,
                true,
            ),
        }
    }

    let anchor_ordinals = anchor_ordinals(&matched, new, &old_live_names, &old_reserved);

    // A tombstone minted for a name the old snapshot never held reserves a
    // fresh slot. At the end of the body that is harmless; written earlier it
    // pushes every later interaction down one slot — the same wire break as an
    // inserted interaction, and the last shift cause that would otherwise reach
    // no `Change` at all.
    for (name, new_ord) in &new_reserved {
        if old_live_names.contains(name) || old_reserved.contains_key(name) {
            continue;
        }
        let category = if anchor_ordinals.iter().any(|&anchor| anchor > *new_ord) {
            Category::InteractionInserted
        } else {
            Category::InteractionAppended
        };
        emit(
            changes,
            format!("{pkg}/{iface}/{name}"),
            category,
            None,
            Some(format!("reserved at ordinal {new_ord}")),
        );
    }

    // The first nested member of an interface that another interface nests is
    // reported once, as the depth it introduces.
    let mut depth_reported = old_live.iter().any(|(_, _, decl)| is_nested(decl));
    for (name, new_ord, new_decl) in &new_live {
        if old_live_names.contains(name) || renamed_new.contains(name) {
            continue;
        }
        let member_path = format!("{pkg}/{iface}/{name}");
        if old_reserved.contains_key(name) {
            emit_old_slot(
                changes,
                member_path,
                Category::ReservedNameRedeclared,
                Some("reserved".to_string()),
                Some(interaction_desc(new_decl)),
                old_reserved[name],
                true,
            );
        } else {
            let mut category = if anchor_ordinals.iter().any(|&anchor| anchor > *new_ord) {
                Category::InteractionInserted
            } else {
                Category::InteractionAppended
            };
            if is_nested(new_decl) && !depth_reported {
                depth_reported = true;
                let slot_reused = old_live.iter().any(|(_, ord, _)| ord == new_ord)
                    || old_reserved.values().any(|ord| ord == new_ord);
                if nested.is_nested_target()
                    && category == Category::InteractionAppended
                    && !slot_reused
                {
                    category = Category::NestedDepthIntroduced;
                } else if nested.is_nested_target() {
                    // An insertion or a reused slot stays the breaking row it
                    // is; the depth is reported beside it.
                    emit(
                        changes,
                        member_path.clone(),
                        Category::NestedDepthIntroduced,
                        None,
                        Some(interaction_desc(new_decl)),
                    );
                }
            }
            emit(
                changes,
                member_path,
                category,
                None,
                Some(interaction_desc(new_decl)),
            );
        }
    }

    detect_reorders(pkg, iface, &matched, changes);
}

// ==========================================================================
// Nested interface members (ADR-0037).
// ==========================================================================

/// What the member rows of one matched interface read besides the interface
/// bodies: the number matching of the whole comparison (the shape pairs, the
/// retired numbers and the instance pairing), the two packages and the two
/// shapes whose bodies are walked.
struct NestedScope<'a, 'm> {
    matching: &'m Matching<'a>,
    old: &'a v2::Package,
    new: &'a v2::Package,
    old_shape: v2::InterfaceShape<'a>,
    new_shape: v2::InterfaceShape<'a>,
}

impl<'a> NestedScope<'a, '_> {
    /// The instances of the old member `member`, in index order.
    fn old_instances(&self, member: &str) -> Vec<v2::InstanceSlot<'a>> {
        self.old
            .instances()
            .filter(|slot| {
                std::ptr::eq(slot.shape.interface, self.old_shape.interface)
                    && slot.member.name == member
            })
            .collect()
    }

    /// Whether another interface of the new side nests the new shape. The
    /// nested references are compared as qualified names ([`qualified_target`]);
    /// an inline shape of a service has none.
    fn is_nested_target(&self) -> bool {
        !self.new_shape.is_inline()
            && self
                .matching
                .instances
                .is_nested_target(&format!("{}.{}", self.new.name, self.new_shape.name))
    }

    /// The old instances of `member` that are lost ([`is_lost`]) when the
    /// member's counterpart on the new side is `counterpart`, each as the
    /// path suffix that names it: empty for the named form, `.<index>` for
    /// the indexed form.
    fn unretired(&self, old_decl: &v2::Decl, counterpart: Option<&v2::Decl>) -> Vec<String> {
        self.old_instances(&old_decl.name)
            .into_iter()
            .filter(|slot| is_lost(&self.matching.instances, self.old, slot, counterpart))
            .map(|slot| {
                slot.index
                    .map_or_else(String::new, |index| format!(".{index}"))
            })
            .collect()
    }

    /// Whether the old target `before` and the new target `after`, both
    /// qualified, name one interface: the same name, or an interface whose
    /// frozen number pass 1 paired under another name (a target renamed with
    /// `ridl lock --rename`).
    fn same_target(&self, before: &str, after: &str) -> bool {
        before == after
            || before.rsplit_once('.').is_some_and(|(package, name)| {
                self.matching.paired_name(package, name).as_deref() == Some(after)
            })
    }

    /// The new nested member that the instances of the old member `old_decl`
    /// moved to with their numbers: the same slot of the new body, the same
    /// form, another name. An instance with no counterpart is a lowered count
    /// and is judged by the member row. `None` when no instance has a
    /// counterpart, when a counterpart lands on another member, shape or
    /// index, or when the new name was a live name of the old body.
    fn renamed_to(
        &self,
        old_decl: &v2::Decl,
        old_live_names: &BTreeSet<&str>,
    ) -> Option<(&'a str, u32, &'a v2::Decl)> {
        if !is_nested(old_decl) {
            return None;
        }
        let mut target: Option<&'a v2::Decl> = None;
        for slot in self.old_instances(&old_decl.name) {
            let name = self.old.instance_name(&slot);
            let Some((_, found)) = self.matching.instances.pair(&self.old.name, &name) else {
                continue;
            };
            if !std::ptr::eq(found.shape.interface, self.new_shape.interface)
                || found.index != slot.index
            {
                return None;
            }
            match target {
                Some(decl) if !std::ptr::eq(decl, found.member) => return None,
                _ => target = Some(found.member),
            }
        }
        let decl = target?;
        (decl.name != old_decl.name
            && decl.ordinal == old_decl.ordinal
            && !old_live_names.contains(decl.name.as_str()))
        .then_some((decl.name.as_str(), decl.ordinal, decl))
    }
}

/// The qualified name of the interface a nested member names. The checker
/// writes a target of the declaring package bare and any other target
/// qualified; an interface name holds no dot.
fn qualified_target(package: &str, reference: &str) -> String {
    if reference.contains('.') {
        reference.to_string()
    } else {
        format!("{package}.{reference}")
    }
}

/// Whether the old instance `slot` of `package` lost its number: it is not
/// kept by an instance of `counterpart`, the new member that stands for its
/// member, and its number is not retired in the unit. An instance whose
/// number moved to another member is not kept: the number now serves that
/// member, and only a retired entry sanctions the removal of an instance.
fn is_lost(
    matching: &InstanceMatching<'_>,
    package: &v2::Package,
    slot: &v2::InstanceSlot<'_>,
    counterpart: Option<&v2::Decl>,
) -> bool {
    let kept = matching
        .pair(&package.name, &package.instance_name(slot))
        .is_some_and(|(_, found)| counterpart.is_some_and(|decl| std::ptr::eq(found.member, decl)));
    let retired = frozen_number(slot.instance.number, slot.instance.provisional)
        && matching.retires(v2::unit_of(package), slot.instance.number);
    !kept && !retired
}

/// The member name of an instance, with `.<index>` for the indexed form.
fn instance_suffix(slot: &v2::InstanceSlot<'_>) -> String {
    match slot.index {
        Some(index) => format!("{}.{index}", slot.member.name),
        None => slot.member.name.clone(),
    }
}

/// Whether `decl` is a nested member.
fn is_nested(decl: &v2::Decl) -> bool {
    matches!(decl.kind, Some(v2::decl::Kind::NestedMember(_)))
}

/// An instance of a nested member that left the new side with a live number:
/// an interface removed without a retired entry.
fn emit_instance_removed(changes: &mut Vec<Change>, path: &str) {
    emit(
        changes,
        path.to_string(),
        Category::DeclRemoved,
        Some("interface".to_string()),
        None,
    );
}

/// Compares two nested members of one name, or of one slot under a renamed
/// name: the target interface, the form, and the count. The instances' own
/// numbers are compared by [`diff_instances`]. Nothing is reported for a
/// pair that is not two nested members.
fn diff_nested(
    scope: &NestedScope<'_, '_>,
    path: &str,
    old: &v2::Decl,
    new: &v2::Decl,
    changes: &mut Vec<Change>,
) {
    let (Some(v2::decl::Kind::NestedMember(a)), Some(v2::decl::Kind::NestedMember(b))) =
        (&old.kind, &new.kind)
    else {
        return;
    };
    // The checker writes a target of the declaring package bare, so the two
    // references are compared as qualified names of their own packages.
    let before = qualified_target(&scope.old.name, &a.interface_ref);
    let after = qualified_target(&scope.new.name, &b.interface_ref);
    if !scope.same_target(&before, &after) {
        emit(
            changes,
            path.to_string(),
            Category::NestedTargetChanged,
            Some(before),
            Some(after),
        );
    }
    match (a.count, b.count) {
        (Some(before), Some(after)) if after > before => emit(
            changes,
            path.to_string(),
            Category::NestedCountRaised,
            Some(before.to_string()),
            Some(after.to_string()),
        ),
        (Some(before), Some(after)) if after < before => {
            let live = scope.unretired(old, Some(new));
            if live.is_empty() {
                emit(
                    changes,
                    path.to_string(),
                    Category::NestedCountLowered,
                    Some(before.to_string()),
                    Some(after.to_string()),
                );
            }
            for suffix in live {
                emit_instance_removed(changes, &format!("{path}{suffix}"));
            }
        }
        // The named and the indexed form are not one member: the instances
        // sit under other lock keys. A removal and an addition, never a
        // rename.
        (None, Some(_)) | (Some(_), None) => {
            emit_old_slot(
                changes,
                path.to_string(),
                Category::InteractionRemoved,
                Some(interaction_desc(old)),
                None,
                old.ordinal,
                false,
            );
            emit(
                changes,
                path.to_string(),
                Category::InteractionAppended,
                None,
                Some(interaction_desc(new)),
            );
        }
        _ => {}
    }
}

/// Flags surviving interactions whose relative order within the interface
/// changed. An absolute-ordinal change that preserves relative order is a
/// consequence of a slot added or released elsewhere and is not reported here;
/// see the module documentation for why every such cause is independently
/// reported as breaking.
fn detect_reorders(
    pkg: &str,
    iface: &str,
    matched: &[(&str, u32, u32)],
    changes: &mut Vec<Change>,
) {
    let old_rank = rank_by(matched, |(_, old_ord, _)| *old_ord);
    let new_rank = rank_by(matched, |(_, _, new_ord)| *new_ord);
    for (name, old_ord, new_ord) in matched {
        if old_rank[name] != new_rank[name] {
            emit(
                changes,
                format!("{pkg}/{iface}/{name}"),
                Category::InteractionReordered,
                Some(old_ord.to_string()),
                Some(new_ord.to_string()),
            );
        }
    }
}

/// Ranks matched interaction names by a chosen ordinal, returning name → rank.
fn rank_by<'a>(
    matched: &[(&'a str, u32, u32)],
    key: impl Fn(&(&'a str, u32, u32)) -> u32,
) -> BTreeMap<&'a str, usize> {
    let mut order: Vec<&(&'a str, u32, u32)> = matched.iter().collect();
    order.sort_by_key(|entry| key(entry));
    order
        .iter()
        .enumerate()
        .map(|(rank, (name, _, _))| (*name, rank))
        .collect()
}

/// The new-side ordinals of the slots that existed before the change —
/// surviving interactions and the tombstones of names the old snapshot already
/// held. A new slot sitting before any of these was inserted, not appended. A
/// tombstone minted in this change is new content, so it is not itself an
/// anchor.
fn anchor_ordinals(
    matched: &[(&str, u32, u32)],
    new: &v2::Interface,
    old_live_names: &BTreeSet<&str>,
    old_reserved: &BTreeMap<&str, u32>,
) -> Vec<u32> {
    let mut ordinals: Vec<u32> = matched.iter().map(|(_, _, new_ord)| *new_ord).collect();
    for decl in &new.interactions {
        if let Some(v2::decl::Kind::ReservedSlot(reserved)) = &decl.kind
            && let Some(name) = reserved.name.as_deref()
            && (old_live_names.contains(name) || old_reserved.contains_key(name))
        {
            ordinals.push(decl.ordinal);
        }
    }
    ordinals
}

/// Compares two matched interactions of the same name: kind, then the
/// kind-specific contract-carrying fields, then the doc envelope. `iface` is the
/// enclosing interface name, needed to derive an inline `T | E` transport
/// identity (ADR-0008 decision 4).
fn diff_interaction(
    iface: &str,
    path: &str,
    old: &v2::Decl,
    new: &v2::Decl,
    changes: &mut Vec<Change>,
) {
    if envelope_differs(old, new) || member_docs_differ(&old.kind, &new.kind) {
        emit(changes, path.to_string(), Category::DocOnly, None, None);
    }
    emit_visibility(changes, path.to_string(), old.visibility, new.visibility);

    // The declared payload limit is compared once for any pair of the same
    // kind; a kind change is reported alone as `KindChanged`.
    if old.limit != new.limit && kind_discriminant(&old.kind) == kind_discriminant(&new.kind) {
        emit(
            changes,
            path.to_string(),
            Category::LimitChanged,
            Some(limit_str(old.limit)),
            Some(limit_str(new.limit)),
        );
    }

    use v2::decl::Kind;
    // A parameter's doc fields are compared above, so `params` below is
    // compared without them: a parameter doc edit is not `ParamsChanged`.
    match (
        &without_member_docs(&old.kind),
        &without_member_docs(&new.kind),
    ) {
        (Some(Kind::SignalDef(a)), Some(Kind::SignalDef(b))) => {
            if a.family != b.family {
                emit(
                    changes,
                    path.to_string(),
                    Category::InteractionClassChanged,
                    Some(class_str(a.family, 0)),
                    Some(class_str(b.family, 0)),
                );
            }
            if a.payload != b.payload {
                emit(
                    changes,
                    path.to_string(),
                    Category::PayloadChanged,
                    Some(a.payload.clone()),
                    Some(b.payload.clone()),
                );
            }
            if a.declared_init != b.declared_init || a.init != b.init {
                emit(
                    changes,
                    path.to_string(),
                    Category::InitChanged,
                    Some(signal_init_str(a)),
                    Some(signal_init_str(b)),
                );
            }
            if a.timing != b.timing {
                emit(
                    changes,
                    path.to_string(),
                    Category::TimingChanged,
                    Some(timing_str(a.timing.as_ref())),
                    Some(timing_str(b.timing.as_ref())),
                );
            }
        }
        (Some(Kind::EventDef(a)), Some(Kind::EventDef(b))) => {
            if a.family != b.family {
                emit(
                    changes,
                    path.to_string(),
                    Category::InteractionClassChanged,
                    Some(class_str(a.family, 0)),
                    Some(class_str(b.family, 0)),
                );
            }
            if a.payload != b.payload {
                emit(
                    changes,
                    path.to_string(),
                    Category::PayloadChanged,
                    Some(a.payload.clone()),
                    Some(b.payload.clone()),
                );
            }
            if a.timing != b.timing {
                emit(
                    changes,
                    path.to_string(),
                    Category::TimingChanged,
                    Some(timing_str(a.timing.as_ref())),
                    Some(timing_str(b.timing.as_ref())),
                );
            }
        }
        (Some(Kind::CommandDef(a)), Some(Kind::CommandDef(b))) => {
            if a.family != b.family || a.shape != b.shape {
                emit(
                    changes,
                    path.to_string(),
                    Category::InteractionClassChanged,
                    Some(class_str(a.family, a.shape)),
                    Some(class_str(b.family, b.shape)),
                );
            }
            if !params_equal(&a.params, &b.params) {
                emit(
                    changes,
                    path.to_string(),
                    Category::ParamsChanged,
                    Some(params_str(&a.params)),
                    Some(params_str(&b.params)),
                );
            }
            diff_contracts(path, &a.contracts, &b.contracts, changes);
            // The declared RPC bounds travel as their own category, not as
            // `TimingChanged`: the `min` direction inverts on an RPC
            // (ADR-0015 decision 8).
            if a.timing != b.timing {
                emit(
                    changes,
                    path.to_string(),
                    Category::RpcBoundChanged,
                    Some(timing_str(a.timing.as_ref())),
                    Some(timing_str(b.timing.as_ref())),
                );
            }
        }
        (Some(Kind::QueryDef(a)), Some(Kind::QueryDef(b))) => {
            if a.family != b.family {
                emit(
                    changes,
                    path.to_string(),
                    Category::InteractionClassChanged,
                    Some(class_str(a.family, 0)),
                    Some(class_str(b.family, 0)),
                );
            }
            if !params_equal(&a.params, &b.params) {
                emit(
                    changes,
                    path.to_string(),
                    Category::ParamsChanged,
                    Some(params_str(&a.params)),
                    Some(params_str(&b.params)),
                );
            }
            if !returns_equal(a.return_type.as_ref(), b.return_type.as_ref()) {
                emit(
                    changes,
                    path.to_string(),
                    Category::ReturnChanged,
                    Some(return_str(iface, old.ordinal, a.return_type.as_ref())),
                    Some(return_str(iface, new.ordinal, b.return_type.as_ref())),
                );
            }
            diff_contracts(path, &a.contracts, &b.contracts, changes);
            // As on a command: the declared RPC bounds are their own category
            // (ADR-0015 decision 8).
            if a.timing != b.timing {
                emit(
                    changes,
                    path.to_string(),
                    Category::RpcBoundChanged,
                    Some(timing_str(a.timing.as_ref())),
                    Some(timing_str(b.timing.as_ref())),
                );
            }
        }
        (Some(Kind::FixedDef(a)), Some(Kind::FixedDef(b))) => {
            if a.payload != b.payload {
                emit(
                    changes,
                    path.to_string(),
                    Category::PayloadChanged,
                    Some(field_type_opt_str(a.payload.as_ref())),
                    Some(field_type_opt_str(b.payload.as_ref())),
                );
            }
        }
        // A nested member's target and count are compared by `diff_nested`,
        // which reads the instance pairing; its doc fields and visibility are
        // compared above.
        (Some(Kind::NestedMember(_)), Some(Kind::NestedMember(_))) => {}
        (old_kind, new_kind) => {
            emit(
                changes,
                path.to_string(),
                Category::KindChanged,
                Some(kind_name_opt(old_kind).to_string()),
                Some(kind_name_opt(new_kind).to_string()),
            );
        }
    }
}

// ==========================================================================
// Services.
// ==========================================================================

fn diff_services(pkg: &str, old: &[v2::Service], new: &[v2::Service], changes: &mut Vec<Change>) {
    let old_by: BTreeMap<&str, &v2::Service> = old.iter().map(|s| (s.name.as_str(), s)).collect();
    let new_by: BTreeMap<&str, &v2::Service> = new.iter().map(|s| (s.name.as_str(), s)).collect();

    for (name, old_svc) in &old_by {
        match new_by.get(name) {
            Some(new_svc) => diff_service(pkg, name, old_svc, new_svc, changes),
            None => emit(
                changes,
                format!("{pkg}/{name}"),
                Category::DeclRemoved,
                Some("service".to_string()),
                None,
            ),
        }
    }
    for name in new_by.keys() {
        if !old_by.contains_key(name) {
            emit(
                changes,
                format!("{pkg}/{name}"),
                Category::DeclAdded,
                None,
                Some("service".to_string()),
            );
        }
    }
}

fn diff_service(
    pkg: &str,
    name: &str,
    old: &v2::Service,
    new: &v2::Service,
    changes: &mut Vec<Change>,
) {
    let path = format!("{pkg}/{name}");
    if service_envelope_differs(old, new) {
        emit(changes, path.clone(), Category::DocOnly, None, None);
    }
    emit_visibility(changes, path.clone(), old.visibility, new.visibility);

    // The `INLINE` slot marks the inline form (ADR-0015 decision 14: one
    // inline shape, never mixed with named shapes). A switch between the two
    // forms stays `ServiceChanged` — extraction rewrites the transport
    // identity of every fallible query in the shape (ADR-0015 decision 15) —
    // while a changed list is read as a set by `diff_service_set` (decision
    // 19 as amended on 2026-09-15, which narrows `ServiceChanged` to the form
    // switch). Two inline shapes are not diffed here: an inline shape is an
    // interface with its own lock number, and `diff_interfaces` matched it by
    // that number, so its body was compared there — under this service's
    // name when the number was found under it, or under the name of whichever
    // service holds the number now.
    match (inline_shape(old), inline_shape(new)) {
        (Some(_), Some(_)) => {}
        (None, None) => diff_service_set(pkg, name, old, new, changes),
        (old_inline, new_inline) => {
            emit(
                changes,
                path,
                Category::ServiceChanged,
                Some(form_desc(old_inline.is_some()).to_string()),
                Some(form_desc(new_inline.is_some()).to_string()),
            );
        }
    }
}

/// The set walk of one matched named-form service (ADR-0015 decision 19 as
/// amended on 2026-09-15): a service's list is a set of interface references,
/// keyed on the canonical reference the checker lowered. An interface in one
/// set and not the other is `ServiceInterfaceRemoved` or
/// `ServiceInterfaceAdded`; the list's order carries nothing, so a reorder is
/// no change. A `reserved` slot the IR may still carry is ignored: a set holds
/// no tombstone. The change path is `<package>/<service>/<reference>`, the
/// reference whole because two references may share a final segment.
fn diff_service_set(
    pkg: &str,
    svc: &str,
    old: &v2::Service,
    new: &v2::Service,
    changes: &mut Vec<Change>,
) {
    let old_refs = interface_refs(old);
    let new_refs = interface_refs(new);
    for reference in old_refs.difference(&new_refs) {
        emit(
            changes,
            format!("{pkg}/{svc}/{reference}"),
            Category::ServiceInterfaceRemoved,
            Some((*reference).to_string()),
            None,
        );
    }
    for reference in new_refs.difference(&old_refs) {
        emit(
            changes,
            format!("{pkg}/{svc}/{reference}"),
            Category::ServiceInterfaceAdded,
            None,
            Some((*reference).to_string()),
        );
    }
}

// ==========================================================================
// Collectors.
// ==========================================================================

/// The live interactions of an interface — every member that is not a reserved
/// tombstone — as (name, ordinal, decl).
fn live_interactions(iface: &v2::Interface) -> Vec<(&str, u32, &v2::Decl)> {
    iface
        .interactions
        .iter()
        .filter_map(|decl| match &decl.kind {
            Some(v2::decl::Kind::ReservedSlot(_)) | None => None,
            Some(_) => Some((decl.name.as_str(), decl.ordinal, decl)),
        })
        .collect()
}

/// The names retired by `reserved` tombstones in an interface body, each with
/// the ordinal its tombstone holds.
fn reserved_names(iface: &v2::Interface) -> BTreeMap<&str, u32> {
    iface
        .interactions
        .iter()
        .filter_map(|decl| match &decl.kind {
            Some(v2::decl::Kind::ReservedSlot(reserved)) => {
                reserved.name.as_deref().map(|name| (name, decl.ordinal))
            }
            _ => None,
        })
        .collect()
}

/// The inline shape of a service, when it carries one — the `INLINE` slot
/// that marks the inline form (ADR-0015 decision 14).
fn inline_shape(service: &v2::Service) -> Option<&v2::Interface> {
    service.shapes.iter().find_map(|slot| match &slot.kind {
        Some(v2::service_shape::Kind::Inline(interface)) => Some(interface),
        _ => None,
    })
}

/// The interface references of a service's set — every `InterfaceRef` slot,
/// by its canonical reference. An inline or `reserved` slot is not a member.
fn interface_refs(service: &v2::Service) -> BTreeSet<&str> {
    service
        .shapes
        .iter()
        .filter_map(|slot| match &slot.kind {
            Some(v2::service_shape::Kind::InterfaceRef(reference)) => Some(reference.as_str()),
            _ => None,
        })
        .collect()
}

/// Enum values or enum-set bits with every explicit number set to 0, so that
/// `==` over two sorted lists asks whether they differ in anything but their
/// numbers.
fn without_numbers(mut values: Vec<v2::EnumValue>) -> Vec<v2::EnumValue> {
    for value in &mut values {
        value.value = 0;
    }
    values
}

/// Compare types recursively, treating inline constraints like named ones.
fn field_types_equal(old: Option<&v2::FieldType>, new: Option<&v2::FieldType>) -> bool {
    let (Some(old), Some(new)) = (old, new) else {
        return old == new;
    };
    let mut new = new.clone();
    use v2::field_type::Kind;
    match (&old.kind, &mut new.kind) {
        (Some(Kind::InlineScalar(old)), Some(Kind::InlineScalar(new))) => {
            if crate::classify::constraints_equal(old.constraint.as_ref(), new.constraint.as_ref())
            {
                new.constraint = old.constraint.clone();
            }
        }
        (Some(Kind::Tuple(old)), Some(Kind::Tuple(new))) => {
            for (old, new) in old.fields.iter().zip(&mut new.fields) {
                if field_types_equal(old.r#type.as_ref(), new.r#type.as_ref()) {
                    new.r#type = old.r#type.clone();
                }
            }
        }
        (Some(Kind::Array(old)), Some(Kind::Array(new))) => {
            if field_types_equal(old.element.as_deref(), new.element.as_deref()) {
                new.element = old.element.clone();
            }
        }
        (Some(Kind::Map(old)), Some(Kind::Map(new))) => {
            if field_types_equal(old.key.as_deref(), new.key.as_deref()) {
                new.key = old.key.clone();
            }
            if field_types_equal(old.value.as_deref(), new.value.as_deref()) {
                new.value = old.value.clone();
            }
        }
        _ => {}
    }
    old == &new
}

fn params_equal(old: &[v2::Param], new: &[v2::Param]) -> bool {
    let mut new = new.to_vec();
    for (old, new) in old.iter().zip(&mut new) {
        if field_types_equal(old.r#type.as_ref(), new.r#type.as_ref()) {
            new.r#type = old.r#type.clone();
        }
    }
    old == new
}

fn returns_equal(old: Option<&v2::ReturnType>, new: Option<&v2::ReturnType>) -> bool {
    let (Some(old), Some(new)) = (old, new) else {
        return old == new;
    };
    let mut new = new.clone();
    if let (Some(v2::return_type::Kind::Value(old)), Some(v2::return_type::Kind::Value(new))) =
        (&old.kind, &mut new.kind)
        && field_types_equal(Some(old), Some(new))
    {
        *new = old.clone();
    }
    old == &new
}

/// Compare every struct member with recursive inline constraint equality.
fn structs_equal(old: &v2::StructDef, new: &v2::StructDef) -> bool {
    let mut new = new.clone();
    for (old, new) in old.members.iter().zip(&mut new.members) {
        if let (
            Some(v2::struct_member::Member::Field(old)),
            Some(v2::struct_member::Member::Field(new)),
        ) = (&old.member, &mut new.member)
            && field_types_equal(old.r#type.as_ref(), new.r#type.as_ref())
        {
            new.r#type = old.r#type.clone();
        }
    }
    old == &new
}

/// Whether a field that both bodies hold, by name, differs in more than its
/// ordinal.
fn shared_fields_differ(old: &v2::StructDef, new: &v2::StructDef) -> bool {
    fn fields(def: &v2::StructDef) -> impl Iterator<Item = &v2::Field> {
        def.members
            .iter()
            .filter_map(|member| match &member.member {
                Some(v2::struct_member::Member::Field(field)) => Some(&**field),
                _ => None,
            })
    }
    let new: BTreeMap<&str, &v2::Field> = fields(new).map(|f| (f.name.as_str(), f)).collect();
    fields(old).any(|old| {
        new.get(old.name.as_str()).is_some_and(|new| {
            let mut aligned = (*new).clone();
            aligned.ordinal = old.ordinal;
            if field_types_equal(old.r#type.as_ref(), new.r#type.as_ref()) {
                aligned.r#type = old.r#type.clone();
            }
            *old != aligned
        })
    })
}

/// Whether an arm that both bodies hold, by name, differs in more than its
/// ordinal.
fn shared_arms_differ(old: &v2::UnionDef, new: &v2::UnionDef) -> bool {
    old.arms.iter().any(|old| {
        new.arms.iter().any(|new| {
            new.name == old.name
                && *old
                    != v2::UnionArm {
                        ordinal: old.ordinal,
                        ..new.clone()
                    }
        })
    })
}

fn struct_tombstones(def: &v2::StructDef) -> Vec<v2::Reserved> {
    def.members
        .iter()
        .filter_map(|member| match &member.member {
            Some(v2::struct_member::Member::Reserved(reserved)) => Some(reserved.clone()),
            _ => None,
        })
        .collect()
}

/// Whether the tombstones of two bodies differ, whatever their ordinals. Each
/// side is its live members with their slots, then its tombstones. A tombstone
/// that retires a member removed in the same edit is part of the removal and
/// does not count.
fn tombstones_differ(
    (old_members, old): (&[(String, i64)], &[v2::Reserved]),
    (new_members, new): (&[(String, i64)], &[v2::Reserved]),
) -> bool {
    let retires = |tombstone: &v2::Reserved| {
        old_members.iter().any(|(name, slot)| {
            !new_members.iter().any(|(live, _)| live == name)
                && match (&tombstone.name, tombstone.value) {
                    (Some(retired), _) => retired == name,
                    (None, Some(value)) => value == *slot,
                    (None, None) => i64::from(tombstone.ordinal) == *slot,
                }
        })
    };
    let mut old: Vec<_> = old.iter().map(tombstone_key).collect();
    let mut new: Vec<_> = new
        .iter()
        .filter(|tombstone| !retires(tombstone))
        .map(tombstone_key)
        .collect();
    old.sort();
    new.sort();
    old != new
}

// The four `*_ignoring_order` helpers return a body with its member order
// removed, so that `==` over two of them asks whether the bodies are equal
// once order is ignored — the question `diff_decl` and `diff_composite` need
// to tell a pure reorder from a reorder combined with a content change. Each removes exactly
// two things from what `a == b` compares: the order of the members, and every
// field whose value is derived from position (the 1-based `ordinal` of a
// struct field, a union arm, and a struct or union tombstone — typl §7.4).
// Everything else stays in the comparison: member names, types, inits, the
// explicit value of an enum value or enum-set bit, the retired identity of a
// tombstone, and the container's own fields. The members' doc fields are not
// there to compare: `diff_decl` removes them first ([`without_member_docs`]).

/// A struct body with its member order removed (see above). Fields and
/// tombstones share the `members` list and one ordinal counter, so both have
/// the ordinal cleared and both are sorted, fields before tombstones.
fn struct_ignoring_order(def: &v2::StructDef) -> v2::StructDef {
    use v2::struct_member::Member;
    let mut def = def.clone();
    for member in &mut def.members {
        match &mut member.member {
            Some(Member::Field(field)) => field.ordinal = 0,
            Some(Member::Reserved(reserved)) => reserved.ordinal = 0,
            None => {}
        }
    }
    def.members.sort_by_key(|member| match &member.member {
        Some(Member::Field(field)) => (0, Some(field.name.clone()), None),
        Some(Member::Reserved(reserved)) => (1, reserved.name.clone(), reserved.value),
        None => (2, None, None),
    });
    def
}

/// An enum body with its member order removed (see above). An enum value
/// carries no ordinal — its number is explicit content and stays compared —
/// and an enum tombstone's ordinal is always 0, so only the two lists are
/// sorted.
fn enum_ignoring_order(def: &v2::EnumDef) -> v2::EnumDef {
    let mut def = def.clone();
    def.values.sort_by_key(|value| value.name.clone());
    def.reserved.sort_by_key(tombstone_key);
    def
}

/// An enum-set body with its member order removed (see above). A bit carries
/// no ordinal — its bit position is explicit content and stays compared —
/// so only the list is sorted.
fn enum_set_ignoring_order(def: &v2::EnumSetDef) -> v2::EnumSetDef {
    let mut def = def.clone();
    def.bits.sort_by_key(|bit| bit.name.clone());
    def
}

/// A union body with its member order removed (see above). Arms and
/// tombstones are two lists over one ordinal counter, so both have the
/// ordinal cleared and both are sorted.
fn union_ignoring_order(def: &v2::UnionDef) -> v2::UnionDef {
    let mut def = def.clone();
    for arm in &mut def.arms {
        arm.ordinal = 0;
    }
    def.arms.sort_by_key(|arm| arm.name.clone());
    for reserved in &mut def.reserved {
        reserved.ordinal = 0;
    }
    def.reserved.sort_by_key(tombstone_key);
    def
}

/// The retired identity of a tombstone — its name in a struct or union body,
/// its value in an enum body — as a sort key.
fn tombstone_key(reserved: &v2::Reserved) -> (Option<String>, Option<i64>) {
    (reserved.name.clone(), reserved.value)
}

// ==========================================================================
// Envelope comparison.
// ==========================================================================

/// Whether anything in the doc envelope changed.
///
/// Visibility is deliberately **not** part of this comparison. It is metadata
/// in the surface grammar, but it is not metadata to a consumer: `internal`
/// maps to a target's package-private mechanism — Rust `pub(crate)`, a
/// non-exported TypeScript member (ADR-0002 §8) — so narrowing it deletes the
/// declaration from every out-of-package consumer. It travels as its own
/// category so it can be classified by direction.
fn envelope_differs(old: &v2::Decl, new: &v2::Decl) -> bool {
    old.doc != new.doc
        || old.labels != new.labels
        || old.deprecated != new.deprecated
        || old.links != new.links
        || old.see != new.see
        || old.since != new.since
}

/// The same comparison as [`envelope_differs`], over an interface. The body is
/// identical but the parameter type is not, and `Decl`, `Interface`, and
/// `Service` are three unrelated generated structs with no shared trait, so none
/// can call another without a trait written only to join them. The third copy is
/// [`service_envelope_differs`].
fn interface_envelope_differs(old: &v2::Interface, new: &v2::Interface) -> bool {
    old.doc != new.doc
        || old.labels != new.labels
        || old.deprecated != new.deprecated
        || old.links != new.links
        || old.see != new.see
        || old.since != new.since
}

/// The third copy, over a service — named rather than inlined so all three are
/// greppable together.
fn service_envelope_differs(old: &v2::Service, new: &v2::Service) -> bool {
    old.doc != new.doc
        || old.labels != new.labels
        || old.deprecated != new.deprecated
        || old.links != new.links
        || old.see != new.see
        || old.since != new.since
}

/// The doc fields of one member of a declaration body — a struct field, an
/// enum value, an enum-set bit, a union arm or a parameter. `labels` and
/// `deprecated` are empty on the members that do not carry them.
#[derive(PartialEq)]
struct MemberDocs<'a> {
    doc: &'a str,
    labels: &'a [String],
    deprecated: Option<&'a str>,
    links: &'a [v2::DocLink],
    see: &'a [v2::DocLink],
    since: &'a [String],
}

/// The doc fields of every member of a declaration body, by member name.
fn member_docs(kind: &Option<v2::decl::Kind>) -> BTreeMap<&str, MemberDocs<'_>> {
    use v2::decl::Kind;
    let mut docs = BTreeMap::new();
    match kind {
        Some(Kind::StructDef(def)) => {
            for member in &def.members {
                if let Some(v2::struct_member::Member::Field(field)) = &member.member {
                    docs.insert(
                        field.name.as_str(),
                        MemberDocs {
                            doc: &field.doc,
                            labels: &field.labels,
                            deprecated: field.deprecated.as_deref(),
                            links: &field.links,
                            see: &field.see,
                            since: &field.since,
                        },
                    );
                }
            }
        }
        Some(Kind::EnumDef(v2::EnumDef { values, .. }))
        | Some(Kind::EnumSetDef(v2::EnumSetDef { bits: values, .. })) => {
            for value in values {
                docs.insert(
                    value.name.as_str(),
                    MemberDocs {
                        doc: &value.doc,
                        labels: &[],
                        deprecated: None,
                        links: &value.links,
                        see: &value.see,
                        since: &value.since,
                    },
                );
            }
        }
        Some(Kind::UnionDef(def)) => {
            for arm in &def.arms {
                docs.insert(
                    arm.name.as_str(),
                    MemberDocs {
                        doc: &arm.doc,
                        labels: &[],
                        deprecated: None,
                        links: &arm.links,
                        see: &arm.see,
                        since: &arm.since,
                    },
                );
            }
        }
        Some(Kind::CommandDef(v2::CommandDef { params, .. }))
        | Some(Kind::QueryDef(v2::QueryDef { params, .. })) => {
            for param in params {
                docs.insert(
                    param.name.as_str(),
                    MemberDocs {
                        doc: &param.doc,
                        labels: &[],
                        deprecated: None,
                        links: &param.links,
                        see: &param.see,
                        since: &param.since,
                    },
                );
            }
        }
        Some(Kind::TypeDef(_))
        | Some(Kind::ConstDef(_))
        | Some(Kind::SignalDef(_))
        | Some(Kind::EventDef(_))
        | Some(Kind::FixedDef(_))
        | Some(Kind::ReservedSlot(_))
        | Some(Kind::NestedMember(_))
        | None => {}
    }
    docs
}

/// Whether a member present on both sides changed a doc field. A member on
/// one side only is an addition or a removal, reported by the body walk.
fn member_docs_differ(old: &Option<v2::decl::Kind>, new: &Option<v2::decl::Kind>) -> bool {
    let new_docs = member_docs(new);
    member_docs(old).iter().any(|(name, old_docs)| {
        new_docs
            .get(name)
            .is_some_and(|new_docs| new_docs != old_docs)
    })
}

/// `dispatch`, `control`, `intent toggle`: the family, then the shape when
/// one is set. A number outside either enum renders as itself, so a change
/// to it is never shown as a change to nothing.
fn class_str(family: i32, shape: i32) -> String {
    let family = v2::Family::try_from(family).map_or_else(
        |_| family.to_string(),
        |family| {
            family
                .as_str_name()
                .trim_start_matches("FAMILY_")
                .to_ascii_lowercase()
        },
    );
    match v2::Shape::try_from(shape) {
        Ok(v2::Shape::None) => family,
        Ok(shape) => format!(
            "{family} {}",
            shape
                .as_str_name()
                .trim_start_matches("SHAPE_")
                .to_ascii_lowercase()
        ),
        Err(_) => format!("{family} {shape}"),
    }
}

/// A declaration body with every member's doc fields cleared, so that the
/// body comparisons see only what carries contract identity.
fn without_member_docs(kind: &Option<v2::decl::Kind>) -> Option<v2::decl::Kind> {
    use v2::decl::Kind;
    let mut kind = kind.clone();
    match &mut kind {
        Some(Kind::StructDef(def)) => {
            for member in &mut def.members {
                if let Some(v2::struct_member::Member::Field(field)) = &mut member.member {
                    field.doc.clear();
                    field.labels.clear();
                    field.deprecated = None;
                    field.links.clear();
                    field.see.clear();
                    field.since.clear();
                }
            }
        }
        Some(Kind::EnumDef(v2::EnumDef { values, .. }))
        | Some(Kind::EnumSetDef(v2::EnumSetDef { bits: values, .. })) => {
            for value in values {
                value.doc.clear();
                value.links.clear();
                value.see.clear();
                value.since.clear();
            }
        }
        Some(Kind::UnionDef(def)) => {
            for arm in &mut def.arms {
                arm.doc.clear();
                arm.links.clear();
                arm.see.clear();
                arm.since.clear();
            }
        }
        Some(Kind::CommandDef(v2::CommandDef { params, .. }))
        | Some(Kind::QueryDef(v2::QueryDef { params, .. })) => {
            for param in params {
                param.doc.clear();
                param.links.clear();
                param.see.clear();
                param.since.clear();
            }
        }
        Some(Kind::TypeDef(_))
        | Some(Kind::ConstDef(_))
        | Some(Kind::SignalDef(_))
        | Some(Kind::EventDef(_))
        | Some(Kind::FixedDef(_))
        | Some(Kind::ReservedSlot(_))
        | Some(Kind::NestedMember(_))
        | None => {}
    }
    kind
}

/// Emits a [`Category::VisibilityChanged`] when the two sides publish a
/// declaration at different visibilities. The classifier reads the direction.
fn emit_visibility(changes: &mut Vec<Change>, path: String, old: i32, new: i32) {
    if old == new {
        return;
    }
    emit(
        changes,
        path,
        Category::VisibilityChanged,
        Some(visibility_name(old).to_string()),
        Some(visibility_name(new).to_string()),
    );
}

fn visibility_name(visibility: i32) -> &'static str {
    match v2::Visibility::try_from(visibility) {
        Ok(v2::Visibility::Public) => "public",
        Ok(v2::Visibility::Internal) => "internal",
        _ => "unspecified",
    }
}

// ==========================================================================
// Renderers — honest, compact before/after strings.
// ==========================================================================

fn decl_kind_name(decl: &v2::Decl) -> &'static str {
    kind_name_opt(&decl.kind)
}

/// The rendered form of a declared payload limit: the number, or `none`.
fn limit_str(limit: Option<u32>) -> String {
    limit.map_or_else(|| "none".to_string(), |bytes| bytes.to_string())
}

/// `app.Widget` or `[app.Widget; 5]`, the source form of the member type.
fn nested_desc(nested: &v2::NestedMember) -> String {
    match nested.count {
        Some(count) => format!("[{}; {count}]", nested.interface_ref),
        None => nested.interface_ref.clone(),
    }
}

pub(crate) fn kind_name_opt(kind: &Option<v2::decl::Kind>) -> &'static str {
    use v2::decl::Kind;
    match kind {
        Some(Kind::TypeDef(_)) => "type",
        Some(Kind::ConstDef(_)) => "const",
        Some(Kind::StructDef(_)) => "struct",
        Some(Kind::EnumDef(_)) => "enum",
        Some(Kind::EnumSetDef(_)) => "enum set",
        Some(Kind::UnionDef(_)) => "union",
        Some(Kind::SignalDef(_)) => "signal",
        Some(Kind::EventDef(_)) => "event",
        Some(Kind::CommandDef(_)) => "command",
        Some(Kind::QueryDef(_)) => "query",
        Some(Kind::FixedDef(_)) => "fixed",
        Some(Kind::ReservedSlot(_)) => "reserved",
        Some(Kind::NestedMember(_)) => "nested",
        None => "declaration",
    }
}

/// A stable discriminant for a decl kind, so a variant switch is a
/// `KindChanged` while a same-variant edit is not.
fn kind_discriminant(kind: &Option<v2::decl::Kind>) -> u8 {
    use v2::decl::Kind;
    match kind {
        None => 0,
        Some(Kind::TypeDef(_)) => 1,
        Some(Kind::ConstDef(_)) => 2,
        Some(Kind::StructDef(_)) => 3,
        Some(Kind::EnumDef(_)) => 4,
        Some(Kind::EnumSetDef(_)) => 5,
        Some(Kind::UnionDef(_)) => 6,
        Some(Kind::SignalDef(_)) => 7,
        Some(Kind::EventDef(_)) => 8,
        Some(Kind::CommandDef(_)) => 9,
        Some(Kind::QueryDef(_)) => 10,
        Some(Kind::FixedDef(_)) => 11,
        Some(Kind::ReservedSlot(_)) => 12,
        Some(Kind::NestedMember(_)) => 13,
    }
}

fn interaction_desc(decl: &v2::Decl) -> String {
    if let Some(v2::decl::Kind::NestedMember(nested)) = &decl.kind {
        return format!("nested {}: {}", decl.name, nested_desc(nested));
    }
    format!("{} {}", kind_name_opt(&decl.kind), decl.name)
}

/// The form a service publishes in, for the `ServiceChanged` report: the
/// inline shape, or the named shape list.
fn form_desc(inline: bool) -> &'static str {
    if inline {
        "inline shape"
    } else {
        "interface list"
    }
}

fn timing_str(timing: Option<&v2::Timing>) -> String {
    let Some(timing) = timing else {
        return "(none)".to_string();
    };
    let mode = match v2::TimingMode::try_from(timing.mode) {
        Ok(v2::TimingMode::StrictPeriodic) => "strict",
        Ok(v2::TimingMode::Range) => "range",
        _ => "unspecified",
    };
    let min = timing.min_us.as_deref().unwrap_or("_");
    let max = timing.max_us.as_deref().unwrap_or("_");
    let default = if timing.default_applied {
        " (default)"
    } else {
        ""
    };
    format!("{mode} [{min}us..{max}us]{default}")
}

fn params_str(params: &[v2::Param]) -> String {
    let rendered: Vec<String> = params
        .iter()
        .map(|param| {
            format!(
                "{}: {}",
                param.name,
                field_type_opt_str(param.r#type.as_ref())
            )
        })
        .collect();
    format!("({})", rendered.join(", "))
}

/// Compares the clauses of one command or query in order.
fn diff_contracts(path: &str, a: &[v2::Contract], b: &[v2::Contract], changes: &mut Vec<Change>) {
    let same = |(a, b)| crate::classify::same_clause(a, b);
    if a.len() == b.len() && a.iter().zip(b).all(same) {
        return;
    }
    let (mut before, mut after) = (contracts_str(a), contracts_str(b));
    if before == after {
        before.push_str(&bindings_str(a));
        after.push_str(&bindings_str(b));
    }
    emit(
        changes,
        path.to_string(),
        Category::ContractChanged,
        Some(before),
        Some(after),
    );
}

/// What the names of the clauses mean, for two clause lists with one text.
fn bindings_str(contracts: &[v2::Contract]) -> String {
    use v2::contract_expr::Kind;
    let mut names = Vec::new();
    for node in contracts
        .iter()
        .filter_map(|clause| clause.tree.as_ref())
        .flat_map(v2::ContractExpr::nodes)
    {
        let meaning = match node.kind() {
            Kind::Constant | Kind::EnumType => node.canonical.as_str(),
            Kind::Signal => "a signal",
            Kind::Parameter => "a parameter",
            _ => continue,
        };
        let name = format!("{} is {meaning}", node.token);
        if !names.contains(&name) {
            names.push(name);
        }
    }
    if names.is_empty() {
        return String::new();
    }
    format!(" where {}", names.join(", "))
}

fn contracts_str(contracts: &[v2::Contract]) -> String {
    let rendered: Vec<String> = contracts
        .iter()
        .map(|contract| {
            let kind = match v2::ContractKind::try_from(contract.kind) {
                Ok(v2::ContractKind::Require) => "require",
                Ok(v2::ContractKind::Ensure) => "ensure",
                _ => "clause",
            };
            format!("{kind} {}", contract.source)
        })
        .collect();
    format!("[{}]", rendered.join("; "))
}

/// Renders a query return shape.
///
/// An inline `T | E` renders with its synthesized transport identity alongside
/// the arms (ADR-0008 decision 4: interface + interaction ordinal + ordered arm
/// types). The identity is what a backend keys on, so a report that only showed
/// the arm spelling would hide which of the two changed things actually moved —
/// the same arms at a different ordinal are a different identity.
fn return_str(iface: &str, ordinal: u32, return_type: Option<&v2::ReturnType>) -> String {
    let Some(return_type) = return_type else {
        return "()".to_string();
    };
    match &return_type.kind {
        Some(v2::return_type::Kind::Value(value)) => field_type_str(value),
        Some(v2::return_type::Kind::Fallible(fallible)) => format!(
            "{} | {} (transport identity {})",
            fallible.ok,
            fallible.err,
            v2::fallible_transport_identity(iface, ordinal, fallible)
        ),
        None => "()".to_string(),
    }
}

fn field_type_opt_str(field_type: Option<&v2::FieldType>) -> String {
    field_type
        .map(field_type_str)
        .unwrap_or_else(|| "()".to_string())
}

fn field_type_str(field_type: &v2::FieldType) -> String {
    use v2::field_type::Kind;
    let mut rendered = match &field_type.kind {
        Some(Kind::Named(name)) => name.clone(),
        Some(Kind::Primitive(primitive)) => primitive_name(*primitive).to_string(),
        Some(Kind::InlineScalar(_)) => "<inline scalar>".to_string(),
        Some(Kind::Tuple(tuple)) => {
            let fields: Vec<String> = tuple
                .fields
                .iter()
                .map(|field| {
                    format!(
                        "{}: {}",
                        field.name,
                        field_type_opt_str(field.r#type.as_ref())
                    )
                })
                .collect();
            format!("({})", fields.join(", "))
        }
        Some(Kind::Array(array)) => format!(
            "[{}; {}..{}]",
            field_type_opt_str(array.element.as_deref()),
            array.min,
            array.max
        ),
        Some(Kind::Map(map)) => format!(
            "{{{}: {}}}",
            field_type_opt_str(map.key.as_deref()),
            field_type_opt_str(map.value.as_deref())
        ),
        Some(Kind::Stream(stream)) => match &stream.element {
            Some(v2::stream_type::Element::Named(name)) => format!("<{name}>"),
            Some(v2::stream_type::Element::Primitive(primitive)) => {
                format!("<{}>", primitive_name(*primitive))
            }
            None => "<>".to_string(),
        },
        None => "?".to_string(),
    };
    if field_type.optional {
        rendered.push('?');
    }
    rendered
}

fn primitive_name(primitive: i32) -> &'static str {
    match v2::PrimitiveType::try_from(primitive) {
        Ok(v2::PrimitiveType::Boolean) => "boolean",
        Ok(v2::PrimitiveType::Integer) => "integer",
        Ok(v2::PrimitiveType::Float) => "float",
        Ok(v2::PrimitiveType::String) => "string",
        Ok(v2::PrimitiveType::Bytes) => "bytes",
        _ => "unspecified",
    }
}

fn const_str(def: &v2::ConstDef) -> String {
    if let Some(regex) = &def.regex {
        return format!("regex {regex}");
    }
    match &def.type_ref {
        Some(type_ref) => format!("{}: {}", type_ref, def.value),
        None => def.value.clone(),
    }
}

pub(crate) fn type_repr_str(def: &v2::TypeDef) -> String {
    let backing = match def
        .backing
        .as_ref()
        .and_then(|backing| backing.kind.as_ref())
    {
        Some(v2::backing::Kind::Primitive(primitive)) => primitive_name(*primitive).to_string(),
        Some(v2::backing::Kind::Unit(unit)) => unit.clone(),
        None => "?".to_string(),
    };
    match &def.width {
        Some(v2::type_def::Width::IntWidth(width)) => {
            format!("{backing} {}", int_width_name(*width))
        }
        Some(v2::type_def::Width::FloatWidth(width)) => {
            format!("{backing} {}", float_width_name(*width))
        }
        None => backing,
    }
}

pub(crate) fn int_width_name(width: i32) -> &'static str {
    match v2::IntWidth::try_from(width) {
        Ok(v2::IntWidth::U8) => "u8",
        Ok(v2::IntWidth::I8) => "i8",
        Ok(v2::IntWidth::U16) => "u16",
        Ok(v2::IntWidth::I16) => "i16",
        Ok(v2::IntWidth::U32) => "u32",
        Ok(v2::IntWidth::I32) => "i32",
        Ok(v2::IntWidth::U64) => "u64",
        Ok(v2::IntWidth::I64) => "i64",
        _ => "unspecified",
    }
}

fn float_width_name(width: i32) -> &'static str {
    match v2::FloatWidth::try_from(width) {
        Ok(v2::FloatWidth::F32) => "f32",
        Ok(v2::FloatWidth::F64) => "f64",
        _ => "unspecified",
    }
}

pub(crate) fn constraint_str(constraint: Option<&v2::Constraint>) -> String {
    let Some(constraint) = constraint else {
        return "(none)".to_string();
    };
    let mut parts = Vec::new();
    if let Some(min) = &constraint.min {
        parts.push(format!("min={min}"));
    }
    if let Some(max) = &constraint.max {
        parts.push(format!("max={max}"));
    }
    if let Some(step) = &constraint.step {
        parts.push(format!("step={step}"));
    }
    if let Some(len_min) = constraint.len_min {
        parts.push(format!("len_min={len_min}"));
    }
    if let Some(len_max) = constraint.len_max {
        parts.push(format!("len_max={len_max}"));
    }
    for clause in ridl_ir::pattern::ir_match_clauses(constraint).clauses {
        if let Some(pattern) = clause.pattern {
            parts.push(format!("pattern={pattern}"));
        }
    }
    format!("[{}]", parts.join(" "))
}

fn type_init_str(def: &v2::TypeDef) -> String {
    if let Some(declared) = &def.declared_init {
        return declared.clone();
    }
    match def.init.as_ref().and_then(|init| init.value.as_ref()) {
        Some(value) => value.clone(),
        None => "(none)".to_string(),
    }
}

fn signal_init_str(def: &v2::SignalDef) -> String {
    if let Some(declared) = &def.declared_init {
        return declared.clone();
    }
    match def.init.as_ref().and_then(|init| init.value.as_ref()) {
        Some(value) => value.clone(),
        None => "(none)".to_string(),
    }
}

// ==========================================================================
// The podbuf break rule: an append that grows a struct nested inline in a
// head of the old side.
// ==========================================================================

/// The [`Category::PodbufInlineAppend`] changes of one walked and classified
/// package pair: one per struct field appended compatibly, in `pair`, to a
/// struct that a head of `holders` — the compared packages of the old side,
/// resolved against `old`, the whole old side with the context packages —
/// holds inline, when the field does not fit inside the old head: the layout
/// law places any of its bytes past the old head's size. The verdict is the
/// placeholder [`emit`] stamps; the classifier settles it from the encodings.
///
/// Only an append the generic rule accepts is read: a [`Category::DeclAdded`]
/// at `<package>/<struct>/<field>` whose verdict is compatible. An append the
/// generic rule refuses is breaking already, and a second line for the same
/// field would say nothing new.
///
/// The rule is ADR-0031 decision 10, as amended: the holders are read on the
/// old side, because a head that holds the struct inline there is a published
/// copy and a holder new on the new side has none; and a field first-fit
/// places entirely inside the old head, in its pad bytes, changes no byte an
/// older reader checks, because `verify` does not check pads (decision 8),
/// so it draws no line. A field that starts in the pads and ends past the old
/// size does not fit, and draws the line. The old head and the new head are
/// both computed by the layout law ([`projection::podbuf::struct_head`]) over
/// their own side; every head has the alignment
/// [`projection::podbuf::HEAD_ALIGN`], so a field past the old size is what
/// grows the head. A head the law refuses on either side is read as grown,
/// with a line per appended field, which keeps the earlier, conservative
/// verdict: with no old size to measure against, a pad-fit append draws the
/// line too. The old head is refused when the struct reaches a type no
/// package of `old` holds — a remote package the caller did not pass as
/// context, or one no side resolves, as when both sides are snapshots.
///
/// The struct's inline uses are found with the podbuf layout law
/// ([`projection::podbuf::field_form`]), so what the rule calls inline is
/// what the encoder lays out inline. A holder whose form the law refuses
/// because the held struct cannot be laid out is still found, by the shape
/// of its type ([`projection::podbuf::shape_holds_inline`]), which reads the
/// same cases as the form. The holders are the compared packages of the old
/// side, `holders`, read over the whole old side `old` — the compared
/// packages and the context, which a holder's type may name and which hold
/// no consumer struct themselves. The uses are computed once per struct, as
/// are the two heads.
pub(crate) fn podbuf_inline_appends(
    pair: &[Change],
    holders: &[&v2::Package],
    old: &[&v2::Package],
    new: &[&v2::Package],
) -> Vec<Change> {
    /// What the rule reads once per struct: the old side's inline uses, the
    /// old head size and the new head, each `None` when the law refuses it.
    struct Held {
        uses: String,
        old_size: Option<u32>,
        new_head: Option<projection::podbuf::Head>,
    }
    // `None` for a struct no old head holds inline, or that is not a struct
    // on both sides.
    let mut held: BTreeMap<(&str, &str), Option<Held>> = BTreeMap::new();
    let mut changes = Vec::new();
    for change in pair {
        if change.category != Category::DeclAdded || change.verdict != Verdict::Compatible {
            continue;
        }
        let mut segments = change.path.split('/');
        let (Some(package), Some(name), Some(field), None) = (
            segments.next(),
            segments.next(),
            segments.next(),
            segments.next(),
        ) else {
            continue;
        };
        let Some(new_def) = struct_def(new, package, name) else {
            continue;
        };
        let entry = held.entry((package, name)).or_insert_with(|| {
            let uses = inline_uses(old, holders, package, name);
            if uses.is_empty() {
                return None;
            }
            // The old head is refused when the struct reaches a type `old`
            // does not hold; `inline_uses` then found the holder by the shape
            // of its type, and the head is read as grown below.
            let old_def = struct_def(old, package, name)?;
            Some(Held {
                uses: uses.join(", "),
                old_size: head(old, package, name, old_def).map(|head| head.size),
                new_head: head(new, package, name, new_def),
            })
        });
        let Some(Held {
            uses,
            old_size,
            new_head,
        }) = entry
        else {
            continue;
        };
        let past_old_head = match (old_size, new_head) {
            (Some(old_size), Some(head)) => head.fields.iter().any(|placement| {
                matches!(&placement.source, projection::podbuf::Source::Field { name, .. } if name == field)
                    && placement.offset + placement.size > *old_size
            }),
            _ => true,
        };
        if !past_old_head {
            continue;
        }
        emit(
            &mut changes,
            change.path.clone(),
            Category::PodbufInlineAppend,
            None,
            Some(format!("nested inline in {uses}")),
        );
    }
    changes
}

/// The struct `name` of the package `package` in `scope`, when it is one.
fn struct_def<'p>(
    scope: &[&'p v2::Package],
    package: &str,
    name: &str,
) -> Option<&'p v2::StructDef> {
    let home = scope.iter().copied().find(|pkg| pkg.name == package)?;
    match &crate::classify::find_decl(home, name)?.kind {
        Some(v2::decl::Kind::StructDef(def)) => Some(def),
        _ => None,
    }
}

/// The packages of `scope` other than the one at `index`: the `others` of a
/// [`Packages`](ridl_ir::projection::flatbuffers::Packages) rooted there.
fn others_of<'p>(scope: &[&'p v2::Package], index: usize) -> Vec<&'p v2::Package> {
    scope
        .iter()
        .enumerate()
        .filter(|(other, _)| *other != index)
        .map(|(_, pkg)| *pkg)
        .collect()
}

/// The podbuf head of the struct `name` of `package`, laid out by the law
/// over `scope`; `None` when the law refuses the struct.
fn head(
    scope: &[&v2::Package],
    package: &str,
    name: &str,
    def: &v2::StructDef,
) -> Option<projection::podbuf::Head> {
    let index = scope.iter().position(|pkg| pkg.name == package)?;
    let others = others_of(scope, index);
    let packages = ridl_ir::projection::flatbuffers::Packages {
        package: scope[index],
        others: &others,
    };
    projection::podbuf::struct_head(packages, name, def).ok()
}

/// The `(declaration, member)` names of every compatible member append in
/// `pair` to a declaration of `new`: a [`Category::DeclAdded`] change at
/// `<package>/<decl>/<member>` whose settled verdict is compatible, in the
/// order of `pair`.
fn compatible_member_appends<'c>(
    pair: &'c [Change],
    new: &v2::Package,
) -> impl Iterator<Item = (&'c str, &'c str)> {
    let package_name = new.name.clone();
    pair.iter().filter_map(move |change| {
        if change.category != Category::DeclAdded || change.verdict != Verdict::Compatible {
            return None;
        }
        let mut segments = change.path.split('/');
        let (Some(package), Some(name), Some(member), None) = (
            segments.next(),
            segments.next(),
            segments.next(),
            segments.next(),
        ) else {
            return None;
        };
        (package == package_name).then_some((name, member))
    })
}

/// The [`Category::PodbufWidthChange`] changes of one walked and classified
/// package pair: one per enum, enum set or union of `new` to which `pair`
/// appends a value, a flag or an arm compatibly, when the podbuf width of the
/// enum's integer, of the enum set's integer or of the union's tag differs
/// between `old` and `new`. The width is read from the layout law
/// ([`projection::podbuf::enum_width`], the enum set's declared width and
/// [`projection::podbuf::union_tag_width`]), so what the rule calls a width
/// is what the encoder lays out. The verdict is the placeholder [`emit`]
/// stamps; the classifier settles it from the encodings.
pub(crate) fn podbuf_width_changes(
    pair: &[Change],
    old: &v2::Package,
    new: &v2::Package,
) -> Vec<Change> {
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    let mut changes = Vec::new();
    for (name, _) in compatible_member_appends(pair, new) {
        if !seen.insert(name) {
            continue;
        }
        fn find<'p>(pkg: &'p v2::Package, name: &str) -> Option<&'p v2::Decl> {
            pkg.decls.iter().find(|decl| decl.name == name)
        }
        let (Some(old_decl), Some(new_decl)) = (find(old, name), find(new, name)) else {
            continue;
        };
        let Some((before, after)) = podbuf_integers(old_decl, new_decl) else {
            continue;
        };
        emit(
            &mut changes,
            format!("{}/{name}", new.name),
            Category::PodbufWidthChange,
            Some(before.to_string()),
            Some(after.to_string()),
        );
    }
    changes
}

/// The names of the podbuf integers of two enums, two enum sets or two unions
/// (the tag) when the integers differ.
pub(crate) fn podbuf_integers(
    old: &v2::Decl,
    new: &v2::Decl,
) -> Option<(&'static str, &'static str)> {
    use ridl_ir::projection::podbuf::{enum_width, union_tag_width};
    use v2::decl::Kind;

    let (before, after) = match (&old.kind, &new.kind) {
        (Some(Kind::EnumDef(old)), Some(Kind::EnumDef(new))) => (enum_width(old), enum_width(new)),
        // An enum set's integer is its declared width, unsigned, as the layout
        // law reads it.
        (Some(Kind::EnumSetDef(old)), Some(Kind::EnumSetDef(new))) => {
            ((old.width(), false), (new.width(), false))
        }
        (Some(Kind::UnionDef(old)), Some(Kind::UnionDef(new))) => {
            ((union_tag_width(old), false), (union_tag_width(new), false))
        }
        _ => return None,
    };
    (before != after).then(|| {
        (
            int_width_name(before.0 as i32),
            int_width_name(after.0 as i32),
        )
    })
}

/// The [`Category::FlatbuffersWidthChange`] changes of one walked and
/// classified package pair: one per enum set with a compatible member
/// append whose FlatBuffers integer differs. Enums use fixed int32 and unions
/// use a fixed `ubyte` type field, so neither can change width on append.
/// The classifier settles the verdict from the encodings.
pub(crate) fn flatbuffers_width_changes(
    pair: &[Change],
    old: &v2::Package,
    new: &v2::Package,
) -> Vec<Change> {
    use ridl_ir::projection::flatbuffers::enum_set_integer;

    let mut seen: BTreeSet<&str> = BTreeSet::new();
    let mut changes = Vec::new();
    for (name, _) in compatible_member_appends(pair, new) {
        if !seen.insert(name) {
            continue;
        }
        fn find<'p>(pkg: &'p v2::Package, name: &str) -> Option<&'p v2::Decl> {
            pkg.decls.iter().find(|decl| decl.name == name)
        }
        let (Some(old_decl), Some(new_decl)) = (find(old, name), find(new, name)) else {
            continue;
        };
        let widths = match (&old_decl.kind, &new_decl.kind) {
            // An enum set's integer is its declared width, unsigned, as the
            // layout law reads it.
            (
                Some(v2::decl::Kind::EnumSetDef(old_def)),
                Some(v2::decl::Kind::EnumSetDef(new_def)),
            ) => (enum_set_integer(old_def), enum_set_integer(new_def)),
            _ => continue,
        };
        if widths.0 == widths.1 {
            continue;
        }
        emit(
            &mut changes,
            format!("{}/{name}", new.name),
            Category::FlatbuffersWidthChange,
            Some(int_width_name(widths.0 as i32).to_string()),
            Some(int_width_name(widths.1 as i32).to_string()),
        );
    }
    changes
}

/// The [`Category::Proto3WidthChange`] changes of one walked and classified
/// package pair: one per enum set with a compatible flag append whose proto3
/// scalar differs. The scalar is read from the projection fact the emitter
/// uses. Enums are skipped: a proto3 enum is `int32`, and the backend refuses
/// a value outside it. Unions are skipped: a union is a `oneof` message. The
/// classifier settles the verdict from the encodings.
pub(crate) fn proto3_width_changes(
    pair: &[Change],
    old: &v2::Package,
    new: &v2::Package,
) -> Vec<Change> {
    use ridl_ir::projection::proto3::enum_set_scalar;

    let mut seen: BTreeSet<&str> = BTreeSet::new();
    let mut changes = Vec::new();
    for (name, _) in compatible_member_appends(pair, new) {
        if !seen.insert(name) {
            continue;
        }
        fn find<'p>(pkg: &'p v2::Package, name: &str) -> Option<&'p v2::Decl> {
            pkg.decls.iter().find(|decl| decl.name == name)
        }
        let (Some(old_decl), Some(new_decl)) = (find(old, name), find(new, name)) else {
            continue;
        };
        let widths = match (&old_decl.kind, &new_decl.kind) {
            (
                Some(v2::decl::Kind::EnumSetDef(old_def)),
                Some(v2::decl::Kind::EnumSetDef(new_def)),
            ) => (
                enum_set_scalar(old_def.width),
                enum_set_scalar(new_def.width),
            ),
            _ => continue,
        };
        if widths.0 == widths.1 {
            continue;
        }
        emit(
            &mut changes,
            format!("{}/{name}", new.name),
            Category::Proto3WidthChange,
            Some(widths.0.as_str().to_string()),
            Some(widths.1.as_str().to_string()),
        );
    }
    changes
}

/// Replaces the [`Category::DeclAdded`] lines of the values or flags appended
/// that are a strict append ([`crate::classify::is_strict_enum_append`]) with one
/// [`Category::StrictEnumAppend`] line per declaration, at the position of the
/// first replaced line, with the appended names in the detail. The verdict is
/// the placeholder [`emit`] stamps; the classifier settles it. A value or flag
/// that is not an append stays a `DeclAdded` line.
pub(crate) fn fold_strict_enum_appends(
    pair: Vec<Change>,
    old: &v2::Package,
    new: &v2::Package,
) -> Vec<Change> {
    let strict_member = |change: &Change| -> Option<(String, String)> {
        if change.category != Category::DeclAdded {
            return None;
        }
        let mut segments = change.path.split('/');
        let (Some(package), Some(name), Some(member), None) = (
            segments.next(),
            segments.next(),
            segments.next(),
            segments.next(),
        ) else {
            return None;
        };
        if package != new.name {
            return None;
        }
        fn find<'p>(pkg: &'p v2::Package, name: &str) -> Option<&'p v2::Decl> {
            pkg.decls.iter().find(|decl| decl.name == name)
        }
        crate::classify::is_strict_enum_append(find(old, name)?, find(new, name)?)
            .then(|| (name.to_string(), member.to_string()))
    };

    let mut appended: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for change in &pair {
        if let Some((name, member)) = strict_member(change) {
            appended.entry(name).or_default().push(member);
        }
    }
    let mut folded = Vec::with_capacity(pair.len());
    for change in pair {
        match strict_member(&change) {
            None => folded.push(change),
            Some((name, _)) => {
                if let Some(members) = appended.remove(&name) {
                    emit(
                        &mut folded,
                        format!("{}/{name}", new.name),
                        Category::StrictEnumAppend,
                        None,
                        Some(members.join(", ")),
                    );
                }
            }
        }
    }
    folded
}

/// Every head of `holders` whose podbuf form holds the struct `package.name`
/// inline, sorted: a struct field, as `<package>/<struct>/<field>`, and an
/// interaction's request, reply or fixed payload, as
/// `<package>/<interface>/<interaction>` (the path the walk gives the
/// interaction; a service's inline shape is named by the service). The forms
/// are laid out over `scope`, which holds every package of `holders`. A form
/// the layout law refuses is read by the shape of its type instead
/// ([`projection::podbuf::shape_holds_inline`]), so a holder is found when
/// the struct itself cannot be laid out — its head reaches a type `scope`
/// does not hold. A form refused for another reason — a stream, a type that
/// does not resolve where the shape holds no struct — is skipped: the podbuf
/// checks of `ridl check` report it.
fn inline_uses(
    scope: &[&v2::Package],
    holders: &[&v2::Package],
    package: &str,
    name: &str,
) -> Vec<String> {
    use ridl_ir::projection::flatbuffers::Packages;
    use ridl_ir::projection::podbuf::{field_form, root_shape_holds_inline, shape_holds_inline};

    let target = projection::podbuf::Inlined::Declaration {
        package: package.to_string(),
        name: name.to_string(),
    };
    let mut uses = Vec::new();
    for home in holders {
        let index = scope
            .iter()
            .position(|pkg| pkg.name == home.name)
            .expect("every holder is in the scope");
        let others = others_of(scope, index);
        let packages = Packages {
            package: home,
            others: &others,
        };
        let holds = |ty: &v2::FieldType, fixed: bool| match field_form(packages, ty) {
            Ok(form) => holds_inline(&form, &target, fixed),
            Err(_) => shape_holds_inline(packages, ty, package, name),
        };
        let root_holds = |ty: &v2::FieldType| match field_form(packages, ty) {
            Ok(form) => root_holds_inline(&form, &target),
            Err(_) => root_shape_holds_inline(packages, ty, package, name),
        };
        for decl in &home.decls {
            let Some(v2::decl::Kind::StructDef(def)) = &decl.kind else {
                continue;
            };
            for slot in &def.members {
                let Some(v2::struct_member::Member::Field(field)) = &slot.member else {
                    continue;
                };
                if field.r#type.as_ref().is_some_and(|ty| holds(ty, true)) {
                    uses.push(format!("{}/{}/{}", home.name, decl.name, field.name));
                }
            }
        }
        for shape in home.shapes() {
            for decl in &shape.interface.interactions {
                if interaction_payloads(decl).iter().any(root_holds) {
                    uses.push(format!("{}/{}/{}", home.name, shape.name, decl.name));
                }
            }
        }
    }
    uses.sort();
    uses
}

/// The types an interaction puts on the wire as roots: a call's request — the
/// argument struct the lowering induces from several parameters, written here
/// as the tuple `params_as_tuple` gives, or the single named parameter sent
/// as it is — a query's reply (a value as declared; the two arms of a fallible
/// reply), and a fixed payload. A signal or event payload is a named type, a
/// root on its own, and holds nothing at a fixed offset of another head, so it
/// is not listed. A stream parameter is not part of the request.
/// [`root_holds_inline`] reads each one.
pub(crate) fn interaction_payloads(decl: &v2::Decl) -> Vec<v2::FieldType> {
    use v2::decl::Kind;

    fn named(reference: &str) -> v2::FieldType {
        v2::FieldType {
            optional: false,
            kind: Some(v2::field_type::Kind::Named(reference.to_string())),
        }
    }
    fn request(params: &[v2::Param]) -> Option<v2::FieldType> {
        use projection::size::PayloadShape;

        // The lowering's own rule: a stream parameter is not part of the
        // request.
        let induced = ridl_ir::codegen::params_as_tuple(params);
        match ridl_ir::codegen::request_shape(params, induced.as_ref()) {
            PayloadShape::Named(reference) => Some(named(reference)),
            PayloadShape::Tuple(tuple) => Some(v2::FieldType {
                optional: false,
                kind: Some(v2::field_type::Kind::Tuple(tuple.clone())),
            }),
            PayloadShape::Params([param]) => param
                .r#type
                .as_ref()
                .filter(|ty| matches!(ty.kind, Some(v2::field_type::Kind::Named(_))))
                .cloned(),
            _ => None,
        }
    }

    let mut payloads = Vec::new();
    match &decl.kind {
        Some(Kind::CommandDef(def)) => payloads.extend(request(&def.params)),
        Some(Kind::QueryDef(def)) => {
            payloads.extend(request(&def.params));
            match def.return_type.as_ref().and_then(|ret| ret.kind.as_ref()) {
                Some(v2::return_type::Kind::Value(ty)) => payloads.push(ty.clone()),
                Some(v2::return_type::Kind::Fallible(fallible)) => {
                    payloads.push(named(&fallible.ok));
                    payloads.push(named(&fallible.err));
                }
                None => {}
            }
        }
        Some(Kind::FixedDef(def)) => payloads.extend(def.payload.clone()),
        _ => {}
    }
    payloads
}

/// Whether a root — an interaction's request, reply or fixed payload — holds
/// the struct `target` at a fixed offset of a head. The encoder lays out a
/// head for a declaration and for a named induced tuple only
/// (`ridl_ir::codegen` feeds `podbuf::tuple_head` from the tuples the lowering
/// names), so a root contributes a use only through such a head: the induced
/// argument tuple, a tuple reply, a tuple written anywhere inside the root.
/// A root that is itself an exact-length array, such as a fixed payload
/// `[S; 2..2]`, has no head — its podbuf encoding is undefined — and the
/// struct directly inside it is not a use; a tuple inside it still is.
pub(crate) fn root_holds_inline(
    form: &projection::podbuf::Form,
    target: &projection::podbuf::Inlined,
) -> bool {
    match form {
        projection::podbuf::Form::InlineArray { element, .. } => root_holds_inline(element, target),
        _ => holds_inline(form, target, false),
    }
}

/// Whether `form` holds the struct `target` at a fixed offset of a head that
/// cannot grow. `fixed` is whether `form` itself sits at such an offset: true
/// for a head field, a tuple member and an inline array element; false for
/// the element of a bounded array, the key or value of a map entry, whose
/// stride is the producer's and may grow (design: appending to the element
/// type of an array or to a map entry's types is compatible). Another
/// declaration held inline is not entered: its own fields are read when the
/// walk reaches that declaration's struct, and a use is reported once, at the
/// field that names the struct. A union arm's head is the arm type's own
/// head, so it is not entered either.
pub(crate) fn holds_inline(
    form: &projection::podbuf::Form,
    target: &projection::podbuf::Inlined,
    fixed: bool,
) -> bool {
    use projection::podbuf::{DescriptorKind, Form, Head, Inlined};

    let any_field = |head: &Head, fixed: bool| {
        head.fields
            .iter()
            .any(|placement| holds_inline(&placement.form, target, fixed))
    };
    match form {
        Form::Inline { of, .. } if of == target => fixed,
        Form::Inline {
            of: Inlined::Declaration { .. },
            ..
        } => false,
        Form::Inline {
            of: Inlined::Tuple,
            head,
        } => any_field(head, true),
        Form::InlineArray { element, .. } => holds_inline(element, target, true),
        Form::Descriptor(DescriptorKind::Array { element, .. }) => {
            holds_inline(element, target, false)
        }
        Form::Descriptor(DescriptorKind::Map { entry, .. }) => any_field(entry, false),
        Form::Descriptor(
            DescriptorKind::Arm { .. } | DescriptorKind::Text { .. } | DescriptorKind::Bytes { .. },
        )
        | Form::Bool
        | Form::Int { .. }
        | Form::Float(_)
        | Form::Enum { .. }
        | Form::EnumSet { .. } => false,
    }
}

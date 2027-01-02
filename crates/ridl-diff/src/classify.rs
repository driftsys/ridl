//! The breaking/compatible classifier.
//!
//! [`classify`] turns one structural [`Change`] from the walk into a directional
//! [`Verdict`]. Direction is judged from the consumer's side (ADR-0008 decision
//! 14): a change is breaking when it shifts or reuses a wire identity or narrows
//! a consumer-visible guarantee. Scalar widening is compatible only for a type
//! reached exclusively through sent values; received and unreached types break.
//!
//! The classifier reads the resolved IR of both sides, never source, so every
//! bound it compares is the bound a backend sees. That is what makes the
//! `[defaults].timing` rule need no special case: the manifest default is
//! already resolved into every untimed interaction (ADR-0008 decision 12), so
//! editing it arrives here as an ordinary [`Category::TimingChanged`] on each
//! defaulted interaction and classifies by the bound rules below (ridl §9.1).
//!
//! Two properties are deliberate:
//!
//! - **No implication proving.** Contract clauses are carried as canonical
//!   source text (ADR-0008 decision 14), so the classifier compares text. Any
//!   `require` text change is breaking, and any `ensure` text change is
//!   breaking; it never tries to show that one clause implies another.
//! - **Unlisted is breaking.** A shape the table does not name is classified
//!   breaking. A false "breaking" costs a maintainer one review; a false
//!   "compatible" ships a wire break.

use std::collections::{BTreeMap, BTreeSet};

use ridl_ir::v2;

use crate::{Category, Change, Verdict, frozen};

#[cfg(test)]
mod classify_tests;

/// Classifies one change against the two snapshots it was drawn from.
///
/// `old` and `new` are the matched packages the change belongs to; the change's
/// path is resolved against them to recover the typed IR the direction is read
/// from. For a package present on only one side the caller passes that package
/// as both arguments — those changes classify on their category alone.
///
/// A reference to a declaration of another package is not resolved here, and a
/// type the diff cannot resolve is reported as breaking: an appended struct
/// field typed from another package classifies breaking.
/// [`diff_sets_in`](crate::diff_sets_in) resolves such a reference against every
/// package of the new snapshot and the context packages, such as `ridl.std`.
///
/// Scalar reachability reads interactions in `new` and the supplied `scope`
/// only; `classify` supplies an empty scope. If `new` only sends a widened type
/// and another, unlisted package receives it, `classify` alone returns
/// [`Verdict::Compatible`]. Callers that need the fail-closed result pass the
/// full scope through [`diff_sets_in`](crate::diff_sets_in).
pub fn classify(change: &Change, old: &v2::Package, new: &v2::Package) -> Verdict {
    classify_in(change, old, new, &[], &[], &mut Default::default())
}

/// [`classify`], with `scope` — every package of the new snapshot, and the
/// context packages such as `ridl.std` — to resolve a reference to another
/// package's declaration, and `encodings`, the list the comparison is judged
/// for ([`diff_refs_with`](crate::diff_refs_with)). Appended fields read `scope`
/// to decide whether their types allow 0; scalar constraints read it to find
/// every new-side interaction that reaches the type. Encoding-specific
/// categories read `encodings`. `directions` caches the sent and received uses
/// of reached declarations for the length of one comparison.
// A new variant must be given a real arm here, not swept into a
// catch-all: rustc forces *an* arm, and the arm its `help:` text
// proposes is `_ =>`, which classifies the new variant silently. The
// two lints below reject a wildcard over `Category` — the first when
// it covers several variants, the second when it covers exactly one,
// which is the case one added variant creates.
#[deny(
    clippy::wildcard_enum_match_arm,
    clippy::match_wildcard_for_single_variants
)]
pub(crate) fn classify_in(
    change: &Change,
    old: &v2::Package,
    new: &v2::Package,
    scope: &[&v2::Package],
    encodings: &[&str],
    directions: &mut crate::direction::DirectionCache,
) -> Verdict {
    match change.category {
        // Shifts or reuses a wire identity, or replaces a wire-carrying type.
        // Every one of these is breaking in either direction.
        Category::InteractionInserted
        | Category::InteractionReordered
        | Category::MemberReordered
        | Category::InteractionRemoved
        | Category::ReservedNameRedeclared
        | Category::KindChanged
        | Category::NestedTargetChanged
        | Category::PayloadChanged
        | Category::ReturnChanged
        | Category::ParamsChanged
        | Category::WidthChanged
        | Category::ServiceChanged
        | Category::DeclRemoved => Verdict::Breaking,

        // A nested member (ADR-0037) adds instances, each an interface of the
        // unit. Raising a count allocates new numbers and moves nothing. The
        // walk emits the lowered count only when the new lock retires every
        // removed index, and the renamed member only when every instance kept
        // its number and the member kept its ordinal, so both are compatible
        // here. The first nested member of an interface that another one
        // nests moves nothing on the wire; the nesting interface fails
        // RIDL-159 in source, which the text report's heading says of it.
        Category::NestedCountRaised
        | Category::NestedCountLowered
        | Category::NestedMemberRenamed
        | Category::NestedDepthIntroduced => Verdict::Compatible,

        // An init is part of the published contract (ridl §9.1): consumers read
        // the pre-publish value. Neither reference states a compatible
        // direction, so the change is breaking.
        Category::InitChanged => Verdict::Breaking,

        // Doc comments, labels, and deprecation notes reach no consumer's build.
        // Visibility is not among them — it has its own category below.
        //
        // A tombstone in the retired interaction's own slot is the sanctioned
        // retirement (ridl §11); the walk only emits `InteractionRetired` when
        // the slot is preserved.
        Category::DocOnly | Category::InteractionRetired => Verdict::Compatible,

        // An interface's identity is its `interfaces.lock` number (lock
        // design §7). A rename that keeps the number moves nothing on the
        // wire — the routing key is the number — and is visible in source,
        // which the text report's heading says of it. A number the new side's
        // lock retires is the sanctioned removal: the entry keeps the number
        // forever, so it is never allocated again.
        Category::InterfaceRenamed | Category::InterfaceRetired => Verdict::Compatible,

        // `ridl lock` freezing a provisional number in place keeps the
        // routing key, so nothing moves on the wire; the catalog hash, which
        // covers the flag, changes, which the text report's heading says of
        // it. A number that differs between the two sides is a new routing
        // key for the same interface.
        Category::InterfaceFrozen => Verdict::Compatible,
        Category::InterfaceNumberChanged => Verdict::Breaking,

        // A payload limit is part of the catalog hash, so peers with different
        // limits do not attach. Raising, lowering, adding and removing one are
        // all breaking (ADR-0030 decision 13).
        Category::LimitChanged => Verdict::Breaking,

        // An enum value or enum-set bit takes its identity from its explicit
        // number (typl §8, §9), so a body that differs only in order moves
        // nothing on the wire. The catalog hash covers that order when an
        // interface reaches the enum, which the text report's heading says of
        // it.
        Category::EnumReordered => Verdict::Compatible,

        // A reader built from a strict enum or enum set refuses a value it
        // does not name, under every encoding (ADR-0031 decision 12), so an
        // append to one is breaking, and so is closing an open declaration.
        // The `open` keyword gained only makes new readers accept more; an
        // append beside it has its own `StrictEnumAppend` line.
        Category::StrictEnumAppend | Category::EnumClosed => Verdict::Breaking,
        Category::EnumOpened => Verdict::Compatible,

        // A service's list is a set of interface references (ADR-0015
        // decision 19 as amended on 2026-09-15). The routing key does not
        // contain the service, so an interface joining or leaving the set
        // moves no wire identity: both directions are compatible. A removal
        // is still visible in source — the `Service.member` addresses of that
        // interface stop resolving under the service — which is what the text
        // report's heading says of it.
        Category::ServiceInterfaceAdded | Category::ServiceInterfaceRemoved => Verdict::Compatible,

        Category::VisibilityChanged => visibility(change, old, new),
        Category::InteractionAppended => appended(change, old, new),
        Category::DeclAdded => added(change, old, new, scope),
        Category::ConstraintChanged => constraint(change, old, new, scope, directions),
        Category::TimingChanged => timing(change, old, new),
        Category::RpcBoundChanged => rpc_bound(change, old, new),
        Category::ContractChanged => contract(change, old, new),
        // A family or shape is part of the contract a consumer compiled
        // against; a change moves it in both directions (ADR-0012 decision
        // 12).
        Category::InteractionClassChanged => Verdict::Breaking,

        // The encoding rules read compatible appends and inline growth, so
        // the verdict is the encoding's alone: an inline copy cannot grow
        // under podbuf, and a wider integer moves every head that holds it.
        // FlatBuffers and proto3 each have their own scalar-width rule below.
        // `PodbufStrictEnumAppend` is superseded by `StrictEnumAppend` and is no
        // longer emitted; it keeps its old verdict for a report that still names
        // it.
        Category::PodbufInlineAppend
        | Category::PodbufRemoteInlineGrowth
        | Category::PodbufWidthChange
        | Category::PodbufStrictEnumAppend => {
            if encodings.contains(&"podbuf") {
                Verdict::Breaking
            } else {
                Verdict::Compatible
            }
        }
        Category::FlatbuffersWidthChange => {
            if encodings.contains(&"flatbuffers") {
                Verdict::Breaking
            } else {
                Verdict::Compatible
            }
        }
        Category::Proto3WidthChange => {
            if encodings.contains(&"proto3") {
                Verdict::Breaking
            } else {
                Verdict::Compatible
            }
        }
    }
}

// ==========================================================================
// Visibility.
// ==========================================================================

/// A change to the visibility a declaration is published at.
///
/// Visibility rides the surface grammar next to doc comments, but it is not
/// metadata to a consumer. `internal` maps to the target's package-private
/// mechanism — Rust `pub(crate)`, a non-exported TypeScript member (ADR-0002
/// §8) — so narrowing `public` to `internal` deletes the declaration from every
/// out-of-package consumer's build. That is the plainest form of "narrows a
/// consumer-visible guarantee" in ADR-0008 decision 14, even though the byte
/// layout on the wire never moves.
///
/// Widening `internal` to `public` only offers more, so it is compatible. Any
/// direction involving an unset visibility is breaking, following the module's
/// unlisted-is-breaking rule.
fn visibility(change: &Change, old: &v2::Package, new: &v2::Package) -> Verdict {
    let (Some(old_visibility), Some(new_visibility)) = (
        find_visibility(old, &change.path, |name| find_old_shape(old, new, name)),
        find_visibility(new, &change.path, |name| find_shape(new, name)),
    ) else {
        return Verdict::Breaking;
    };

    match (
        v2::Visibility::try_from(old_visibility),
        v2::Visibility::try_from(new_visibility),
    ) {
        (Ok(v2::Visibility::Internal), Ok(v2::Visibility::Public)) => Verdict::Compatible,
        _ => Verdict::Breaking,
    }
}

/// The visibility published at a change's path: an interaction inside an
/// interface or service shape, or a package-level declaration, interface, or
/// service. `shape_of` resolves the container name the path carries to this
/// side's shape — by name on the new side, and on the old side the way the
/// walk matched it ([`find_old_shape`]), since a renamed interface's path
/// carries only its new name.
fn find_visibility<'a>(
    package: &'a v2::Package,
    path: &str,
    shape_of: impl Fn(&str) -> Option<v2::InterfaceShape<'a>>,
) -> Option<i32> {
    let mut segments = path.split('/').skip(1);
    let name = segments.next()?;

    if let Some(member) = segments.next() {
        return shape_of(name)?
            .interface
            .interactions
            .iter()
            .find(|decl| decl.name == member)
            .map(|decl| decl.visibility);
    }
    if let Some(decl) = find_decl(package, name) {
        return Some(decl.visibility);
    }
    // `Package::shapes` answers for a named interface and for a service with an
    // inline shape, and `InterfaceShape::visibility` reads the authoritative
    // field in each case — the owning service's for an inline shape, whose own
    // `Interface.visibility` is `VISIBILITY_UNSPECIFIED` by construction.
    if let Some(shape) = shape_of(name) {
        return Some(shape.visibility());
    }
    // A service naming an interface after `:` carries no shape of its own, so
    // it is not in `shapes()`; its visibility is still the service's.
    package
        .services
        .iter()
        .find(|service| service.name == name)
        .map(|service| service.visibility)
}

// ==========================================================================
// Interaction append — the identity-reuse guard.
// ==========================================================================

/// An interaction (or a freshly minted tombstone) added after every slot that
/// existed before. Appending is compatible, but only when the slot it takes was
/// never occupied: an ordinal freed by an untombstoned removal and handed to a
/// new name **reuses a wire identity**, which ADR-0008 decision 14 lists first
/// among breaking changes.
///
/// The walk labels that case `InteractionAppended` because the new name does sit
/// after every surviving slot; the reuse is only visible by looking back at what
/// the old snapshot held at that ordinal, which is why the check lives here and
/// not in the walk.
fn appended(change: &Change, old: &v2::Package, new: &v2::Package) -> Verdict {
    let Some((container, member)) = member_path(change) else {
        return Verdict::Breaking;
    };
    let (Some(old_iface), Some(new_iface)) = (
        find_old_interface(old, new, container),
        find_interface(new, container),
    ) else {
        return Verdict::Breaking;
    };
    let Some(ordinal) = slot_ordinal(new_iface, member) else {
        return Verdict::Breaking;
    };

    for (name, old_ordinal) in slots(old_iface) {
        if old_ordinal == ordinal && name != member {
            return Verdict::Breaking;
        }
    }
    Verdict::Compatible
}

// ==========================================================================
// Additions — package level, and the append-only composite bodies.
// ==========================================================================

/// A declaration present only in the new snapshot.
///
/// A package-level addition — a new decl, interface, or service — is compatible:
/// nothing that existed moved. A composite member addition is compatible only
/// when it is a genuine append: typl §7.4 makes struct fields and union arms one
/// append-only rule ("new fields are added at the end of the struct or union"),
/// and an enum value appends by taking a number above every live and every
/// retired one.
///
/// An appended struct field must also be readable from an old payload, which
/// does not carry it ([`absence_reads_as_legal`], driftsys/ridl#598).
fn added(change: &Change, old: &v2::Package, new: &v2::Package, scope: &[&v2::Package]) -> Verdict {
    let Some((container, member)) = member_path(change) else {
        // One or two segments: a whole package, or a package-level decl,
        // interface, or service.
        return Verdict::Compatible;
    };
    let (Some(old_decl), Some(new_decl)) = (find_decl(old, container), find_decl(new, container))
    else {
        return Verdict::Breaking;
    };

    // The append test is a property of the whole body, and reading the body is
    // what catches a *surviving* member whose slot moved — which the walk does
    // not report alongside an addition. The member name is read only for a
    // struct field, whose type decides whether an old payload stays readable.
    use v2::decl::Kind;
    let appended = match (&old_decl.kind, &new_decl.kind) {
        (Some(Kind::StructDef(old_def)), Some(Kind::StructDef(new_def))) => {
            appended_slot(
                &struct_slots(old_def),
                &struct_reserved(old_def),
                &struct_slots(new_def),
            ) && absence_reads_as_legal(new_def, member, new, scope)
        }
        (Some(Kind::UnionDef(old_def)), Some(Kind::UnionDef(new_def))) => {
            // A result union's arms are its transport identity (ADR-0008
            // decision 4): any arm change flips it.
            !old_def.is_result
                && !new_def.is_result
                && appended_slot(
                    &union_slots(old_def),
                    &union_reserved(old_def),
                    &union_slots(new_def),
                )
        }
        // The walk folds a strict append (`is_strict_enum_append`) into
        // `StrictEnumAppend` before this runs, so an append that reaches here
        // was open on both sides, and reading the new side is enough.
        (Some(Kind::EnumDef(old_def)), Some(Kind::EnumDef(new_def))) => {
            new_def.open
                && appended_slot(
                    &value_slots(&old_def.values),
                    &reserved_values(&old_def.reserved),
                    &value_slots(&new_def.values),
                )
        }
        (Some(Kind::EnumSetDef(old_def)), Some(Kind::EnumSetDef(new_def))) => {
            new_def.open
                && appended_slot(
                    &value_slots(&old_def.bits),
                    &[],
                    &value_slots(&new_def.bits),
                )
        }
        // A shape the table does not name classifies breaking.
        _ => false,
    };

    if appended {
        Verdict::Compatible
    } else {
        Verdict::Breaking
    }
}

/// Whether `new_decl` is `old_decl` with values or flags appended, both enums or
/// both enum sets, unless both sides are `open`: the append that is
/// [`Category::StrictEnumAppend`] (ADR-0031 decision 12).
pub(crate) fn is_strict_enum_append(old_decl: &v2::Decl, new_decl: &v2::Decl) -> bool {
    use v2::decl::Kind;
    match (&old_decl.kind, &new_decl.kind) {
        (Some(Kind::EnumDef(old_def)), Some(Kind::EnumDef(new_def))) => {
            !(old_def.open && new_def.open)
                && appended_slot(
                    &value_slots(&old_def.values),
                    &reserved_values(&old_def.reserved),
                    &value_slots(&new_def.values),
                )
        }
        (Some(Kind::EnumSetDef(old_def)), Some(Kind::EnumSetDef(new_def))) => {
            !(old_def.open && new_def.open)
                && appended_slot(
                    &value_slots(&old_def.bits),
                    &[],
                    &value_slots(&new_def.bits),
                )
        }
        _ => false,
    }
}

/// Whether a reader built against `new_set` refuses a payload in which the
/// field `member` of struct `container`, in package `package`, is absent —
/// the rule that makes an appended field breaking for its type
/// (driftsys/ridl#598). `context` holds packages that references resolve
/// against without being compared, such as `ridl.std`. `false` when
/// `container` is not a struct of that package. The `ridl check` desk check
/// reads it to say so in its RIDL-407 message for an append that also sits
/// beside a moved sibling.
pub fn absence_refused(
    new_set: &[v2::Package],
    context: &[v2::Package],
    package: &str,
    container: &str,
    member: &str,
) -> bool {
    let scope: Vec<&v2::Package> = new_set.iter().chain(context).collect();
    let Some(home) = new_set.iter().find(|candidate| candidate.name == package) else {
        return false;
    };
    match find_decl(home, container).and_then(|decl| decl.kind.as_ref()) {
        Some(v2::decl::Kind::StructDef(def)) => !absence_reads_as_legal(def, member, home, &scope),
        _ => false,
    }
}

/// Whether a reader built against the new struct body accepts a payload the old
/// body wrote, in which the appended field `member` is absent
/// (driftsys/ridl#598).
///
/// An optional field reads as absent. A non-optional field reads as the
/// FlatBuffers default, 0, when its type is a scalar, an enum or an enum set and
/// 0 is a legal value of that type. That is the condition under which the
/// FlatBuffers codec of `ridl-backend-rust` reads the absent field instead of
/// refusing it as a missing required field (driftsys/ridl#472), and the two
/// share its definition, [`ridl_ir::zero`]. Every other absent non-optional
/// field is refused: a string, bytes, struct, union, tuple, array or map field
/// is an offset with no default, and a scalar or enum whose type excludes 0 has
/// no legal value to read.
///
/// A type the classifier cannot resolve reads as refused, following the module's
/// unlisted-is-breaking rule: a type the diff cannot resolve is reported as
/// breaking. That includes a reference to another package when `scope` does
/// not hold it. No snapshot carries `ridl.std`, so it resolves only when the
/// caller passes it as context, as the `ridl` CLI does.
fn absence_reads_as_legal(
    def: &v2::StructDef,
    member: &str,
    home: &v2::Package,
    scope: &[&v2::Package],
) -> bool {
    let Some(r#type) = def.members.iter().find_map(|slot| match &slot.member {
        Some(v2::struct_member::Member::Field(field)) if field.name == member => {
            field.r#type.as_ref()
        }
        _ => None,
    }) else {
        return false;
    };
    ridl_ir::zero::field_type_holds_zero(r#type, |reference| resolve(home, scope, reference))
}

/// The declaration a type reference names on the new side, in the IR's
/// canonical form: a bare `Name` in `home`, and `pkg.Name` in the package of
/// that name — `home` itself or one of `scope`.
fn resolve<'a>(
    home: &'a v2::Package,
    scope: &[&'a v2::Package],
    reference: &str,
) -> Option<&'a v2::Decl> {
    match reference.rsplit_once('.') {
        Some((package, name)) => std::iter::once(home)
            .chain(scope.iter().copied())
            .find(|candidate| candidate.name == package)
            .and_then(|candidate| find_decl(candidate, name)),
        None => find_decl(home, reference),
    }
}

// ==========================================================================
// The derived `fixed_layout` flag.
// ==========================================================================

/// Removes each `constraint_changed` of a struct whose only difference is the
/// derived `fixed_layout` flag, when every declaration that the struct holds,
/// through all held types, is found on both sides and a break in it gets its
/// own line in this comparison. Otherwise the line stays: it can be the only
/// sign that a held declaration changed.
///
/// `compared` says whether a package is a compared package of the old and of
/// the new side. `remote_pass` says whether the remote declarations are
/// compared too, which only the per-side context entry points do.
pub(crate) fn drop_derived_layout_changes(
    changes: &mut Vec<Change>,
    (old, old_scope): (&v2::Package, &[&v2::Package]),
    (new, new_scope): (&v2::Package, &[&v2::Package]),
    compared: impl Fn(&str) -> (bool, bool),
    remote_pass: bool,
) {
    use v2::decl::Kind;
    changes.retain(|change| {
        if change.category != Category::ConstraintChanged {
            return true;
        }
        let Some((package, name)) = change.path.split_once('/') else {
            return true;
        };
        let (Some(old_decl), Some(new_decl)) = (find_decl(old, name), find_decl(new, name)) else {
            return true;
        };
        let mut same_flag = new_decl.clone();
        let (Some(Kind::StructDef(a)), Some(Kind::StructDef(b))) =
            (&old_decl.kind, &mut same_flag.kind)
        else {
            return true;
        };
        if a.fixed_layout == b.fixed_layout {
            return true;
        }
        // A line that stays with the flags made equal has another cause.
        b.fixed_layout = a.fixed_layout;
        let mut rest = Vec::new();
        crate::walk::diff_decl(package, name, old_decl, &same_flag, &mut rest);
        if rest
            .iter()
            .any(|c| c.category == Category::ConstraintChanged)
        {
            return true;
        }
        let holder = v2::FieldType {
            optional: false,
            kind: Some(v2::field_type::Kind::Named(name.to_owned())),
        };
        let (held, missing) = crate::direction::reached_with_missing(old, &holder, old_scope);
        missing
            || !held.iter().all(|(identity, (owner, old_held))| {
                let Some(new_held) = resolve(new, new_scope, identity) else {
                    return false;
                };
                match compared(&owner.name) {
                    (true, true) => true,
                    // The built-in package is the same on both sides.
                    (false, false) if owner.name == "ridl.std" => true,
                    // The remote comparison reports no changed backing, width or
                    // constraint for a scalar type that no interaction reaches.
                    (false, false) => {
                        remote_pass
                            && !matches!(
                                (&old_held.kind, &new_held.kind),
                                (Some(Kind::TypeDef(a)), Some(Kind::TypeDef(b)))
                                    if a != b
                            )
                    }
                    _ => false,
                }
            })
    });
}

/// Whether the new body is the old body with every pre-existing slot untouched
/// and every addition sitting above the highest slot ever used — live or
/// retired.
///
/// Both halves matter. A member whose slot number moved has had its wire
/// identity shifted even though its name survived, and the walk's composite
/// comparison does not report that alongside an addition. A member taking a
/// number at or below the old high-water mark is an insertion, or a reuse of a
/// retired number, which typl §7.4 forbids so a wire value never carries a new
/// meaning.
fn appended_slot(old: &[(String, i64)], old_retired: &[i64], new: &[(String, i64)]) -> bool {
    // The first slot of a name, as a linear search would find it.
    let mut new_slots: BTreeMap<&str, i64> = BTreeMap::new();
    for (name, slot) in new {
        new_slots.entry(name.as_str()).or_insert(*slot);
    }
    for (name, old_slot) in old {
        match new_slots.get(name.as_str()) {
            Some(new_slot) if new_slot == old_slot => {}
            // A surviving member moved, or vanished alongside the addition.
            _ => return false,
        }
    }

    // The high-water mark of the old body, live and retired slots together,
    // read once: every new member must be above it (`is_above_high_water`).
    let mark = old
        .iter()
        .map(|(_, slot)| *slot)
        .chain(old_retired.iter().copied())
        .max();
    let old_names: BTreeSet<&str> = old.iter().map(|(name, _)| name.as_str()).collect();
    for (name, slot) in new {
        if old_names.contains(name.as_str()) {
            continue;
        }
        if !is_above_high_water(*slot, mark) {
            return false;
        }
    }
    true
}

/// Whether `slot` is above every slot in `held`, which is the append rule for
/// one new member: the member keeps every existing ordinal or value, and it
/// does not reuse a retired one (typl §7.4).
///
/// `held` lists every slot the old body assigns or retires, live and
/// reserved together. When `held` is empty, any `slot` is above it. `ridl
/// check --baseline` calls this function, so the desk check and the
/// classifier apply one rule.
pub fn is_above_high_water(slot: i64, held: impl IntoIterator<Item = i64>) -> bool {
    held.into_iter().max().is_none_or(|mark| slot > mark)
}

// ==========================================================================
// Constraints — narrowed versus widened.
// ==========================================================================

/// A scalar constraint change on a named type. Widening is compatible only
/// when at least one new-side interaction reaches the type and every use is
/// sent by the consumer. Any received use, or no use, is breaking. Narrowing
/// remains breaking because it rejects values a consumer may already send.
///
/// A composite body changed in place reaches here with no member path and no
/// rendered values — the walk does not say which member changed inside it — and
/// classifies breaking.
fn constraint(
    change: &Change,
    old: &v2::Package,
    new: &v2::Package,
    scope: &[&v2::Package],
    directions: &mut crate::direction::DirectionCache,
) -> Verdict {
    let mut segments = change.path.split('/').skip(1);
    let (Some(name), None) = (segments.next(), segments.next()) else {
        return Verdict::Breaking;
    };
    let (Some(old_decl), Some(new_decl)) = (find_decl(old, name), find_decl(new, name)) else {
        return Verdict::Breaking;
    };

    use v2::decl::Kind;
    let (Some(Kind::TypeDef(old_def)), Some(Kind::TypeDef(new_def))) =
        (&old_decl.kind, &new_decl.kind)
    else {
        return Verdict::Breaking;
    };

    if narrows(old_def.constraint.as_ref(), new_def.constraint.as_ref()) {
        Verdict::Breaking
    } else {
        directions.widening_verdict(new, scope, &format!("{}.{}", new.name, name))
    }
}

/// Compare constraints with `matches` clauses treated as a set of pattern text
/// and constant name pairs. Names take part in equality, so adding, changing or
/// removing a name remains a reported change. Deprecated fields supply one
/// clause only when `matches` is empty. Order and duplicates do not count;
/// every other constraint field retains its protobuf equality semantics.
#[allow(deprecated)]
pub(crate) fn constraints_equal(
    old: Option<&v2::Constraint>,
    new: Option<&v2::Constraint>,
) -> bool {
    let canonical = |constraint: &v2::Constraint| {
        let clauses: BTreeSet<_> = ridl_ir::pattern::ir_match_clauses(constraint)
            .clauses
            .into_iter()
            .map(|clause| (clause.pattern, clause.pattern_const))
            .collect();
        let mut canonical = constraint.clone();
        canonical.pattern = None;
        canonical.pattern_const = None;
        canonical.matches = clauses
            .into_iter()
            .map(|(pattern, pattern_const)| v2::Match {
                pattern: pattern.map(str::to_owned),
                pattern_const: pattern_const.map(str::to_owned),
            })
            .collect();
        canonical
    };
    old.map(canonical) == new.map(canonical)
}

/// Whether the constraint moved in the narrowing direction on any facet.
///
/// Each bound is judged independently and any narrowing decides the whole
/// change, so a mixed edit — a lowered `min` with a lowered `max` — is breaking
/// on the half that narrows. A stepped minimum also defines the grid origin,
/// so a shifted grid is breaking even when the interval widens.
/// A clause with unchanged text narrows when it gains or changes a constant
/// name. Removing only its constant name does not narrow.
pub(crate) fn narrows(old: Option<&v2::Constraint>, new: Option<&v2::Constraint>) -> bool {
    if constraints_equal(old, new) {
        return false;
    }
    let (Some(old), Some(new)) = (old, new) else {
        // A constraint appearing where there was none bounds a previously
        // unbounded value; dropping one entirely only widens.
        return old.is_none() && new.is_some();
    };

    // A raised floor or a lowered ceiling rejects values that were legal.
    if raised(old.min.as_deref(), new.min.as_deref())
        || lowered(old.max.as_deref(), new.max.as_deref())
    {
        return true;
    }
    // Length bounds are the same rule over character and byte counts.
    if raised_u64(old.len_min, new.len_min) || lowered_u64(old.len_max, new.len_max) {
        return true;
    }
    // A step quantizes: added or changed at all it can exclude values that were
    // legal, and the classifier does not prove divisibility. Removed, it widens.
    if new.step.is_some() && old.step != new.step {
        return true;
    }
    // A minimum is also the origin of a stepped grid. Widening the interval
    // only preserves old values when the origin moves by whole steps.
    if let Some(step) = new.step.as_deref()
        && old.min != new.min
        && !same_grid(old.min.as_deref(), new.min.as_deref(), step)
    {
        return true;
    }
    // A clause added or rewritten can reject strings that matched before.
    // Removing a clause widens; order and duplicate clauses have no effect.
    let old_clauses = ridl_ir::pattern::ir_match_clauses(old);
    let new_clauses = ridl_ir::pattern::ir_match_clauses(new);
    new_clauses.clauses.iter().any(|clause| {
        !old_clauses.clauses.iter().any(|old_clause| {
            old_clause.pattern == clause.pattern
                && (clause.pattern_const.is_none()
                    || old_clause.pattern_const == clause.pattern_const)
        })
    })
}

/// Whether two origins differ by a whole positive step, in exact decimal
/// arithmetic. An omitted minimum has origin zero (typl §4.3). Unknown
/// spellings fail closed, as do invalid steps from foreign IR snapshots.
fn same_grid(old: Option<&str>, new: Option<&str>, step: &str) -> bool {
    use num_bigint::BigInt;

    let read = |text: &str| -> Option<(BigInt, usize)> {
        let (negative, digits) = split_sign(text)?;
        let (whole, fraction) = digits.split_once('.').unwrap_or((&digits, ""));
        if whole.is_empty() || (digits.contains('.') && fraction.is_empty()) {
            return None;
        }
        let coefficient = BigInt::parse_bytes(format!("{whole}{fraction}").as_bytes(), 10)?;
        Some((
            if negative { -coefficient } else { coefficient },
            fraction.len(),
        ))
    };
    let (Some(old), Some(new), Some(step)) = (
        read(old.unwrap_or("0")),
        read(new.unwrap_or("0")),
        read(step),
    ) else {
        return false;
    };
    let scale = old.1.max(new.1).max(step.1);
    let rescale = |(coefficient, places): (BigInt, usize)| -> Option<BigInt> {
        Some(coefficient * BigInt::from(10).pow(u32::try_from(scale - places).ok()?))
    };
    let (Some(old), Some(new), Some(step)) = (rescale(old), rescale(new), rescale(step)) else {
        return false;
    };
    step > BigInt::from(0) && (old - new) % step == BigInt::from(0)
}

/// Whether a lower bound was added or moved up.
fn raised(old: Option<&str>, new: Option<&str>) -> bool {
    match (old, new) {
        (None, Some(_)) => true,
        (Some(old), Some(new)) => cmp_decimal(new, old).is_none_or(std::cmp::Ordering::is_gt),
        _ => false,
    }
}

/// Whether an upper bound was added or moved down.
fn lowered(old: Option<&str>, new: Option<&str>) -> bool {
    match (old, new) {
        (None, Some(_)) => true,
        (Some(old), Some(new)) => cmp_decimal(new, old).is_none_or(std::cmp::Ordering::is_lt),
        _ => false,
    }
}

fn raised_u64(old: Option<u64>, new: Option<u64>) -> bool {
    match (old, new) {
        (None, Some(_)) => true,
        (Some(old), Some(new)) => new > old,
        _ => false,
    }
}

fn lowered_u64(old: Option<u64>, new: Option<u64>) -> bool {
    match (old, new) {
        (None, Some(_)) => true,
        (Some(old), Some(new)) => new < old,
        _ => false,
    }
}

/// Orders two canonical decimal strings exactly, without going through a float
/// (the IR carries exact decimals for precisely this reason, ADR-0007 decision
/// 9). Returns `None` when either side is not a plain decimal, which callers
/// read as "cannot prove this relaxes".
///
/// The `None` case is not dead. `ridlc` only ever writes canonical decimals, but
/// [`load_ir_json`](crate::load_ir_json) deserializes a snapshot off disk and a
/// bound is a plain string there, so a hand-edited or foreign `.ir.json` can
/// carry an exponent form or any other spelling this function does not read.
fn cmp_decimal(left: &str, right: &str) -> Option<std::cmp::Ordering> {
    use std::cmp::Ordering;

    let (left_negative, left_digits) = split_sign(left)?;
    let (right_negative, right_digits) = split_sign(right)?;
    if left_negative != right_negative {
        // Zero is signless in canonical form, so a sign disagreement is a real
        // ordering: the negative side is the smaller one.
        return Some(if left_negative {
            Ordering::Less
        } else {
            Ordering::Greater
        });
    }

    let magnitude = cmp_magnitude(&left_digits, &right_digits)?;
    Some(if left_negative {
        magnitude.reverse()
    } else {
        magnitude
    })
}

/// Splits an optional leading sign from a decimal, rejecting anything that is
/// not sign-digits-optional-fraction.
fn split_sign(text: &str) -> Option<(bool, String)> {
    let (negative, rest) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text.strip_prefix('+').unwrap_or(text)),
    };
    if rest.is_empty() || !rest.chars().all(|c| c.is_ascii_digit() || c == '.') {
        return None;
    }
    if rest.matches('.').count() > 1 {
        return None;
    }
    Some((negative, rest.to_string()))
}

/// Orders two unsigned decimal magnitudes by integer part then fraction, so
/// `9` < `10` and `1.5` < `1.50001`.
fn cmp_magnitude(left: &str, right: &str) -> Option<std::cmp::Ordering> {
    use std::cmp::Ordering;

    let (left_int, left_frac) = left.split_once('.').unwrap_or((left, ""));
    let (right_int, right_frac) = right.split_once('.').unwrap_or((right, ""));

    let left_int = left_int.trim_start_matches('0');
    let right_int = right_int.trim_start_matches('0');
    let by_length = left_int.len().cmp(&right_int.len());
    if by_length != Ordering::Equal {
        return Some(by_length);
    }
    let by_int = left_int.cmp(right_int);
    if by_int != Ordering::Equal {
        return Some(by_int);
    }

    // Compare fractions digit by digit, padding the shorter with zeros.
    let width = left_frac.len().max(right_frac.len());
    let pad = |frac: &str| format!("{frac:0<width$}");
    Some(pad(left_frac).cmp(&pad(right_frac)))
}

// ==========================================================================
// Timing.
// ==========================================================================

/// A resolved timing change on a signal or event (ADR-0008 decision 12).
///
/// `min` is the rate floor and `max` the staleness bound, so the consumer-facing
/// guarantee strengthens when `min` rises or `max` falls and weakens when either
/// moves the other way. A bound added or removed, or the strict-periodic/range
/// mode flipped, changes what a consumer may assume at all — rmdl clocks key on
/// strict — and is breaking in both directions.
fn timing(change: &Change, old: &v2::Package, new: &v2::Package) -> Verdict {
    let Some((container, member)) = member_path(change) else {
        return Verdict::Breaking;
    };
    let (Some(old_decl), Some(new_decl)) = (
        find_old_interaction(old, new, container, member),
        find_interaction(new, container, member),
    ) else {
        return Verdict::Breaking;
    };
    let (Some(old_timing), Some(new_timing)) =
        (interaction_timing(old_decl), interaction_timing(new_decl))
    else {
        // An interaction kind that carries no timing at all. The walk cannot
        // produce this: it emits `TimingChanged` only inside its signal and
        // event arms, so both sides are already a timed kind by the time a
        // change reaches here. It is still reachable, because [`classify`] is
        // public and takes any hand-built `Change` — so the arm stays, follows
        // the module's unlisted-is-breaking rule, and carries a test of its own.
        // It is deliberately not a `debug_assert!`: a caller passing a category
        // the walk would not have emitted is asking a question, not committing
        // a bug, and aborting a debug build over it would be wrong.
        return Verdict::Breaking;
    };

    let (Some(old_timing), Some(new_timing)) = (old_timing, new_timing) else {
        // Timing appearing where there was none, or dropped, is a bound added
        // or removed.
        return Verdict::Breaking;
    };

    if old_timing.mode != new_timing.mode {
        return Verdict::Breaking;
    }
    // A floor lowered, a ceiling raised, or either bound added or removed.
    if lowered(old_timing.min_us.as_deref(), new_timing.min_us.as_deref())
        || dropped(old_timing.min_us.as_deref(), new_timing.min_us.as_deref())
        || raised(old_timing.max_us.as_deref(), new_timing.max_us.as_deref())
        || dropped(old_timing.max_us.as_deref(), new_timing.max_us.as_deref())
    {
        return Verdict::Breaking;
    }
    // What remains is a floor raised, a ceiling lowered, or only
    // `default_applied` flipped over identical bounds — a default made explicit.
    Verdict::Compatible
}

/// A declared RPC-bound change on a command or query (ADR-0015 decision 8).
///
/// The two bounds keep their generic §9 meaning — `min` the rate floor, `max`
/// the staleness bound — but on an RPC `min` is the **call throttle** and
/// constrains the consumer, so its direction inverts against [`timing`]'s
/// convention: raising it withdraws a call rate the caller was entitled to
/// use (breaking), and lowering it leaves the caller less constrained
/// (compatible). `max` is the response bound, a provider promise, and keeps
/// the provider-side rule: raised is a weaker promise (breaking), lowered a
/// stronger one (compatible). A bound added or removed — the whole annotation
/// included — is breaking in both directions, exactly as in [`timing`]:
/// callers size timeouts against a declared bound, so its appearance and its
/// disappearance both change what a consumer may assume at all.
///
/// This is a distinct category rather than a kind-aware branch inside
/// [`timing`] so that a missed branch fails closed (ADR-0012 decision 9): the
/// deny lints above turn a missing arm into a compile error rather than a
/// silently inherited signal rule that calls a raised RPC `min` compatible.
fn rpc_bound(change: &Change, old: &v2::Package, new: &v2::Package) -> Verdict {
    let Some((container, member)) = member_path(change) else {
        return Verdict::Breaking;
    };
    let (Some(old_decl), Some(new_decl)) = (
        find_old_interaction(old, new, container, member),
        find_interaction(new, container, member),
    ) else {
        return Verdict::Breaking;
    };
    let (Some(old_timing), Some(new_timing)) = (rpc_timing(old_decl), rpc_timing(new_decl)) else {
        // An interaction kind that is not an RPC. The walk cannot produce
        // this — it emits `RpcBoundChanged` only inside its command and query
        // arms — but [`classify`] is public and takes any hand-built
        // [`Change`], so the arm stays and follows the module's
        // unlisted-is-breaking rule (see [`timing`] for why it is not a
        // `debug_assert!`).
        return Verdict::Breaking;
    };

    let (Some(old_timing), Some(new_timing)) = (old_timing, new_timing) else {
        // The annotation appearing where there was none, or dropped, is a
        // bound added or removed — breaking in both directions.
        return Verdict::Breaking;
    };

    // The mode is always `Range` on an RPC (ADR-0015 decision 7); anything
    // else in a snapshot is erroneous IR, and a flip is breaking regardless.
    if old_timing.mode != new_timing.mode {
        return Verdict::Breaking;
    }
    // A throttle raised, a response bound raised, or either bound added or
    // removed. `raised` covers the added case (`None` → `Some`), `dropped` the
    // removed one. This is [`timing`]'s predicate with the `min` direction
    // inverted — `raised` where the signal rule reads `lowered`.
    if raised(old_timing.min_us.as_deref(), new_timing.min_us.as_deref())
        || dropped(old_timing.min_us.as_deref(), new_timing.min_us.as_deref())
        || raised(old_timing.max_us.as_deref(), new_timing.max_us.as_deref())
        || dropped(old_timing.max_us.as_deref(), new_timing.max_us.as_deref())
    {
        return Verdict::Breaking;
    }
    // What remains is a throttle lowered, a response bound lowered, or only
    // `default_applied` flipped over identical bounds — a default made
    // explicit (ADR-0015 decision 7), the rule [`timing`] gives a signal. The
    // caller is less constrained, or the provider promises more, or neither
    // changed.
    Verdict::Compatible
}

/// Whether a bound present before is absent now.
fn dropped(old: Option<&str>, new: Option<&str>) -> bool {
    old.is_some() && new.is_none()
}

/// The resolved timing of a signal or event; `None` for interaction kinds that
/// carry none, and `Some(None)` for a timed kind with the field unset.
fn interaction_timing(decl: &v2::Decl) -> Option<Option<&v2::Timing>> {
    use v2::decl::Kind;
    match &decl.kind {
        Some(Kind::SignalDef(def)) => Some(def.timing.as_ref()),
        Some(Kind::EventDef(def)) => Some(def.timing.as_ref()),
        _ => None,
    }
}

/// The declared timing of a command or query; `None` for other kinds, and
/// `Some(None)` for an RPC with no bound at all. An RPC bound may come from a
/// default (ADR-0015 decisions 4 and 7, as amended).
fn rpc_timing(decl: &v2::Decl) -> Option<Option<&v2::Timing>> {
    use v2::decl::Kind;
    match &decl.kind {
        Some(Kind::CommandDef(def)) => Some(def.timing.as_ref()),
        Some(Kind::QueryDef(def)) => Some(def.timing.as_ref()),
        _ => None,
    }
}

// ==========================================================================
// Contracts.
// ==========================================================================

/// A `require`/`ensure` clause-set change on a command or query.
///
/// A `require` is a precondition the caller must meet: adding one, or rewriting
/// one, rejects callers that were legal. An `ensure` is a postcondition the
/// caller may rely on: removing one, or rewriting one, withdraws a guarantee.
/// Clause text is compared verbatim, and so is what each name of it means
/// ([`same_clause`]). The classifier never tries to prove that one clause
/// implies another (ADR-0008 decision 14), so a rewrite, or a name that means
/// another declaration, reads as an addition on the `require` side and as a
/// removal on the `ensure` side, and both are breaking.
fn contract(change: &Change, old: &v2::Package, new: &v2::Package) -> Verdict {
    let Some((container, member)) = member_path(change) else {
        return Verdict::Breaking;
    };
    let (Some(old_decl), Some(new_decl)) = (
        find_old_interaction(old, new, container, member),
        find_interaction(new, container, member),
    ) else {
        return Verdict::Breaking;
    };
    let (Some(old_clauses), Some(new_clauses)) = (contracts(old_decl), contracts(new_decl)) else {
        return Verdict::Breaking;
    };

    if !covers(old_clauses, new_clauses, v2::ContractKind::Require)
        || !covers(new_clauses, old_clauses, v2::ContractKind::Ensure)
    {
        return Verdict::Breaking;
    }
    Verdict::Compatible
}

/// The same canonical text fixes the operators and literal values. Every
/// snapshot records which signals and parameters the clause reads. Compare the
/// resolved bindings, in source order, only when both sides have a tree.
/// `signal_refs` holds `Interface.signal`, and a clause reads signals of its own
/// interface only, so the interface name is left out: a rename keeps the clause.
pub(crate) fn same_clause(a: &v2::Contract, b: &v2::Contract) -> bool {
    a.kind == b.kind
        && a.source == b.source
        && signals(a).eq(signals(b))
        && a.param_refs == b.param_refs
        && a.uses_result == b.uses_result
        && match (&a.tree, &b.tree) {
            (Some(left), Some(right)) => left.nodes().map(binding).eq(right.nodes().map(binding)),
            _ => true,
        }
}

fn signals(clause: &v2::Contract) -> impl Iterator<Item = &str> {
    let name = |signal: &'_ String| signal.rfind('.').map_or(0, |dot| dot + 1);
    clause
        .signal_refs
        .iter()
        .map(move |signal| &signal[name(signal)..])
}

fn binding(node: &v2::ContractExpr) -> (i32, &str) {
    (node.kind, &node.canonical)
}

/// Whether every clause of this kind appears in the superset, counting duplicates.
fn covers(superset: &[v2::Contract], subset: &[v2::Contract], kind: v2::ContractKind) -> bool {
    let mut remaining: Vec<_> = superset.iter().collect();
    for clause in subset.iter().filter(|c| c.kind == kind as i32) {
        let Some(index) = remaining.iter().position(|held| same_clause(held, clause)) else {
            return false;
        };
        remaining.swap_remove(index);
    }
    true
}

/// The contract clauses of a command or query; `None` for kinds that carry none.
pub(crate) fn contracts(decl: &v2::Decl) -> Option<&[v2::Contract]> {
    use v2::decl::Kind;
    match &decl.kind {
        Some(Kind::CommandDef(def)) => Some(&def.contracts),
        Some(Kind::QueryDef(def)) => Some(&def.contracts),
        _ => None,
    }
}

// ==========================================================================
// Path resolution and IR lookups.
// ==========================================================================

/// Splits a `package/container/member` path into its container and member.
/// Returns `None` for the shorter package-level paths.
fn member_path(change: &Change) -> Option<(&str, &str)> {
    let mut segments = change.path.split('/').skip(1);
    let container = segments.next()?;
    let member = segments.next()?;
    if segments.next().is_some() {
        return None;
    }
    Some((container, member))
}

pub(crate) fn find_decl<'a>(package: &'a v2::Package, name: &str) -> Option<&'a v2::Decl> {
    package.decls.iter().find(|decl| decl.name == name)
}

/// The shape a name refers to — a top-level interface, or the inline shape of
/// a service, which the walk descends into under the service's own global
/// name. `Package::shapes` keys both on exactly that identity, so one lookup
/// covers them.
fn find_shape<'a>(package: &'a v2::Package, name: &str) -> Option<v2::InterfaceShape<'a>> {
    package.shapes().find(|shape| shape.name == name)
}

/// The old side of the shape a diff path names, found the way the walk
/// matched it (lock design §7; plan decision PD-14): by the frozen
/// `interfaces.lock` number of the new side's shape when it has one, and by
/// name otherwise — the new side has no identity, or does not hold the name
/// at all. A renamed interface's member changes therefore classify as any
/// other interface's, although their paths carry only the new name.
fn find_old_shape<'a>(
    old: &'a v2::Package,
    new: &v2::Package,
    name: &str,
) -> Option<v2::InterfaceShape<'a>> {
    let by_number = find_shape(new, name)
        .filter(|shape| frozen(shape.interface))
        .and_then(|shape| {
            old.shapes().find(|candidate| {
                frozen(candidate.interface) && candidate.interface.number == shape.interface.number
            })
        });
    by_number.or_else(|| find_shape(old, name))
}

fn find_interface<'a>(package: &'a v2::Package, name: &str) -> Option<&'a v2::Interface> {
    find_shape(package, name).map(|shape| shape.interface)
}

fn find_old_interface<'a>(
    old: &'a v2::Package,
    new: &v2::Package,
    name: &str,
) -> Option<&'a v2::Interface> {
    find_old_shape(old, new, name).map(|shape| shape.interface)
}

fn find_interaction<'a>(
    package: &'a v2::Package,
    container: &str,
    member: &str,
) -> Option<&'a v2::Decl> {
    find_interface(package, container)?
        .interactions
        .iter()
        .find(|decl| decl.name == member)
}

/// The old side's interaction under a `<package>/<container>/<member>` path,
/// with the container resolved by [`find_old_shape`].
fn find_old_interaction<'a>(
    old: &'a v2::Package,
    new: &v2::Package,
    container: &str,
    member: &str,
) -> Option<&'a v2::Decl> {
    find_old_interface(old, new, container)?
        .interactions
        .iter()
        .find(|decl| decl.name == member)
}

/// Every slot of an interface body as (name, ordinal), tombstones included — a
/// tombstone occupies its ordinal exactly so the slot is never reused
/// (ridl §11).
///
/// A tombstone whose name is unset still holds its slot. The interface-body
/// `reserved` form accepts a bare ordinal or a string literal as well as a
/// name, and both lower to `Reserved { name: None }`; dropping those from the
/// slot list would leave their ordinals looking free, and a new interaction
/// taking one would classify as a clean append. The empty name never equals a
/// real interaction name, so the slot is held against every reuse without
/// matching anything.
fn slots(interface: &v2::Interface) -> Vec<(&str, u32)> {
    interface
        .interactions
        .iter()
        .filter_map(|decl| match &decl.kind {
            Some(v2::decl::Kind::ReservedSlot(reserved)) => {
                Some((reserved.name.as_deref().unwrap_or(""), decl.ordinal))
            }
            Some(_) => Some((decl.name.as_str(), decl.ordinal)),
            None => None,
        })
        .collect()
}

fn slot_ordinal(interface: &v2::Interface, member: &str) -> Option<u32> {
    slots(interface)
        .into_iter()
        .find(|(name, _)| *name == member)
        .map(|(_, ordinal)| ordinal)
}

/// Every live struct field with its ordinal — the 1-based place in the body,
/// counting tombstones, that typl §7.4 makes the wire identity. Shared with the
/// walk, which reports a reorder by these ordinals.
pub(crate) fn struct_slots(def: &v2::StructDef) -> Vec<(String, i64)> {
    def.members
        .iter()
        .filter_map(|member| match &member.member {
            Some(v2::struct_member::Member::Field(field)) => {
                Some((field.name.clone(), i64::from(field.ordinal)))
            }
            _ => None,
        })
        .collect()
}

fn struct_reserved(def: &v2::StructDef) -> Vec<i64> {
    def.members
        .iter()
        .filter_map(|member| match &member.member {
            Some(v2::struct_member::Member::Reserved(reserved)) => {
                Some(i64::from(reserved.ordinal))
            }
            _ => None,
        })
        .collect()
}

/// Every union arm with its ordinal, on the same rule as [`struct_slots`].
pub(crate) fn union_slots(def: &v2::UnionDef) -> Vec<(String, i64)> {
    def.arms
        .iter()
        .map(|arm| (arm.name.clone(), i64::from(arm.ordinal)))
        .collect()
}

fn union_reserved(def: &v2::UnionDef) -> Vec<i64> {
    def.reserved
        .iter()
        .map(|reserved| i64::from(reserved.ordinal))
        .collect()
}

/// Enum values and enum-set bits key on their integer value, not a declaration
/// ordinal: the number is the wire identity (typl §7.4, §8).
pub(crate) fn value_slots(values: &[v2::EnumValue]) -> Vec<(String, i64)> {
    values
        .iter()
        .map(|value| (value.name.clone(), value.value))
        .collect()
}

fn reserved_values(reserved: &[v2::Reserved]) -> Vec<i64> {
    reserved.iter().filter_map(|entry| entry.value).collect()
}

// ==========================================================================
// `--explain` — the rule row for one category.
// ==========================================================================

/// Parses the snake_case word a report prints back into its category, so
/// `ridl diff --explain <category>` takes exactly what the report shows.
pub fn category_from_word(word: &str) -> Option<Category> {
    crate::CATEGORIES
        .into_iter()
        .find(|category| crate::category_word(*category) == word)
}

/// The rule row for a category: the classification table of ADR-0008 decision
/// 14 as text. This is the CI-facing documentation of record.
// A new variant must be given a real arm here, not swept into a
// catch-all: rustc forces *an* arm, and the arm its `help:` text
// proposes is `_ =>`, which classifies the new variant silently. The
// two lints below reject a wildcard over `Category` — the first when
// it covers several variants, the second when it covers exactly one,
// which is the case one added variant creates.
#[deny(
    clippy::wildcard_enum_match_arm,
    clippy::match_wildcard_for_single_variants
)]
pub fn explain(category: Category) -> &'static str {
    match category {
        Category::DeclAdded => concat!(
            "A declaration, interface, or service present only in the new snapshot.\n",
            "  compatible  a new package-level decl, interface, or service; an enum\n",
            "              value appended above every live and retired number; a\n",
            "              union arm appended at the end of the body (typl 7.4,\n",
            "              append-only); a struct field appended at the end of the body\n",
            "              when it is optional, or when it is a scalar, enum, or enum set\n",
            "              whose type allows the value 0\n",
            "  breaking    a member inserted below the highest slot ever used, a member\n",
            "              taking a retired number, any addition that moves a surviving\n",
            "              member's slot, or any arm of a result union (ADR-0008 d4); a\n",
            "              non-optional struct field appended whose type does not allow\n",
            "              0 — a string, bytes, struct, union, tuple, array, or map, a\n",
            "              scalar whose range or step excludes 0, an enum with no zero\n",
            "              member, or a type the diff cannot resolve (ridl diff\n",
            "              resolves ridl.std types). A reader of the new version\n",
            "              refuses every payload of the old one, which does not carry\n",
            "              the field (typl 7.4). Declare the new field optional instead\n",
            "              (`field : T?`): an absent optional field reads as absent\n",
            "  note        an interface is matched by its interfaces.lock number (lock\n",
            "              design 7): a frozen number the old side never held is a new\n",
            "              interface, and so is every provisional one — a declaration\n",
            "              with no lock entry carries no identity, and a rename keeps its\n",
            "              number, so it is never a renamed interface (interface_renamed)\n",
            "  remote      with per-side remote contexts, a member added to a used remote\n",
            "              declaration, where that is breaking, is reported at the consumer\n",
            "              path, with `<remote declaration>/<member>` after (ADR-0031\n",
            "              decision 13)"
        ),
        Category::DeclRemoved => concat!(
            "A declaration, interface, or service present only in the old snapshot.\n",
            "  breaking    a removed service, interface, decl, enum value, struct\n",
            "              field, or union arm withdraws something a consumer compiled\n",
            "              against\n",
            "  note        an interface is matched by its interfaces.lock number (lock\n",
            "              design 7), so an interface here is one whose number is gone\n",
            "              from the new side and not retired there — a lock line deleted\n",
            "              by hand, or a number changed by hand, which is this row plus\n",
            "              decl_added. A number the new side's lock retires is\n",
            "              interface_retired instead, and `ridl baseline` refuses to\n",
            "              publish the removal of a number it does not find retired\n",
            "              (RIDL-412). A removed unit, whose\n",
            "              packages are gone from the new set, is also decl_removed.\n",
            "              For its allocated interface numbers, `ridl baseline` refuses\n",
            "              publication with RIDL-412. To remove the unit on purpose,\n",
            "              run ridl baseline CURRENT_SOURCE --reset-history --out BASELINE\n",
            "              (see the CLI reference, Baseline publication and recovery)\n",
            "  caveat      a composite member retired the sanctioned way — replaced by\n",
            "              a `reserved` tombstone in its own slot (typl 7.4) — is also\n",
            "              reported breaking today, as a bare deletion is. This\n",
            "              errs on the safe side; carried as debt, see the note on\n",
            "              `diff_composite`. The interaction-level tombstone IS\n",
            "              recognised — see interaction_retired\n",
            "  remote      with per-side remote contexts, a member removed from a used\n",
            "              remote declaration is reported at the consumer path, with\n",
            "              `<remote declaration>/<member>` before (ADR-0031 decision 13)"
        ),
        Category::InterfaceRenamed => concat!(
            "An interface whose interfaces.lock number is the same on both sides and\n",
            "whose name changed.\n",
            "  compatible  always — the number is the interface's identity and its\n",
            "              routing key (lock design 7, rsdl decision D-7), so nothing\n",
            "              moves on the wire. Visible in source: a rename changes the\n",
            "              generated identity-table names in both wire backends, which\n",
            "              is why the text report lists it under the heading\n",
            "              \"compatible on the wire, visible in source\". The path\n",
            "              carries the new name and the detail old -> new; changes\n",
            "              inside the interface are reported under the new name and\n",
            "              classified as any other interface's\n",
            "  note        a provisional number is no identity: a declaration with no\n",
            "              lock entry is never matched, so a rename the lock does not\n",
            "              record is decl_removed plus decl_added, breaking, until\n",
            "              `ridl lock <pkg> --rename Old=New` records it"
        ),
        Category::InterfaceRetired => concat!(
            "An interface whose number the old snapshot held is gone from the new\n",
            "snapshot, whose interfaces.lock retires it.\n",
            "  compatible  always — the sanctioned removal of an interface: the entry\n",
            "              keeps its number forever with the word `retired`, so the\n",
            "              number is never allocated again (lock design 4 and 7, rsdl\n",
            "              decision D-7). A number gone with no retired entry is\n",
            "              decl_removed, breaking, and `ridl baseline` refuses to publish\n",
            "              it (RIDL-412)"
        ),
        Category::InterfaceFrozen => concat!(
            "An interface matched by name whose number is the same on both sides and\n",
            "whose provisional flag went from true to false: `ridl lock` froze the\n",
            "number in place.\n",
            "  compatible  always — the number is the routing key and it did not\n",
            "              change, so nothing moves on the wire. The catalog hash\n",
            "              changes, because it covers each interface's number and its\n",
            "              provisional flag, and a generated face refuses a port whose\n",
            "              catalog hash is another one (ADR-0023 decision 8): a peer\n",
            "              built before the lock and a peer built after it refuse each\n",
            "              other. This is why the text report lists it under the\n",
            "              heading \"compatible on the wire, may change the catalog\n",
            "              hash\".\n",
            "              The detail carries the number before and after, marked\n",
            "              (provisional) on the old side\n",
            "  note        a baseline never holds a provisional number (`ridl baseline`\n",
            "              refuses one, RIDL-411), so this change is seen between two\n",
            "              builds, or in a reversed comparison whose old side is a\n",
            "              build. A number 0 on either side, from a snapshot written\n",
            "              before the lock existed, is not compared"
        ),
        Category::InterfaceNumberChanged => concat!(
            "An interface matched across the two sides whose number differs.\n",
            "  breaking    always — the number is the interface's routing key, so a\n",
            "              peer built against the old number cannot reach the\n",
            "              interface at the new one. Seen between two provisional\n",
            "              builds when a sibling interface added before this one in\n",
            "              byte order moves its provisional number, and when `ridl\n",
            "              lock` freezes a provisional number as another number. The\n",
            "              detail carries the old and the new number, each marked\n",
            "              (provisional) when it is\n",
            "  note        two frozen numbers are matched by number, so they never\n",
            "              differ here: a frozen number changed by hand is\n",
            "              decl_removed plus decl_added. A number 0 on either side,\n",
            "              from a snapshot written before the lock existed, is not\n",
            "              compared.\n",
            "              Run `ridl lock` to freeze the numbers, so that a later\n",
            "              sibling cannot move them"
        ),
        Category::MemberReordered => concat!(
            "A surviving composite member whose slot in the body changed.\n",
            "  breaking    always — a struct field or union arm takes its wire\n",
            "              identity from its ordinal, its 1-based place in the body\n",
            "              counting tombstones (typl 7.4), so a member whose ordinal\n",
            "              changed has a new wire identity; the detail carries the old\n",
            "              and new ordinal. An enum value or enum-set bit takes its\n",
            "              identity from the explicit number it declares (typl 8, 9),\n",
            "              so one whose number changed has a new wire identity; the\n",
            "              detail carries the old and new value or bit. An enum or\n",
            "              enum-set body reordered with no number changed is\n",
            "              enum_reordered, compatible, instead\n",
            "  note        reported only when both bodies hold the same member names:\n",
            "              a reorder in the same edit as an addition or a removal is\n",
            "              reported through decl_added or decl_removed alone, and a\n",
            "              content change beside them as constraint_changed. A reorder\n",
            "              in the same edit as an in-place change to the body is\n",
            "              reported with constraint_changed on the container as well.\n",
            "              An enum or enum-set body whose only differences are changed\n",
            "              numbers, in any order, reports member_reordered alone\n",
            "  remote      with per-side remote contexts, a moved member of a used remote\n",
            "              declaration is reported at the consumer path, with\n",
            "              `<remote declaration>/<member>: <slot>` before and after\n",
            "              (ADR-0031 decision 13)"
        ),
        Category::EnumReordered => concat!(
            "An enum or enum-set body whose difference is only order: its values or\n",
            "bits reordered with no number changed, the enum's reserved list\n",
            "reordered with no entry added, removed or changed, or both.\n",
            "  compatible  always — a value or bit takes its identity from the\n",
            "              explicit number it declares (typl 8, 9), so nothing moves\n",
            "              on the wire. The catalog hash covers only the declarations\n",
            "              an interface reaches. When an interface reaches the enum or\n",
            "              enum set, the order of its values or bits, and of an enum's\n",
            "              reserved list, is part of the hash, so the hash changes\n",
            "              then, and a generated face refuses a port whose catalog hash\n",
            "              is another one (ADR-0023 decision 8). This is why the text\n",
            "              report lists it under the heading \"compatible on the wire,\n",
            "              may change the catalog hash\". The path is the container's;\n",
            "              there is no detail\n",
            "  note        a value or bit whose number changed is member_reordered,\n",
            "              breaking, not enum_reordered"
        ),
        Category::InteractionAppended => concat!(
            "An interaction added after every slot that existed before.\n",
            "  compatible  the slot it takes was never occupied\n",
            "  breaking    the slot was freed by an untombstoned removal and is now\n",
            "              reused by a new name — a reused wire identity (ADR-0008 d14)"
        ),
        Category::InteractionInserted => concat!(
            "An interaction added before the end of the interface body.\n",
            "  breaking    always — every later ordinal shifts, and the ordinal is the\n",
            "              transport identity (ridl 11)"
        ),
        Category::InteractionReordered => concat!(
            "A surviving interaction whose relative order in the body changed.\n",
            "  breaking    always — a reorder shifts wire identities (ridl 11)"
        ),
        Category::InteractionRemoved => concat!(
            "An interaction removed without a `reserved` tombstone holding its slot.\n",
            "  breaking    always — the freed ordinal is reusable, so the wire identity\n",
            "              is no longer permanent (ridl 11)"
        ),
        Category::InteractionRetired => concat!(
            "An interaction retired to a `reserved` tombstone in its own ordinal slot.\n",
            "  compatible  always — the sanctioned retirement: the slot stays occupied\n",
            "              and every later ordinal holds (ridl 11)"
        ),
        Category::NestedCountRaised => concat!(
            "The count of an indexed nested member (`slots : [Widget; N]`) was\n",
            "raised.\n",
            "  compatible  always — each added index takes a fresh interface number\n",
            "              from interfaces.lock (ADR-0037) and no existing instance\n",
            "              moves. The path is the member's; the detail is the old and\n",
            "              the new count"
        ),
        Category::NestedCountLowered => concat!(
            "The count of an indexed nested member was lowered.\n",
            "  compatible  every removed index is retired in the new side's\n",
            "              interfaces.lock (`ridl lock <unit> --retire Screen.slots`\n",
            "              retires the indexes under the prefix that the source no\n",
            "              longer declares), so no number is allocated again\n",
            "  note        a removed index the new lock does not retire is reported as\n",
            "              decl_removed, breaking, at the index's path, not as this\n",
            "              category. The path is the member's; the detail is the old\n",
            "              and the new count"
        ),
        Category::NestedMemberRenamed => concat!(
            "A nested member renamed with `ridl lock --rename`.\n",
            "  compatible  always — every instance keeps its interface number and the\n",
            "              member keeps its ordinal, so nothing moves on the wire.\n",
            "              Visible in source: the instance names change, which is why\n",
            "              the text report lists it under the heading \"compatible on\n",
            "              the wire, visible in source\". The path carries the new\n",
            "              name and the detail old -> new\n",
            "  note        a switch between the named and the indexed form is never a\n",
            "              rename: it is interaction_removed plus interaction_appended\n",
            "              and is breaking"
        ),
        Category::NestedTargetChanged => concat!(
            "A nested member that names another interface than before.\n",
            "  breaking    always — the instances route to a different interface, so a\n",
            "              consumer built against the old one reads the wrong\n",
            "              contract. The detail is the old and the new interface"
        ),
        Category::NestedDepthIntroduced => concat!(
            "The first nested member of an interface that another interface nests.\n",
            "  compatible  on the wire — the member adds instances and moves no\n",
            "              existing number. Visible in source: nesting is one level\n",
            "              deep, so the interface that nests this one now fails\n",
            "              RIDL-159, which is why the text report lists it under the\n",
            "              heading \"compatible on the wire, visible in source\". The\n",
            "              path is the new member's\n",
            "  note        a member inserted before an existing interaction also draws\n",
            "              interaction_inserted, which is breaking, and one placed in a\n",
            "              slot an untombstoned removal freed also draws\n",
            "              interaction_appended, breaking for the reused identity"
        ),
        Category::KindChanged => concat!(
            "An interaction whose kind changed (signal, event, command, query, fixed),\n",
            "or a declaration that is now of another kind (type, struct, enum, enum\n",
            "set, union, const). For a compared declaration, the path is the\n",
            "declaration's. With per-side remote contexts, a surviving old consumer\n",
            "use of a remote declaration reports the line at its consumer path, once\n",
            "per path and remote declaration, with `<remote declaration>: <kind>`\n",
            "before and after (ADR-0031 decision 13). A side without remote context\n",
            "draws no remote line.\n",
            "  breaking    any direction — the kind selects the transport shape and\n",
            "              the wire form of the value. With `--encoding podbuf`, a\n",
            "              remote struct that changes kind where it is held inline\n",
            "              (struct field, tuple member, exact-length array element)\n",
            "              exits 2 with no report"
        ),
        Category::PayloadChanged => concat!(
            "A signal, event, or fixed payload type changed.\n",
            "  breaking    any direction, a stream added or removed included"
        ),
        Category::ReturnChanged => concat!(
            "A query return shape changed.\n",
            "  breaking    any direction — an ok-arm change, an error arm added, removed,\n",
            "              or retyped, a stream added or removed, or any other change to\n",
            "              the synthesized inline `T | E` transport identity (ADR-0008 d4:\n",
            "              interface + interaction ordinal + ordered arm types)"
        ),
        Category::ParamsChanged => concat!(
            "A command or query parameter list changed.\n",
            "  breaking    any direction — a parameter added, removed, renamed, retyped,\n",
            "              or a stream added or removed on one"
        ),
        Category::TimingChanged => concat!(
            "A signal or event resolved timing changed (ADR-0008 d12).\n",
            "  compatible  min raised (a higher rate floor) or max lowered (a tighter\n",
            "              staleness bound) with the mode unchanged; default_applied\n",
            "              flipped over identical resolved bounds — a default made\n",
            "              explicit\n",
            "  breaking    min lowered, max raised, a bound added where none was, a bound\n",
            "              removed, or the strict-periodic/range mode flipped\n",
            "  note        editing `[defaults].timing` needs no special rule: diff\n",
            "              compares resolved bounds, so it surfaces here on every\n",
            "              defaulted interaction (ridl 9.1)"
        ),
        Category::RpcBoundChanged => concat!(
            "A command or query declared RPC bound changed (ADR-0015 d8).\n",
            "  compatible  min lowered (the caller may call more often) or max lowered\n",
            "              (a stronger provider promise), with the mode unchanged;\n",
            "              default_applied flipped over identical resolved bounds — a\n",
            "              default made explicit\n",
            "  breaking    min raised — on an RPC, min is the call throttle and\n",
            "              constrains the caller, so raising it withdraws a call rate\n",
            "              the caller was entitled to use; max raised (a weaker provider\n",
            "              promise); a bound added or removed, the whole annotation\n",
            "              included\n",
            "  note        the min direction is the inverse of timing_changed's, which\n",
            "              is why this is a category of its own rather than a branch:\n",
            "              a missed branch would inherit the signal rule and call a\n",
            "              raised RPC min compatible (ADR-0012 d9, fail closed).\n",
            "              an RPC bound may come from a default, and diff compares\n",
            "              resolved bounds, so editing a default surfaces here on\n",
            "              every defaulted command or query (ridl 9.1)"
        ),
        Category::LimitChanged => concat!(
            "The payload limit of the interaction changed; every change of a limit is\n",
            "breaking, ADR-0030 decision 13.\n",
            "  breaking    a limit raised, lowered, added where none was, or removed"
        ),
        Category::ContractChanged => concat!(
            "A command or query require/ensure clause set changed (ridl 13).\n",
            "  compatible  a require removed, or an ensure added\n",
            "  breaking    a require added or its text changed, or an ensure removed or\n",
            "              its text changed. Clause text is compared verbatim: the\n",
            "              classifier does not prove that one clause implies another\n",
            "              (ADR-0008 d14). Also a name of an unchanged text that means\n",
            "              another declaration, or became a signal or a parameter"
        ),
        Category::InteractionClassChanged => concat!(
            "A name-paired interaction's family or operation shape changed\n",
            "(ADR-0012 d6).\n",
            "  breaking    any change, in either direction: the family selects the\n",
            "              obligations a consumer compiled against, and the shape\n",
            "              the gesture an intent command is. No source writes a\n",
            "              family other than dispatch yet; the walk compares the\n",
            "              fields from the start so the diff fails closed (ADR-0012 d9)"
        ),
        Category::WidthChanged => concat!(
            "A derived wire width or scalar backing changed.\n",
            "  breaking    any IntWidth or FloatWidth change, uint64 versus int64\n",
            "              included — the resolved width is part of the contract\n",
            "              (typl 4.2, 5.6)\n",
            "  remote      with per-side remote contexts, a remote scalar that an\n",
            "              interaction reaches is reported at the consumer path, with\n",
            "              `<remote declaration>: <representation>` before and after"
        ),
        Category::ConstraintChanged => concat!(
            "A scalar constraint changed, or a composite body changed in place.\n",
            "  compatible  widened only on a type reached by at least one interaction\n",
            "              and exclusively sent by the consumer (command or query\n",
            "              parameters, including streams). Widened means min lowered\n",
            "              without shifting a stepped grid, max\n",
            "              raised, a length bound loosened,\n",
            "              a step removed, a `matches` pattern removed (by literal or\n",
            "              by named constant), or the whole constraint dropped so the\n",
            "              value is unbounded again\n",
            "  breaking    widened on a received value (signal, event, fixed or query\n",
            "              reply, both fallible arms and stream elements included),\n",
            "              on a type reached in both directions, or on an unreached\n",
            "              type. Reachability follows nested types across packages.\n",
            "              Narrowed — min raised, max lowered, a length bound\n",
            "              tightened, a stepped grid shifted, a step added or changed\n",
            "              (divisibility between different steps is never\n",
            "              proved), a `matches` pattern added or rewritten (by literal\n",
            "              or by named constant), or a constraint appearing where there\n",
            "              was none, which bounds a previously unbounded value. A\n",
            "              composite body changed in place is breaking: the walk\n",
            "              does not say which member changed inside it\n",
            "  note        each facet is judged on its own and any one narrowing\n",
            "              decides the change, so a mixed edit is breaking on the half\n",
            "              that narrows. A widening that flips the resolved wire width\n",
            "              is separately reported as width_changed, which is always\n",
            "              breaking (typl 5.6). Per-side remote contexts report a changed\n",
            "              scalar constraint at each surviving consumer interaction path,\n",
            "              once per path and remote declaration, with the same rule.\n",
            "              Missing per-side context supplies no comparison. A used\n",
            "              remote struct, enum, enum set or union whose body changed\n",
            "              in place is reported at the consumer path, with\n",
            "              `<remote declaration>: old body` before and\n",
            "              `<remote declaration>: new body` after (ADR-0031\n",
            "              decision 13)."
        ),
        Category::InitChanged => concat!(
            "A declared or resolved init value changed.\n",
            "  breaking    any direction — the init is the value a consumer reads before\n",
            "              the first publish, so it is part of the contract (ridl 9.1)\n",
            "  remote      with per-side remote contexts, a changed init of a used remote\n",
            "              scalar type, or value of a remote constant that a contract\n",
            "              clause names, is reported at the consumer path, with\n",
            "              `<remote declaration>: <init>` before and after (ADR-0031\n",
            "              decision 13)"
        ),
        Category::ReservedNameRedeclared => concat!(
            "A name retired by a `reserved` tombstone is live again — an interaction\n",
            "inside an interface body.\n",
            "  breaking    always — a retired identity is never reused (ridl 11,\n",
            "              RIDL-401)"
        ),
        Category::ServiceChanged => concat!(
            "A service switched between the named list and an inline shape.\n",
            "  breaking    always — extraction rewrites the transport identity of every\n",
            "              fallible query in the shape: an inline shape derives it from\n",
            "              the service's global name, a named interface from its own name\n",
            "              (ADR-0008 d4, ADR-0015 d15). A changed list is not this\n",
            "              category: it is read as a set by the service_interface_*\n",
            "              rows (ADR-0015 d19, as amended 2026-09-15)"
        ),
        Category::ServiceInterfaceAdded => concat!(
            "An interface joined a service's set of interfaces.\n",
            "  compatible  always — nothing that existed moved: an interface's number\n",
            "              comes from its unit's interfaces.lock, not from its place\n",
            "              in the list, and the routing key does not contain the service\n",
            "              (ADR-0015 d19, as amended 2026-09-15)"
        ),
        Category::ServiceInterfaceRemoved => concat!(
            "An interface left a service's set of interfaces.\n",
            "  compatible  always — on the wire: the routing key does not contain the\n",
            "              service, so no identity moves, and a split into two services\n",
            "              is a removal plus an addition. Visible in source: the\n",
            "              Service.member addresses of that interface stop resolving\n",
            "              under this service, which is why the text report lists it\n",
            "              under the heading \"compatible on the wire, visible in\n",
            "              source\". A consumer that loses its only provider is a\n",
            "              wiring error for rsdl, not a package diff (ADR-0015 d19, as\n",
            "              amended 2026-09-15)"
        ),
        Category::DocOnly => concat!(
            "Only doc comment, labels, or deprecation metadata changed.\n",
            "  compatible  always — none of it reaches a consumer's build.\n",
            "              Visibility is NOT in this category: see\n",
            "              visibility_changed"
        ),
        Category::VisibilityChanged => concat!(
            "The visibility a declaration is published at changed.\n",
            "  compatible  internal -> public: the declaration is offered to more\n",
            "              consumers than before\n",
            "  breaking    public -> internal: `internal` maps to the target's\n",
            "              package-private mechanism — Rust `pub(crate)`, a\n",
            "              non-exported TypeScript member (ADR-0002 8) — so the\n",
            "              declaration disappears from every out-of-package\n",
            "              consumer's build. The wire layout does not move, but the\n",
            "              consumer-visible guarantee narrows (ADR-0008 d14). Any\n",
            "              direction involving an unset visibility is breaking"
        ),
        Category::PodbufRemoteInlineGrowth => concat!(
            "A remote declaration held inline by an old consumer has a larger podbuf size.\n",
            "The path belongs to the consumer; the values name the remote declaration\n",
            "and its old and new inline sizes. An inline member has no nested producer-size\n",
            "boundary, so its growth can move the fields after it even when only a remote\n",
            "pin changes and the local consumer declaration is unchanged. Producer-sized\n",
            "roots, array elements, map entries and union arms may grow, but their inline\n",
            "members may not. An append that fits entirely in the old head's pad bytes\n",
            "keeps the head size and draws no line; verify does not check pads.\n",
            "This category judges only remote inline growth; another breaking change of a\n",
            "used remote declaration that does not depend on `--encoding` draws its own\n",
            "category.\n",
            "  breaking    with `--encoding podbuf`\n",
            "  compatible  otherwise; listed under the heading \"breaking under podbuf\""
        ),
        Category::PodbufInlineAppend => concat!(
            "A struct field appended, compatible under the generic rule, to a\n",
            "struct another head holds inline on the old side — as a struct field,\n",
            "a tuple member, or an element of an exact-length array, in a struct,\n",
            "in the argument struct a call with several parameters induces, or in\n",
            "a tuple reply — when the field does not fit entirely inside the old\n",
            "head: the first-fit law places any of its bytes past the old head's\n",
            "size, so that the head grows. A field the law places entirely inside\n",
            "the old head, in its pad bytes, draws no line, because `verify` does\n",
            "not check pads; a field that starts in the pads and ends past the\n",
            "old size draws it. When several fields are appended at once, each is\n",
            "judged by its own bytes. Only a holder of the old side counts, because\n",
            "a holder new on the new side has no published copy;\n",
            "the detail names each inline use of the old side. The search mirrors\n",
            "the heads the encoder lays out, a declaration and a named induced\n",
            "tuple: a struct that is a root of its own (a single named parameter, a\n",
            "named reply, a signal, event or fixed payload), that is used only\n",
            "behind a descriptor (the element of a bounded array, the key or value\n",
            "of a map entry, a union arm), or only inside an exact-length array\n",
            "that is itself a root (a fixed payload `[S; 2..2]`, which has no head)\n",
            "is not reported: the root or the stride gives the producer's size, and\n",
            "the fields past it read as 0. A tuple inside such a root is a head,\n",
            "and a struct inside that tuple is a use.\n",
            "  breaking    with `--encoding podbuf`: the inline copy cannot grow\n",
            "              without moving the fields after it\n",
            "  compatible  otherwise; listed under the heading \"breaking under\n",
            "              podbuf\", so that a workspace that builds podbuf sees it"
        ),
        Category::PodbufWidthChange => concat!(
            "An enum value, an enum-set flag or a union arm appended, compatible\n",
            "under the generic rule, after which the podbuf integer of the enum or\n",
            "the enum set or the tag of the union is a different integer, by width\n",
            "or by signedness. podbuf lays an enum out as the narrowest integer\n",
            "that holds every declared value, signed when a value is negative\n",
            "(ADR-0031 decision 5), an enum set as its width, the narrowest\n",
            "unsigned integer that holds its highest bit, and a union's tag as the\n",
            "narrowest unsigned integer that holds the largest arm ordinal: a value\n",
            "above 255, a flag at bit 8 or an arm past ordinal 255 widens a `u8` to\n",
            "a `u16`, a value above 65535 or a flag at bit 16 a `u16` to a `u32`,\n",
            "and a flag at bit 32 widens a `u32` to a `u64`.\n",
            "A negative value appended to an enum that has values is below its\n",
            "highest value, an insert, which the generic rule reports as a breaking\n",
            "`decl_added` line and not as a width line; the integer turns signed\n",
            "only when an enum with no value gains values (`-1` gives an `i8`,\n",
            "`-1` and `200` an `i16`). The line is reported once per declaration\n",
            "and carries the old and the new integer. An append that keeps the\n",
            "integer draws no such line.\n",
            "  breaking    with `--encoding podbuf`: every head that holds the enum,\n",
            "              the enum set or the union lays out a different integer,\n",
            "              and an older reader misreads the value\n",
            "  compatible  otherwise; listed under the\n",
            "              heading \"breaking under podbuf\", so that a workspace\n",
            "              that builds podbuf sees it. An enum-set flag that widens\n",
            "              the integer also widens the enum set's FlatBuffers\n",
            "              scalar, which `flatbuffers_width_change` reports, and a\n",
            "              flag at bit 32 also widens the proto3 field, which\n",
            "              `proto3_width_change` reports"
        ),
        Category::PodbufStrictEnumAppend => concat!(
            "Superseded by `strict_enum_append`, which is breaking for every\n",
            "encoding. `ridl diff` no longer reports this category; the word stays\n",
            "so that a report or a script that names it still reads.\n",
            "  breaking    with `--encoding podbuf`\n",
            "  compatible  otherwise"
        ),
        Category::StrictEnumAppend => concat!(
            "An enum value or an enum-set flag appended to an enum or an enum set\n",
            "unless it is declared `open` on both sides: an append made in the\n",
            "change that adds or removes `open` is one too. A reader built from a\n",
            "strict declaration refuses a value or a flag it does not name: the\n",
            "`verify` of podbuf does, and so does the codec of every encoding that\n",
            "checks the declaration, so the append is breaking whatever encodings\n",
            "the comparison is judged for. To let readers accept values a later\n",
            "version adds, declare an open enum or an open enum set (the `open`\n",
            "keyword) before the first release that readers depend on: an append\n",
            "to a declaration that was already open and stays open is compatible.\n",
            "For a compared declaration, the line is reported once at\n",
            "`<package>/<decl>`, with the appended names. With per-side remote\n",
            "contexts, a surviving old consumer use reports the line at its\n",
            "consumer path, once per path and remote declaration, with\n",
            "`<remote declaration>: <names>` values before and after, also when the\n",
            "new side reorders the old members (ADR-0031 decision 13). A side\n",
            "without remote context draws no remote strict-append line. A strict\n",
            "append draws no width line.\n",
            "  breaking    always, for every encoding\n",
            "  note        for a compared declaration, a value or flag that is\n",
            "              not an append (an insert below the highest number, or a\n",
            "              reused number) is decl_added, breaking, instead"
        ),
        Category::EnumOpened => concat!(
            "An enum or an enum set that gained the `open` keyword. A reader built\n",
            "from the old declaration already refuses nothing that the new one\n",
            "names, and a reader built from the new declaration accepts any\n",
            "integer, so the keyword alone makes no producer or reader of either\n",
            "side refused by the other. A value or flag appended in the same change\n",
            "has its own `strict_enum_append` line, breaking. The path is the\n",
            "declaration's; there is no detail. A remote declaration reached\n",
            "through a changed import pin draws no line for this.\n",
            "  compatible  always"
        ),
        Category::EnumClosed => concat!(
            "An enum or an enum set that lost the `open` keyword. A reader built\n",
            "from the new declaration refuses a value that a producer of the old\n",
            "declaration may still send, because the old declaration accepted any\n",
            "integer. For a compared declaration, the path is the declaration's\n",
            "and there is no detail. With per-side remote contexts, a surviving\n",
            "old consumer use of a remote declaration reports the line at its\n",
            "consumer path, once per path and remote declaration, with\n",
            "`<remote declaration>: open` before and `<remote declaration>: strict`\n",
            "after (ADR-0031 decision 13). A side without remote context draws no\n",
            "remote line.\n",
            "  breaking    always"
        ),
        Category::FlatbuffersWidthChange => concat!(
            "An enum-set flag appended, compatible under the\n",
            "generic rule, after which the FlatBuffers integer of the\n",
            "enum set is a different integer. FlatBuffers stores an enum set as the\n",
            "unsigned scalar of its width, the narrowest that holds its highest\n",
            "bit: a flag at bit 8 widens a `u8` (`ubyte`) to a `u16` (`ushort`),\n",
            "a flag at bit 16 a `u16` to a `u32` (`uint`), and a flag at bit 32 a\n",
            "`u32` to a `u64` (`ulong`). Every enum is stored as fixed `int` whatever\n",
            "its values, so an appended enum value keeps the integer; a union's\n",
            "type field is always `ubyte`. The line is reported once per\n",
            "declaration and carries the old and the new integer. An append that\n",
            "keeps the integer draws no such line.\n",
            "Only per-side context entry points report a remote declaration reached\n",
            "by a surviving old consumer use once per consumer path and remote\n",
            "declaration, at the consumer path with `<remote declaration>: <integer>`\n",
            "values; a side without remote context draws no such line. A strict\n",
            "append (`strict_enum_append`) draws no width line at either path.\n",
            "  breaking    with `--encoding flatbuffers`: every table field and\n",
            "              vector element of the type changes its scalar, so a\n",
            "              reader of the new schema rejects or misreads an old\n",
            "              buffer and a reader of the old schema drops the flag\n",
            "  compatible  otherwise; listed under the heading \"breaking under\n",
            "              flatbuffers\", so that a workspace that builds\n",
            "              FlatBuffers sees it"
        ),
        Category::Proto3WidthChange => concat!(
            "An enum-set flag appended, compatible under the generic rule, after\n",
            "which the proto3 scalar of the enum set is a different scalar. proto3\n",
            "has no 8-bit or 16-bit integer, so an enum set of width `u8`, `u16`\n",
            "or `u32` is a `uint32` field and one of width `u64` is a `uint64`\n",
            "field: a flag at bit 32 above a highest bit of 31 or below widens\n",
            "`uint32` to `uint64`, and a flag at bit 8 or 16 keeps `uint32`. Every\n",
            "enum is a proto3 `enum`, an `int32`, and the proto3 backend refuses a\n",
            "value outside `int32`, so an appended enum value never changes it.\n",
            "The line is reported once per declaration and carries the old and the\n",
            "new scalar. An append that keeps the scalar draws no such line.\n",
            "Only per-side context entry points report a remote declaration reached\n",
            "by a surviving old consumer use once per consumer path and remote\n",
            "declaration, at the consumer path with `<remote declaration>: <scalar>`\n",
            "values; a side without remote context draws no such line. A strict\n",
            "append (`strict_enum_append`) draws no width line at either path.\n",
            "  breaking    with `--encoding proto3`: a reader of the old schema\n",
            "              refuses the value (the generated Rust codec) or truncates\n",
            "              it to 32 bits and drops the flag\n",
            "  compatible  otherwise; listed under the heading \"breaking under\n",
            "              proto3\", so that a workspace that builds proto3 sees it"
        ),
    }
}

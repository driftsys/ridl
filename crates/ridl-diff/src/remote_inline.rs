//! Changes of remote declarations attributed to published consumer uses
//! (ADR-0031 decision 13).
//!
//! A contract clause uses the constants and the enums that it names.
//! Each remote declaration that a surviving old use reaches is compared by the
//! rules of a local declaration, and each breaking change is reported at the
//! consumer path, once per path, remote declaration, member and category. A
//! catalog history comparison also asks for the compatible changes that do not
//! compose with later ones, and for `podbuf_width_change`.
//! Documentation and visibility draw no line.
//! Beside those, reports `podbuf_remote_inline_growth`,
//! `flatbuffers_width_change` and `proto3_width_change`, once per path and
//! remote declaration. A strict append draws no width line. Scalar constraint
//! changes are attributed to consumer interaction paths with consumer
//! direction. A changed scalar backing or resolved wire width reports a
//! breaking `width_changed` row at the consumer path, including send-only uses.
//! An interaction of an interface or inline service that is paired with one of
//! another name or package is reported at the new side's path.
//! Local declarations use the local rules;
//! missing per-side remote context supplies no remote comparison.

use std::collections::{BTreeMap, BTreeSet};

use ridl_ir::{
    projection::{
        flatbuffers::{self, Packages},
        podbuf, proto3,
    },
    v2,
};

use crate::{
    Category, Change, ContextIssue, ContextIssueReason, ContextSide, Verdict, category_word,
};

pub(crate) fn compare(
    old_holders: &[&v2::Package],
    new_holders: &[&v2::Package],
    old: &[&v2::Package],
    new: &[&v2::Package],
    encodings: &[&str],
    include_non_composing: bool,
) -> (Vec<Change>, Vec<ContextIssue>) {
    let mut pass = Pass {
        old,
        new,
        locals: BTreeSet::new(),
        require_new: true,
        changes: BTreeMap::new(),
        decl_changes: BTreeMap::new(),
        directions: Default::default(),
        issues: BTreeSet::new(),
        flatbuffers: encodings.contains(&"flatbuffers"),
        proto3: encodings.contains(&"proto3"),
        widths_only: false,
        include_non_composing,
        verdict: if encodings.contains(&"podbuf") {
            Verdict::Breaking
        } else {
            Verdict::Compatible
        },
    };
    let matching = crate::walk::Matching::new(old_holders, new_holders);
    let mut new_uses: BTreeMap<String, Vec<v2::FieldType>> = BTreeMap::new();
    walk_holders(new_holders, None, |_, ty, path, _, _| {
        new_uses
            .entry(path.to_string())
            .or_default()
            .push(ty.clone());
    });
    for (side, holders) in [
        (ContextSide::Old, old_holders),
        (ContextSide::New, new_holders),
    ] {
        pass.locals = holders.iter().map(|p| p.name.as_str()).collect();
        // An old use is read at the path that carries it on the new side.
        let renamed = (side == ContextSide::Old).then_some((&matching, new_holders));
        walk_holders(holders, renamed, |home, ty, path, fixed, survives| {
            pass.require_new =
                survives && new_uses.get(path).is_some_and(|types| types.contains(ty));
            pass.visit(home, ty, path, fixed, side, &mut BTreeSet::new());
        });
    }
    (
        pass.changes
            .into_values()
            .chain(pass.decl_changes.into_values())
            .chain(constraint_changes(
                &matching,
                old_holders,
                new_holders,
                old,
                new,
            ))
            .collect(),
        pass.issues.into_iter().collect(),
    )
}

/// Visits each holder of a type with its consumer path. With `renamed`, the
/// matching and the new side of the comparison, an interaction's path carries
/// the package and name of the paired shape, as `constraint_changes` does. The
/// last argument of `visit` is false for a shape that has no paired shape.
fn walk_holders<'a>(
    holders: &[&'a v2::Package],
    renamed: Option<(&crate::walk::Matching<'a>, &[&'a v2::Package])>,
    mut visit: impl FnMut(&v2::Package, &v2::FieldType, &str, bool, bool),
) {
    for &home in holders {
        for decl in &home.decls {
            if let Some(v2::decl::Kind::StructDef(def)) = &decl.kind {
                for slot in &def.members {
                    if let Some(v2::struct_member::Member::Field(field)) = &slot.member
                        && let Some(ty) = &field.r#type
                    {
                        visit(
                            home,
                            ty,
                            &format!("{}/{}/{}", home.name, decl.name, field.name),
                            true,
                            true,
                        );
                    }
                }
            }
            if let Some(v2::decl::Kind::UnionDef(def)) = &decl.kind {
                for arm in &def.arms {
                    let ty = v2::FieldType {
                        optional: false,
                        kind: Some(v2::field_type::Kind::Named(arm.type_ref.clone())),
                    };
                    visit(
                        home,
                        &ty,
                        &format!("{}/{}/{}", home.name, decl.name, arm.name),
                        false,
                        true,
                    );
                }
            }
        }
        let pairs = renamed.map(|(matching, new_holders)| {
            matching.pairs_for(
                home,
                new_holders.iter().copied().find(|p| p.name == home.name),
            )
        });
        for shape in home.shapes() {
            let pair = pairs
                .as_ref()
                .map(|pairs| pairs.get(&(shape.is_inline(), shape.name)));
            let survives = !matches!(pair, Some(None));
            let (package, name) = match pair.flatten() {
                Some((new_home, new_shape)) => (new_home.name.as_str(), new_shape.name),
                None => (home.name.as_str(), shape.name),
            };
            for interaction in &shape.interface.interactions {
                let mut roots = crate::walk::interaction_payloads(interaction);
                let params = match &interaction.kind {
                    Some(v2::decl::Kind::CommandDef(def)) => &def.params[..],
                    Some(v2::decl::Kind::QueryDef(def)) => &def.params[..],
                    _ => &[],
                };
                // Streams are excluded from request heads. Visit their elements
                // only for per-declaration checks (the local comparison and the
                // integer widths), not for inline growth, at the interaction's
                // consumer path.
                roots.extend(params.iter().filter_map(|param| {
                    param
                        .r#type
                        .as_ref()
                        .filter(|ty| matches!(ty.kind, Some(v2::field_type::Kind::Stream(_))))
                        .cloned()
                }));
                let payload = match &interaction.kind {
                    Some(v2::decl::Kind::SignalDef(def)) => Some(&def.payload),
                    Some(v2::decl::Kind::EventDef(def)) => Some(&def.payload),
                    _ => None,
                };
                if let Some(reference) = payload {
                    roots.push(v2::FieldType {
                        optional: false,
                        kind: Some(v2::field_type::Kind::Named(reference.clone())),
                    });
                }
                // A clause reads the constants and the enums it names, so they are
                // judged as a used type is. The names are known with a tree only.
                roots.extend(
                    crate::classify::contracts(interaction)
                        .unwrap_or_default()
                        .iter()
                        .filter_map(|clause| clause.tree.as_ref())
                        .flat_map(v2::ContractExpr::nodes)
                        .filter(|node| !node.canonical.is_empty())
                        .map(|node| v2::FieldType {
                            optional: false,
                            kind: Some(v2::field_type::Kind::Named(node.canonical.clone())),
                        }),
                );
                for ty in roots {
                    // Exact arrays at the root have no head. Inside a
                    // head or descriptor element, they fix element offsets.
                    let mut root = &ty;
                    while let Some(v2::field_type::Kind::Array(array)) = &root.kind
                        && array.min == array.max
                        && let Some(element) = &array.element
                    {
                        root = element;
                    }
                    visit(
                        home,
                        root,
                        &format!("{package}/{name}/{}", interaction.name),
                        false,
                        survives,
                    );
                }
            }
        }
    }
}

struct Pass<'a> {
    old: &'a [&'a v2::Package],
    new: &'a [&'a v2::Package],
    locals: BTreeSet<&'a str>,
    require_new: bool,
    changes: BTreeMap<(String, String), Change>,
    /// The per-declaration lines, keyed by consumer path, remote declaration,
    /// member (empty for the declaration itself) and category.
    decl_changes: BTreeMap<(String, String, String, &'static str), Change>,
    directions: crate::direction::DirectionCache,
    issues: BTreeSet<ContextIssue>,
    verdict: Verdict,
    flatbuffers: bool,
    proto3: bool,
    widths_only: bool,
    include_non_composing: bool,
}

impl Pass<'_> {
    fn visit(
        &mut self,
        home: &v2::Package,
        ty: &v2::FieldType,
        path: &str,
        fixed: bool,
        side: ContextSide,
        active: &mut BTreeSet<String>,
    ) {
        use v2::field_type::Kind;
        match &ty.kind {
            Some(Kind::Named(reference)) => {
                let scope = match side {
                    ContextSide::Old => self.old,
                    ContextSide::New => self.new,
                };
                let Some(root) = scope.first() else {
                    return;
                };
                let packages = Packages {
                    package: root,
                    others: &scope[1..],
                };
                // Bare names belong to the declaration's source-side home.
                let source_home = scope
                    .iter()
                    .copied()
                    .find(|p| p.name == home.name)
                    .unwrap_or(home);
                let identity = if reference.contains('.') {
                    reference.clone()
                } else {
                    format!("{}.{}", home.name, reference)
                };
                let Some((decl, declaring)) = packages.resolve(source_home, reference) else {
                    let owner = reference
                        .rsplit_once('.')
                        .map_or(home.name.as_str(), |(p, _)| p);
                    if !self.locals.contains(owner) {
                        self.issues.insert(ContextIssue {
                            path: path.to_string(),
                            declaration: identity,
                            side,
                            reason: ContextIssueReason::Missing,
                        });
                    }
                    return;
                };
                // Local declarations are visited at their own nearest field paths.
                if self.locals.contains(declaring.name.as_str()) {
                    return;
                }
                if !active.insert(identity.clone()) {
                    return;
                }
                if side == ContextSide::Old && self.require_new {
                    self.declaration(declaring, decl, path, &identity);
                }
                if fixed && side == ContextSide::Old && !self.widths_only {
                    let old_size = self.head_size(
                        self.old,
                        declaring,
                        decl,
                        path,
                        ContextSide::Old,
                        &identity,
                    );
                    let new_decl = self
                        .new
                        .iter()
                        .copied()
                        .find(|p| p.name == declaring.name)
                        .and_then(|p| p.decls.iter().find(|d| d.name == decl.name).map(|d| (p, d)));
                    let new_size = match new_decl {
                        // A changed consumer use needs only its own new type.
                        _ if !self.require_new => None,
                        Some((_, d))
                            if matches!(decl.kind, Some(v2::decl::Kind::StructDef(_)))
                                && !matches!(d.kind, Some(v2::decl::Kind::StructDef(_))) =>
                        {
                            self.issues.insert(ContextIssue {
                                path: path.to_string(),
                                declaration: identity.clone(),
                                side: ContextSide::New,
                                reason: ContextIssueReason::KindChanged,
                            });
                            None
                        }
                        Some((p, d)) => {
                            self.head_size(self.new, p, d, path, ContextSide::New, &identity)
                        }
                        None => {
                            self.issues.insert(ContextIssue {
                                path: path.to_string(),
                                declaration: identity.clone(),
                                side: ContextSide::New,
                                reason: ContextIssueReason::Missing,
                            });
                            None
                        }
                    };
                    if let (Some(before), Some(after)) = (old_size, new_size)
                        && after > before
                    {
                        self.changes.insert(
                            (path.to_string(), identity.clone()),
                            Change {
                                old_ordinal: None,
                                old_was_tombstone: false,
                                pattern_sides: (false, false),
                                path: path.to_string(),
                                category: Category::PodbufRemoteInlineGrowth,
                                verdict: self.verdict,
                                before: Some(format!("{identity}: {before}")),
                                after: Some(format!("{identity}: {after}")),
                            },
                        );
                    }
                }
                match &decl.kind {
                    Some(v2::decl::Kind::StructDef(def)) => {
                        for member in &def.members {
                            if let Some(v2::struct_member::Member::Field(field)) = &member.member
                                && let Some(ty) = &field.r#type
                            {
                                self.visit(declaring, ty, path, true, side, active);
                            }
                        }
                    }
                    Some(v2::decl::Kind::UnionDef(def)) => {
                        for arm in &def.arms {
                            let ty = v2::FieldType {
                                optional: false,
                                kind: Some(Kind::Named(arm.type_ref.clone())),
                            };
                            self.visit(declaring, &ty, path, false, side, active);
                        }
                    }
                    _ => {}
                }
                active.remove(&identity);
            }
            Some(Kind::Tuple(tuple)) => {
                for field in &tuple.fields {
                    if let Some(ty) = &field.r#type {
                        self.visit(home, ty, path, true, side, active);
                    }
                }
            }
            Some(Kind::Array(array)) => {
                if let Some(ty) = &array.element {
                    self.visit(home, ty, path, array.min == array.max, side, active);
                }
            }
            Some(Kind::Map(map)) => {
                for ty in [&map.key, &map.value].into_iter().flatten() {
                    self.visit(home, ty, path, false, side, active);
                }
            }
            Some(Kind::Stream(stream)) => {
                if let Some(v2::stream_type::Element::Named(reference)) = &stream.element {
                    let ty = v2::FieldType {
                        optional: false,
                        kind: Some(Kind::Named(reference.clone())),
                    };
                    // Neither an element nor its nested members participates in
                    // the podbuf growth rule for a stream.
                    let widths_only = self.widths_only;
                    self.widths_only = true;
                    self.visit(home, &ty, path, false, side, active);
                    self.widths_only = widths_only;
                }
            }
            _ => {}
        }
    }

    /// The lines of one remote declaration at one consumer path: the breaking
    /// changes of the local comparison, then the integer width lines.
    fn declaration(
        &mut self,
        declaring: &v2::Package,
        decl: &v2::Decl,
        path: &str,
        identity: &str,
    ) {
        use crate::walk::int_width_name;
        use v2::decl::Kind;

        let Some((new_home, new_decl)) = self
            .new
            .iter()
            .copied()
            .find(|p| p.name == declaring.name)
            .and_then(|p| p.decls.iter().find(|d| d.name == decl.name).map(|d| (p, d)))
        else {
            return;
        };
        if self.local_rules(declaring, new_home, decl, new_decl, path, identity) {
            // A strict append draws no width line.
            return;
        }
        // `ridl diff` judges a remote podbuf width only where it is held inline
        // (ADR-0031 decision 10). The history needs each width.
        if self.include_non_composing
            && let Some((before, after)) = crate::walk::podbuf_integers(decl, new_decl)
        {
            self.insert(
                path,
                identity,
                "",
                Category::PodbufWidthChange,
                self.verdict,
                (
                    Some(format!("{identity}: {before}")),
                    Some(format!("{identity}: {after}")),
                ),
            );
        }
        let facts = match (&decl.kind, &new_decl.kind) {
            (Some(Kind::EnumSetDef(old)), Some(Kind::EnumSetDef(new))) => vec![
                (
                    Category::FlatbuffersWidthChange,
                    int_width_name(flatbuffers::enum_set_integer(old) as i32),
                    int_width_name(flatbuffers::enum_set_integer(new) as i32),
                    self.flatbuffers,
                ),
                (
                    Category::Proto3WidthChange,
                    proto3::enum_set_scalar(old.width).as_str(),
                    proto3::enum_set_scalar(new.width).as_str(),
                    self.proto3,
                ),
            ],
            _ => return,
        };
        for (category, before, after, breaking) in facts {
            if before == after {
                continue;
            }
            let verdict = if breaking {
                Verdict::Breaking
            } else {
                Verdict::Compatible
            };
            self.insert(
                path,
                identity,
                "",
                category,
                verdict,
                (
                    Some(format!("{identity}: {before}")),
                    Some(format!("{identity}: {after}")),
                ),
            );
        }
    }

    /// Compares `decl` with `new_decl` as two local declarations are compared,
    /// each side in its own packages, and keeps the breaking changes and, for
    /// catalog history, non-composing compatible changes. Returns
    /// whether the changes hold a strict enum or enum-set append.
    fn local_rules(
        &mut self,
        old_home: &v2::Package,
        new_home: &v2::Package,
        decl: &v2::Decl,
        new_decl: &v2::Decl,
        path: &str,
        identity: &str,
    ) -> bool {
        use v2::decl::Kind;

        let mut changes = Vec::new();
        crate::walk::diff_decl(&new_home.name, &decl.name, decl, new_decl, &mut changes);
        let mut changes = crate::walk::fold_strict_enum_appends(changes, old_home, new_home);
        crate::classify::drop_derived_layout_changes(
            &mut changes,
            (old_home, self.old),
            (new_home, self.new),
            |_| (false, false),
            true,
        );
        let scalar = matches!(
            (&decl.kind, &new_decl.kind),
            (Some(Kind::TypeDef(_)), Some(Kind::TypeDef(_)))
        );
        let mut appended = false;
        for change in changes {
            let category = change.category;
            appended |= category == Category::StrictEnumAppend;
            // `constraint_changes` owns the width and the constraint of a
            // scalar, with its direction rule. A remote declaration that
            // becomes `internal` fails the consumer's compile already.
            if category == Category::VisibilityChanged
                || (scalar
                    && matches!(
                        category,
                        Category::WidthChanged | Category::ConstraintChanged
                    ))
            {
                continue;
            }
            let verdict = crate::classify::classify_in(
                &change,
                old_home,
                new_home,
                self.new,
                &[],
                &mut self.directions,
            );
            if verdict != Verdict::Breaking
                && !(self.include_non_composing
                    && verdict == Verdict::Compatible
                    && !category.compatible_changes_compose())
            {
                continue;
            }
            let member = change.path.split('/').nth(2).unwrap_or_default();
            let named = |text: &str| Some(format!("{identity}: {text}"));
            let (before, after) = match category {
                Category::DeclAdded => (None, Some(format!("{identity}/{member}"))),
                Category::DeclRemoved => (Some(format!("{identity}/{member}")), None),
                Category::MemberReordered => {
                    let slot = |text: Option<String>| {
                        text.map(|text| format!("{identity}/{member}: {text}"))
                    };
                    (slot(change.before), slot(change.after))
                }
                Category::ConstraintChanged => (named("old body"), named("new body")),
                Category::EnumClosed => (named("open"), named("strict")),
                Category::StrictEnumAppend => {
                    (named(&value_names(decl)), named(&value_names(new_decl)))
                }
                _ => (
                    change.before.and_then(|text| named(&text)),
                    change.after.and_then(|text| named(&text)),
                ),
            };
            self.insert(path, identity, member, category, verdict, (before, after));
        }
        appended
    }

    fn insert(
        &mut self,
        path: &str,
        identity: &str,
        member: &str,
        category: Category,
        verdict: Verdict,
        (before, after): (Option<String>, Option<String>),
    ) {
        self.decl_changes.insert(
            (
                path.to_string(),
                identity.to_string(),
                member.to_string(),
                category_word(category),
            ),
            Change {
                old_ordinal: None,
                old_was_tombstone: false,
                pattern_sides: (false, false),
                path: path.to_string(),
                category,
                verdict,
                before,
                after,
            },
        );
    }

    fn head_size(
        &mut self,
        scope: &[&v2::Package],
        home: &v2::Package,
        decl: &v2::Decl,
        path: &str,
        side: ContextSide,
        identity: &str,
    ) -> Option<u32> {
        let others: Vec<_> = scope
            .iter()
            .copied()
            .filter(|p| p.name != home.name)
            .collect();
        let ty = v2::FieldType {
            optional: false,
            kind: Some(v2::field_type::Kind::Named(decl.name.clone())),
        };
        match podbuf::field_form(
            Packages {
                package: home,
                others: &others,
            },
            &ty,
        ) {
            Ok(form) => Some(podbuf::elem_size(&form)),
            Err(_) => {
                self.issues.insert(ContextIssue {
                    path: path.to_string(),
                    declaration: identity.to_string(),
                    side,
                    reason: ContextIssueReason::Unlayable,
                });
                None
            }
        }
    }
}

/// The value or flag names of an enum or enum set, as a strict append line
/// lists them.
fn value_names(decl: &v2::Decl) -> String {
    let values = match &decl.kind {
        Some(v2::decl::Kind::EnumDef(def)) => &def.values[..],
        Some(v2::decl::Kind::EnumSetDef(def)) => &def.bits[..],
        _ => &[],
    };
    values
        .iter()
        .map(|value| value.name.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}

/// Scalar changes use interaction paths, including uses through local bodies.
/// A remote scalar that no interaction reaches draws no row even when narrowed,
/// while a local unreached scalar change is breaking.
/// Layout reporting retains its separate nearest-field attribution.
fn constraint_changes<'a>(
    matching: &crate::walk::Matching<'a>,
    old_holders: &[&'a v2::Package],
    new_holders: &[&'a v2::Package],
    old: &[&v2::Package],
    new: &[&v2::Package],
) -> Vec<Change> {
    let mut directions = crate::direction::DirectionCache::default();
    let mut changes = BTreeMap::new();
    for home in old_holders {
        let pairs = matching.pairs_for(
            home,
            new_holders.iter().copied().find(|p| p.name == home.name),
        );
        for shape in home.shapes() {
            let Some((new_home, new_shape)) = pairs.get(&(shape.is_inline(), shape.name)) else {
                continue;
            };
            for interaction in &shape.interface.interactions {
                let Some(new_interaction) = new_shape
                    .interface
                    .interactions
                    .iter()
                    .find(|d| d.name == interaction.name)
                else {
                    continue;
                };
                let path = format!(
                    "{}/{}/{}",
                    new_home.name, new_shape.name, new_interaction.name
                );
                let new_roots = crate::direction::roots(new_interaction);
                for (ty, _) in crate::direction::roots(interaction) {
                    if !new_roots.iter().any(|(new, _)| new == &ty) {
                        continue;
                    }
                    for (identity, (declaring, before)) in crate::direction::reached(home, &ty, old)
                    {
                        if old_holders.iter().any(|p| p.name == declaring.name) {
                            continue;
                        }
                        let Some((new_home, after)) =
                            new.iter().find(|p| p.name == declaring.name).and_then(|p| {
                                p.decls
                                    .iter()
                                    .find(|d| d.name == before.name)
                                    .map(|d| (*p, d))
                            })
                        else {
                            continue;
                        };
                        let (Some(v2::decl::Kind::TypeDef(a)), Some(v2::decl::Kind::TypeDef(b))) =
                            (&before.kind, &after.kind)
                        else {
                            continue;
                        };
                        if a.backing != b.backing || a.width != b.width {
                            changes.insert(
                                (path.clone(), identity.clone(), "width_changed"),
                                Change {
                                    old_ordinal: None,
                                    old_was_tombstone: false,
                                    pattern_sides: (false, false),
                                    path: path.clone(),
                                    category: Category::WidthChanged,
                                    verdict: Verdict::Breaking,
                                    before: Some(format!(
                                        "{identity}: {}",
                                        crate::walk::type_repr_str(a)
                                    )),
                                    after: Some(format!(
                                        "{identity}: {}",
                                        crate::walk::type_repr_str(b)
                                    )),
                                },
                            );
                        }
                        if crate::classify::constraints_equal(
                            a.constraint.as_ref(),
                            b.constraint.as_ref(),
                        ) {
                            continue;
                        }
                        let verdict = if crate::classify::narrows(
                            a.constraint.as_ref(),
                            b.constraint.as_ref(),
                        ) {
                            Verdict::Breaking
                        } else {
                            directions.widening_verdict(new_home, new, &identity)
                        };
                        changes.insert(
                            (path.clone(), identity.clone(), "constraint_changed"),
                            Change {
                                old_ordinal: None,
                                old_was_tombstone: false,
                                pattern_sides: (false, false),
                                path: path.clone(),
                                category: Category::ConstraintChanged,
                                verdict,
                                before: Some(format!(
                                    "{identity}: {}",
                                    crate::walk::constraint_str(a.constraint.as_ref())
                                )),
                                after: Some(format!(
                                    "{identity}: {}",
                                    crate::walk::constraint_str(b.constraint.as_ref())
                                )),
                            },
                        );
                    }
                }
            }
        }
    }
    changes.into_values().collect()
}

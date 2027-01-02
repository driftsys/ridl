//! One test per row of the ADR-0008 decision 14 classification table, and both
//! directions of every directional row.
//!
//! Every case runs through [`diff_packages`](crate::diff_packages), not through
//! [`classify`](super::classify) alone, so each test also proves the verdict
//! flows from the walk through the classifier into the report.

use ridl_ir::v2;

use crate::{Category, Change, DiffReport, Verdict, classify::classify, diff_packages};

// --------------------------------------------------------------------------
// Builders.
// --------------------------------------------------------------------------

fn decl(name: &str, ordinal: u32, kind: v2::decl::Kind) -> v2::Decl {
    v2::Decl {
        limit: None,
        name: name.to_string(),
        visibility: v2::Visibility::Public as i32,
        is_error: false,
        doc: String::new(),
        labels: Vec::new(),
        deprecated: None,
        ordinal,
        kind: Some(kind),
        links: Vec::new(),
        see: Vec::new(),
        since: Vec::new(),
    }
}

fn signal(name: &str, ordinal: u32, payload: &str) -> v2::Decl {
    decl(
        name,
        ordinal,
        v2::decl::Kind::SignalDef(v2::SignalDef {
            payload: payload.to_string(),
            declared_init: None,
            init: None,
            timing: Some(range(Some("10000"), Some("100000"))),
            family: ridl_ir::v2::Family::Dispatch as i32,
        }),
    )
}

fn event(name: &str, ordinal: u32, payload: &str) -> v2::Decl {
    decl(
        name,
        ordinal,
        v2::decl::Kind::EventDef(v2::EventDef {
            payload: payload.to_string(),
            timing: Some(range(Some("10000"), Some("100000"))),
            family: ridl_ir::v2::Family::Dispatch as i32,
        }),
    )
}

fn reserved(name: &str, ordinal: u32) -> v2::Decl {
    v2::Decl {
        limit: None,
        name: String::new(),
        visibility: v2::Visibility::Unspecified as i32,
        is_error: false,
        doc: String::new(),
        labels: Vec::new(),
        deprecated: None,
        ordinal,
        kind: Some(v2::decl::Kind::ReservedSlot(v2::Reserved {
            ordinal,
            name: Some(name.to_string()),
            value: None,
        })),
        links: Vec::new(),
        see: Vec::new(),
        since: Vec::new(),
    }
}

fn range(min_us: Option<&str>, max_us: Option<&str>) -> v2::Timing {
    v2::Timing {
        mode: v2::TimingMode::Range as i32,
        min_us: min_us.map(str::to_string),
        max_us: max_us.map(str::to_string),
        default_applied: false,
    }
}

fn strict(period_us: &str) -> v2::Timing {
    v2::Timing {
        mode: v2::TimingMode::StrictPeriodic as i32,
        min_us: Some(period_us.to_string()),
        max_us: Some(period_us.to_string()),
        default_applied: false,
    }
}

fn named(name: &str) -> v2::FieldType {
    v2::FieldType {
        optional: false,
        kind: Some(v2::field_type::Kind::Named(name.to_string())),
    }
}

fn stream(element: &str) -> v2::FieldType {
    v2::FieldType {
        optional: false,
        kind: Some(v2::field_type::Kind::Stream(v2::StreamType {
            element: Some(v2::stream_type::Element::Named(element.to_string())),
        })),
    }
}

fn param(name: &str, r#type: v2::FieldType) -> v2::Param {
    v2::Param {
        name: name.to_string(),
        r#type: Some(r#type),
        doc: String::new(),
        links: Vec::new(),
        see: Vec::new(),
        since: Vec::new(),
    }
}

fn clause(kind: v2::ContractKind, source: &str) -> v2::Contract {
    v2::Contract {
        kind: kind as i32,
        source: source.to_string(),
        signal_refs: Vec::new(),
        param_refs: Vec::new(),
        uses_result: false,
        tree: None,
        observer_id: String::new(),
    }
}

fn command(
    name: &str,
    ordinal: u32,
    params: Vec<v2::Param>,
    contracts: Vec<v2::Contract>,
) -> v2::Decl {
    decl(
        name,
        ordinal,
        v2::decl::Kind::CommandDef(v2::CommandDef {
            params,
            contracts,
            timing: None,
            family: ridl_ir::v2::Family::Dispatch as i32,
            shape: ridl_ir::v2::Shape::None as i32,
        }),
    )
}

fn query(
    name: &str,
    ordinal: u32,
    params: Vec<v2::Param>,
    return_type: v2::ReturnType,
    contracts: Vec<v2::Contract>,
) -> v2::Decl {
    decl(
        name,
        ordinal,
        v2::decl::Kind::QueryDef(v2::QueryDef {
            params,
            return_type: Some(return_type),
            contracts,
            timing: None,
            family: ridl_ir::v2::Family::Dispatch as i32,
        }),
    )
}

fn value_return(name: &str) -> v2::ReturnType {
    v2::ReturnType {
        kind: Some(v2::return_type::Kind::Value(named(name))),
    }
}

fn fallible_return(ok: &str, err: &str) -> v2::ReturnType {
    v2::ReturnType {
        kind: Some(v2::return_type::Kind::Fallible(v2::FallibleType {
            ok: ok.to_string(),
            err: err.to_string(),
        })),
    }
}

fn interface(name: &str, interactions: Vec<v2::Decl>) -> v2::Interface {
    v2::Interface {
        name: name.to_string(),
        visibility: v2::Visibility::Public as i32,
        doc: String::new(),
        labels: Vec::new(),
        deprecated: None,
        interactions,
        number: 0,
        provisional: false,
        links: Vec::new(),
        see: Vec::new(),
        since: Vec::new(),
    }
}

/// A package holding one interface named `I`.
fn pkg(interactions: Vec<v2::Decl>) -> v2::Package {
    v2::Package {
        name: "veh.cluster".to_string(),
        decls: Vec::new(),
        interfaces: vec![interface("I", interactions)],
        services: Vec::new(),
        retired: Vec::new(),
        unit: String::new(),
    }
}

/// A package holding one declaration and no interfaces.
fn decl_pkg(decls: Vec<v2::Decl>) -> v2::Package {
    v2::Package {
        name: "veh.cluster".to_string(),
        decls,
        interfaces: Vec::new(),
        services: Vec::new(),
        retired: Vec::new(),
        unit: String::new(),
    }
}

fn scalar(name: &str, constraint: v2::Constraint, width: v2::IntWidth) -> v2::Decl {
    decl(
        name,
        0,
        v2::decl::Kind::TypeDef(v2::TypeDef {
            backing: Some(v2::Backing {
                kind: Some(v2::backing::Kind::Primitive(
                    v2::PrimitiveType::Integer as i32,
                )),
            }),
            constraint: Some(constraint),
            declared_init: None,
            init: None,
            width: Some(v2::type_def::Width::IntWidth(width as i32)),
        }),
    )
}

/// The same scalar with no constraint block at all. `None` and an
/// all-facets-unset `Some` are different states to the classifier: only `None`
/// says the value was never bounded.
fn unconstrained(name: &str, width: v2::IntWidth) -> v2::Decl {
    let mut decl = scalar(name, bounds(None, None), width);
    let Some(v2::decl::Kind::TypeDef(def)) = &mut decl.kind else {
        unreachable!("scalar builds a TypeDef")
    };
    def.constraint = None;
    decl
}

/// The same scalar carrying a declared init value. A named type's init is a
/// separate emission site from a signal's, in `diff_type_def`.
fn scalar_with_init(name: &str, width: v2::IntWidth, init: &str) -> v2::Decl {
    let mut decl = scalar(name, bounds(Some("0.0"), Some("250.0")), width);
    let Some(v2::decl::Kind::TypeDef(def)) = &mut decl.kind else {
        unreachable!("scalar builds a TypeDef")
    };
    def.declared_init = Some(init.to_string());
    decl
}

/// An all-facets-unset constraint, so each test states only the facet it moves.
fn bounds(min: Option<&str>, max: Option<&str>) -> v2::Constraint {
    v2::Constraint {
        min: min.map(str::to_string),
        max: max.map(str::to_string),
        step: None,
        len_min: None,
        len_max: None,
        ..Default::default()
    }
}

fn enum_value(name: &str, value: i64) -> v2::EnumValue {
    v2::EnumValue {
        name: name.to_string(),
        value,
        doc: String::new(),
        links: Vec::new(),
        see: Vec::new(),
        since: Vec::new(),
    }
}

fn enum_decl(name: &str, values: Vec<v2::EnumValue>, reserved: Vec<i64>) -> v2::Decl {
    decl(
        name,
        0,
        v2::decl::Kind::EnumDef(v2::EnumDef {
            values,
            reserved: reserved
                .into_iter()
                .map(|value| v2::Reserved {
                    ordinal: 0,
                    name: None,
                    value: Some(value),
                })
                .collect(),
            open: false,
        }),
    )
}

fn union_arm(name: &str, ordinal: u32, type_ref: &str) -> v2::UnionArm {
    v2::UnionArm {
        name: name.to_string(),
        ordinal,
        type_ref: type_ref.to_string(),
        doc: String::new(),
        links: Vec::new(),
        see: Vec::new(),
        since: Vec::new(),
    }
}

fn union_decl(name: &str, arms: Vec<v2::UnionArm>, is_result: bool) -> v2::Decl {
    decl(
        name,
        0,
        v2::decl::Kind::UnionDef(v2::UnionDef {
            arms,
            is_result,
            reserved: Vec::new(),
        }),
    )
}

/// A union whose body also holds `reserved` tombstones at the given ordinals.
fn union_with_reserved(name: &str, arms: Vec<v2::UnionArm>, reserved: Vec<u32>) -> v2::Decl {
    let mut decl = union_decl(name, arms, false);
    let Some(v2::decl::Kind::UnionDef(def)) = &mut decl.kind else {
        unreachable!("union_decl builds a UnionDef")
    };
    def.reserved = reserved
        .into_iter()
        .map(|ordinal| v2::Reserved {
            ordinal,
            name: None,
            value: None,
        })
        .collect();
    decl
}

fn field(name: &str, ordinal: u32, type_ref: &str) -> v2::StructMember {
    v2::StructMember {
        member: Some(v2::struct_member::Member::Field(Box::new(v2::Field {
            name: name.to_string(),
            ordinal,
            r#type: Some(named(type_ref)),
            declared_init: None,
            init: None,
            doc: String::new(),
            labels: Vec::new(),
            deprecated: None,
            links: Vec::new(),
            see: Vec::new(),
            since: Vec::new(),
        }))),
    }
}

/// A `reserved` tombstone in a struct body, holding its ordinal slot.
fn reserved_field(ordinal: u32) -> v2::StructMember {
    v2::StructMember {
        member: Some(v2::struct_member::Member::Reserved(v2::Reserved {
            ordinal,
            name: None,
            value: None,
        })),
    }
}

fn struct_decl(name: &str, members: Vec<v2::StructMember>) -> v2::Decl {
    decl(
        name,
        0,
        v2::decl::Kind::StructDef(v2::StructDef {
            members,
            fixed_layout: false,
        }),
    )
}

// --------------------------------------------------------------------------
// Assertions.
// --------------------------------------------------------------------------

/// The one change of `category` in the report, failing loudly when the walk
/// produced none or several — a rule row is only tested when the case it
/// describes is the case that reached the classifier.
#[track_caller]
fn row(report: &DiffReport, category: Category) -> &Change {
    let matching: Vec<&Change> = report
        .changes
        .iter()
        .filter(|change| change.category == category)
        .collect();
    assert_eq!(
        matching.len(),
        1,
        "expected exactly one {category:?}, got {:?}",
        report.changes
    );
    matching[0]
}

#[track_caller]
fn assert_row(old: &v2::Package, new: &v2::Package, category: Category, verdict: Verdict) {
    let report = diff_packages(old, new);
    let change = row(&report, category);
    assert_eq!(
        change.verdict, verdict,
        "{category:?} on {} classified {:?}, expected {verdict:?}",
        change.path, change.verdict
    );
}

// ==========================================================================
// Ordinals and wire identity.
// ==========================================================================

#[test]
fn an_interaction_appended_at_the_end_is_compatible() {
    let old = pkg(vec![signal("a", 1, "T")]);
    let new = pkg(vec![signal("a", 1, "T"), event("b", 2, "U")]);
    assert_row(
        &old,
        &new,
        Category::InteractionAppended,
        Verdict::Compatible,
    );
}

#[test]
fn an_interaction_inserted_before_the_end_is_breaking() {
    let old = pkg(vec![signal("a", 1, "T"), signal("c", 2, "T")]);
    let new = pkg(vec![
        signal("a", 1, "T"),
        signal("b", 2, "T"),
        signal("c", 3, "T"),
    ]);
    assert_row(&old, &new, Category::InteractionInserted, Verdict::Breaking);
}

#[test]
fn a_reordered_interaction_is_breaking() {
    let old = pkg(vec![signal("a", 1, "T"), signal("b", 2, "T")]);
    let new = pkg(vec![signal("b", 1, "T"), signal("a", 2, "T")]);
    let report = diff_packages(&old, &new);
    assert_eq!(report.verdict, Verdict::Breaking);
    assert!(
        report
            .changes
            .iter()
            .all(|change| change.category == Category::InteractionReordered
                && change.verdict == Verdict::Breaking),
        "a swap reorders both interactions, got {:?}",
        report.changes
    );
}

#[test]
fn an_interaction_removed_without_a_tombstone_is_breaking() {
    let old = pkg(vec![signal("a", 1, "T"), signal("b", 2, "T")]);
    let new = pkg(vec![signal("a", 1, "T")]);
    assert_row(&old, &new, Category::InteractionRemoved, Verdict::Breaking);
}

#[test]
fn an_interaction_retired_into_its_own_slot_is_compatible() {
    let old = pkg(vec![signal("a", 1, "T"), signal("b", 2, "T")]);
    let new = pkg(vec![signal("a", 1, "T"), reserved("b", 2)]);
    assert_row(
        &old,
        &new,
        Category::InteractionRetired,
        Verdict::Compatible,
    );
}

#[test]
fn redeclaring_under_a_reserved_name_is_breaking() {
    let old = pkg(vec![signal("a", 1, "T"), reserved("b", 2)]);
    let new = pkg(vec![signal("a", 1, "T"), signal("b", 2, "T")]);
    assert_row(
        &old,
        &new,
        Category::ReservedNameRedeclared,
        Verdict::Breaking,
    );
}

/// The carried finding from the task-16 review. `b` is removed with no
/// tombstone and `c` takes the ordinal it vacated. The walk labels `c`
/// `InteractionAppended` — it does sit after every surviving slot — but the
/// ordinal is a reused wire identity, which ADR-0008 decision 14 lists first
/// among breaking changes. The classifier must reach that verdict on the
/// appended change's own merits, not borrow it from the removal.
#[test]
fn an_ordinal_freed_by_an_untombstoned_removal_and_reused_is_breaking() {
    let old = pkg(vec![signal("a", 1, "T"), signal("b", 2, "T")]);
    let new = pkg(vec![signal("a", 1, "T"), signal("c", 2, "T")]);

    let report = diff_packages(&old, &new);
    let appended = row(&report, Category::InteractionAppended);
    assert_eq!(
        appended.path, "veh.cluster/I/c",
        "the reused slot is c's, got {:?}",
        report.changes
    );
    assert_eq!(
        appended.verdict,
        Verdict::Breaking,
        "reusing b's freed ordinal 2 is breaking on its own merits, got {:?}",
        report.changes
    );
    // The removal is independently breaking; the point of the test is that the
    // appended row does not depend on it.
    assert_eq!(
        row(&report, Category::InteractionRemoved).verdict,
        Verdict::Breaking
    );
}

// ==========================================================================
// Interaction kind, payload, params, return.
// ==========================================================================

#[test]
fn an_interaction_kind_change_from_signal_to_event_is_breaking() {
    let old = pkg(vec![signal("a", 1, "T")]);
    let new = pkg(vec![event("a", 1, "T")]);
    assert_row(&old, &new, Category::KindChanged, Verdict::Breaking);
}

#[test]
fn an_interaction_kind_change_from_event_to_signal_is_breaking() {
    let old = pkg(vec![event("a", 1, "T")]);
    let new = pkg(vec![signal("a", 1, "T")]);
    assert_row(&old, &new, Category::KindChanged, Verdict::Breaking);
}

#[test]
fn a_payload_type_change_is_breaking() {
    let old = pkg(vec![signal("a", 1, "T")]);
    let new = pkg(vec![signal("a", 1, "U")]);
    assert_row(&old, &new, Category::PayloadChanged, Verdict::Breaking);
}

#[test]
fn a_parameter_type_change_is_breaking() {
    let old = pkg(vec![command("c", 1, vec![param("p", named("T"))], vec![])]);
    let new = pkg(vec![command("c", 1, vec![param("p", named("U"))], vec![])]);
    assert_row(&old, &new, Category::ParamsChanged, Verdict::Breaking);
}

#[test]
fn a_return_type_change_is_breaking() {
    let old = pkg(vec![query("q", 1, vec![], value_return("T"), vec![])]);
    let new = pkg(vec![query("q", 1, vec![], value_return("U"), vec![])]);
    assert_row(&old, &new, Category::ReturnChanged, Verdict::Breaking);
}

#[test]
fn a_stream_added_on_a_parameter_is_breaking() {
    let old = pkg(vec![command("c", 1, vec![param("p", named("T"))], vec![])]);
    let new = pkg(vec![command("c", 1, vec![param("p", stream("T"))], vec![])]);
    assert_row(&old, &new, Category::ParamsChanged, Verdict::Breaking);
}

#[test]
fn a_stream_removed_from_a_return_is_breaking() {
    let streamed = v2::ReturnType {
        kind: Some(v2::return_type::Kind::Value(stream("T"))),
    };
    let old = pkg(vec![query("q", 1, vec![], streamed, vec![])]);
    let new = pkg(vec![query("q", 1, vec![], value_return("T"), vec![])]);
    assert_row(&old, &new, Category::ReturnChanged, Verdict::Breaking);
}

// ==========================================================================
// Wire width.
// ==========================================================================

#[test]
fn an_int_width_flip_is_breaking() {
    let old = decl_pkg(vec![scalar(
        "S",
        bounds(Some("0"), Some("250")),
        v2::IntWidth::U8,
    )]);
    let new = decl_pkg(vec![scalar(
        "S",
        bounds(Some("0"), Some("300")),
        v2::IntWidth::U16,
    )]);
    assert_row(&old, &new, Category::WidthChanged, Verdict::Breaking);
}

/// The same 64-bit footprint, a different signedness: still a wire-width flip.
#[test]
fn uint64_versus_int64_is_breaking() {
    let constraint = bounds(Some("0"), Some("1000"));
    let old = decl_pkg(vec![scalar("S", constraint.clone(), v2::IntWidth::U64)]);
    let new = decl_pkg(vec![scalar("S", constraint, v2::IntWidth::I64)]);
    assert_row(&old, &new, Category::WidthChanged, Verdict::Breaking);
}

// ==========================================================================
// Constraints — narrowed versus widened.
// ==========================================================================

/// Both sides keep the same declared width, so the case isolates the
/// constraint row from the width row.
fn constraint_case(
    old_bounds: v2::Constraint,
    new_bounds: v2::Constraint,
) -> (v2::Package, v2::Package) {
    let mut old = pkg(vec![command(
        "send",
        1,
        vec![param("value", named("S"))],
        vec![],
    )]);
    old.decls = vec![scalar("S", old_bounds, v2::IntWidth::U16)];
    let mut new = old.clone();
    new.decls = vec![scalar("S", new_bounds, v2::IntWidth::U16)];
    (old, new)
}

#[test]
fn a_raised_minimum_is_breaking() {
    let (old, new) = constraint_case(
        bounds(Some("0"), Some("250")),
        bounds(Some("10"), Some("250")),
    );
    assert_row(&old, &new, Category::ConstraintChanged, Verdict::Breaking);
}

#[test]
fn a_lowered_minimum_is_compatible() {
    let (old, new) = constraint_case(
        bounds(Some("10"), Some("250")),
        bounds(Some("0"), Some("250")),
    );
    assert_row(&old, &new, Category::ConstraintChanged, Verdict::Compatible);
}

#[test]
fn a_lowered_maximum_is_breaking() {
    let (old, new) = constraint_case(
        bounds(Some("0"), Some("250")),
        bounds(Some("0"), Some("200")),
    );
    assert_row(&old, &new, Category::ConstraintChanged, Verdict::Breaking);
}

#[test]
fn a_raised_maximum_is_compatible() {
    let (old, new) = constraint_case(
        bounds(Some("0"), Some("200")),
        bounds(Some("0"), Some("250")),
    );
    assert_row(&old, &new, Category::ConstraintChanged, Verdict::Compatible);
}

/// Negative bounds, which the whole suite otherwise never uses even though
/// `Temperature: Cel [-40.0..125.0]` is the first type in the repo's own
/// `appendix_b.typl`. Ordering below zero runs the other half of `cmp_decimal`:
/// magnitudes compare the same way but the result is reversed, and a bound pair
/// that straddles zero is decided by the sign alone.
#[test]
fn negative_bounds_order_by_sign_and_reversed_magnitude() {
    // -40.0 -> -10.0 raises the floor: every value between them was legal.
    let (old, new) = constraint_case(
        bounds(Some("-40.0"), Some("125.0")),
        bounds(Some("-10.0"), Some("125.0")),
    );
    assert_row(&old, &new, Category::ConstraintChanged, Verdict::Breaking);

    // The same pair the other way round only widens.
    let (old, new) = constraint_case(
        bounds(Some("-10.0"), Some("125.0")),
        bounds(Some("-40.0"), Some("125.0")),
    );
    assert_row(&old, &new, Category::ConstraintChanged, Verdict::Compatible);

    // Across zero, where the two bounds carry different signs and the larger
    // magnitude is the smaller number.
    let (old, new) = constraint_case(
        bounds(Some("-40.0"), Some("125.0")),
        bounds(Some("10.0"), Some("125.0")),
    );
    assert_row(&old, &new, Category::ConstraintChanged, Verdict::Breaking);
}

/// The length rule reads both ends. `a_tightened_length_is_breaking` holds
/// `len_min` at 1 and moves only `len_max`, so the raised-floor half is decided
/// by a term of its own.
#[test]
fn a_raised_minimum_length_is_breaking() {
    let length = |min: u64| {
        let mut constraint = bounds(None, None);
        constraint.len_min = Some(min);
        constraint.len_max = Some(20);
        constraint
    };
    let (old, new) = constraint_case(length(5), length(10));
    assert_row(&old, &new, Category::ConstraintChanged, Verdict::Breaking);
}

/// The row `--explain constraint_changed` documents verbatim: "a composite body
/// changed in place is breaking: the walk does not say which member changed
/// inside it".
///
/// A struct field retyped keeps every member name, so the walk reports no
/// addition and no removal and falls through to a bodiless `ConstraintChanged`
/// on the type itself. The classifier then finds a `StructDef` where its
/// constraint rules expect a `TypeDef` and takes the unlisted-is-breaking path.
/// Both halves have to hold: with the walk's emission gone the change vanishes
/// from the report entirely, and with the classifier's fallback relaxed it
/// reports as compatible.
#[test]
fn a_composite_body_changed_in_place_is_breaking() {
    let old = decl_pkg(vec![struct_decl("Frame", vec![field("a", 1, "Speed")])]);
    let new = decl_pkg(vec![struct_decl("Frame", vec![field("a", 1, "Distance")])]);

    let report = diff_packages(&old, &new);
    let change = row(&report, Category::ConstraintChanged);
    assert_eq!(
        change.path, "veh.cluster/Frame",
        "the change is the body's, not a member's, got {:?}",
        report.changes
    );
    assert_eq!(change.verdict, Verdict::Breaking);
    assert_eq!(report.verdict, Verdict::Breaking);
}

/// Exact decimal ordering, not float ordering: `9.5` sits below `10.25`.
#[test]
fn decimal_bounds_order_exactly() {
    let (old, new) = constraint_case(
        bounds(Some("9.5"), Some("250.0")),
        bounds(Some("10.25"), Some("250.0")),
    );
    assert_row(&old, &new, Category::ConstraintChanged, Verdict::Breaking);
}

/// `type Speed: km/h` gaining `[0.0..300.0]` bounds a value that was unbounded,
/// so every consumer that was sending 320 is now sending an illegal value. There
/// is no facet to compare — the old side has no constraint at all — so this is
/// decided by the fallback of `narrows`, not by its per-facet rules.
#[test]
fn a_constraint_added_where_there_was_none_is_breaking() {
    let old = decl_pkg(vec![unconstrained("Speed", v2::IntWidth::U16)]);
    let new = decl_pkg(vec![scalar(
        "Speed",
        bounds(Some("0.0"), Some("300.0")),
        v2::IntWidth::U16,
    )]);
    assert_row(&old, &new, Category::ConstraintChanged, Verdict::Breaking);
}

/// The other direction of the same fallback: dropping the constraint entirely
/// leaves the value unbounded again, which only widens.
#[test]
fn a_constraint_dropped_entirely_is_compatible() {
    let mut old = decl_pkg(vec![scalar(
        "Speed",
        bounds(Some("0.0"), Some("300.0")),
        v2::IntWidth::U16,
    )]);
    let mut new = decl_pkg(vec![unconstrained("Speed", v2::IntWidth::U16)]);
    old.interfaces = vec![interface(
        "I",
        vec![command("send", 1, vec![param("v", named("Speed"))], vec![])],
    )];
    new.interfaces = old.interfaces.clone();
    assert_row(&old, &new, Category::ConstraintChanged, Verdict::Compatible);
}

/// A bound the exact-decimal comparison cannot order — here an exponent form a
/// foreign or hand-edited `.ir.json` can carry, which `load_ir_json` accepts as
/// the plain string it is. `1e2` raises the floor from 10 to 100, a narrowing,
/// but the classifier does not evaluate exponents. It cannot prove the bound
/// relaxed, so it falls back to breaking rather than passing a bound it never
/// read as compatible.
#[test]
fn a_bound_the_classifier_cannot_order_is_breaking() {
    let (old, new) = constraint_case(
        bounds(Some("10"), Some("250")),
        bounds(Some("1e2"), Some("250")),
    );
    assert_row(&old, &new, Category::ConstraintChanged, Verdict::Breaking);
}

#[test]
fn a_step_added_is_breaking() {
    let mut stepped = bounds(Some("0"), Some("250"));
    stepped.step = Some("0.5".to_string());
    let (old, new) = constraint_case(bounds(Some("0"), Some("250")), stepped);
    assert_row(&old, &new, Category::ConstraintChanged, Verdict::Breaking);
}

#[test]
fn a_step_removed_is_compatible() {
    let mut stepped = bounds(Some("0"), Some("250"));
    stepped.step = Some("0.5".to_string());
    let (old, new) = constraint_case(stepped, bounds(Some("0"), Some("250")));
    assert_row(&old, &new, Category::ConstraintChanged, Verdict::Compatible);
}

#[test]
fn a_step_coarsened_is_breaking() {
    let step = |text: &str| {
        let mut constraint = bounds(Some("0"), Some("250"));
        constraint.step = Some(text.to_string());
        constraint
    };
    let (old, new) = constraint_case(step("0.5"), step("1.0"));
    assert_row(&old, &new, Category::ConstraintChanged, Verdict::Breaking);
}

#[test]
fn a_tightened_length_is_breaking() {
    let length = |max: u64| {
        let mut constraint = bounds(None, None);
        constraint.len_min = Some(1);
        constraint.len_max = Some(max);
        constraint
    };
    let (old, new) = constraint_case(length(64), length(32));
    assert_row(&old, &new, Category::ConstraintChanged, Verdict::Breaking);
}

#[test]
fn a_loosened_length_is_compatible() {
    let length = |max: u64| {
        let mut constraint = bounds(None, None);
        constraint.len_min = Some(1);
        constraint.len_max = Some(max);
        constraint
    };
    let (old, new) = constraint_case(length(32), length(64));
    assert_row(&old, &new, Category::ConstraintChanged, Verdict::Compatible);
}

#[test]
#[allow(deprecated)]
fn a_changed_pattern_is_breaking() {
    let pattern = |text: &str| {
        let mut constraint = bounds(None, None);
        constraint.pattern = Some(text.to_string());
        constraint
    };
    let (old, new) = constraint_case(pattern("^[A-Z]+$"), pattern("^[A-Z]{3}$"));
    assert_row(&old, &new, Category::ConstraintChanged, Verdict::Breaking);
}

#[test]
#[allow(deprecated)]
fn a_removed_pattern_is_compatible() {
    let mut patterned = bounds(None, None);
    patterned.pattern = Some("^[A-Z]+$".to_string());
    let (old, new) = constraint_case(patterned, bounds(None, None));
    assert_row(&old, &new, Category::ConstraintChanged, Verdict::Compatible);
}

#[derive(Clone, Copy)]
enum DeprecatedPattern {
    Verbatim,
    WholeValue,
}

const DEPRECATED_PATTERN_SHAPES: &[DeprecatedPattern] =
    &[DeprecatedPattern::Verbatim, DeprecatedPattern::WholeValue];

/// The lowering currently copies the first clause verbatim. A whole-value
/// writer uses the wrapped literal instead; comparisons must accept both.
#[allow(deprecated)]
fn match_constraint(clauses: &[(&str, Option<&str>)], shape: DeprecatedPattern) -> v2::Constraint {
    v2::Constraint {
        pattern: clauses.first().map(|(pattern, _)| match shape {
            DeprecatedPattern::Verbatim => (*pattern).to_owned(),
            DeprecatedPattern::WholeValue => ridl_ir::pattern::deprecated_ir_literal(pattern),
        }),
        pattern_const: clauses
            .first()
            .and_then(|(_, constant)| constant.map(str::to_owned)),
        matches: clauses
            .iter()
            .map(|(pattern, constant)| v2::Match {
                pattern: Some((*pattern).into()),
                pattern_const: constant.map(str::to_owned),
            })
            .collect(),
        ..Default::default()
    }
}

fn assert_match_constraints_unchanged(old: v2::Constraint, new: v2::Constraint, remote: bool) {
    for received in [false, true] {
        let (mut old, mut new) = constraint_case(old.clone(), new.clone());
        if received {
            old.interfaces[0].interactions = vec![signal("receive", 1, "S")];
            new.interfaces[0].interactions = old.interfaces[0].interactions.clone();
        }
        for (old, new) in [(&old, &new), (&new, &old)] {
            let report = if remote {
                let mut holder = old.clone();
                holder.name = "app".into();
                holder.decls.clear();
                holder.interfaces[0].interactions = if received {
                    vec![signal("receive", 1, &format!("{}.S", old.name))]
                } else {
                    vec![command(
                        "send",
                        1,
                        vec![param("value", named(&format!("{}.S", old.name)))],
                        vec![],
                    )]
                };
                crate::diff_refs_with_contexts(&[&holder], &[&holder], &[old], &[new], &[])
                    .expect("both remote scalar definitions are present")
            } else {
                diff_packages(old, new)
            };
            assert!(
                report.changes.is_empty(),
                "received={received}, remote={remote}: {report:?}"
            );
        }
    }
}

#[test]
fn match_clause_narrowing_ignores_order() {
    for &deprecated_shape in DEPRECATED_PATTERN_SHAPES {
        for remaining in ["/b/", "/a/"] {
            let (old, new) = constraint_case(
                match_constraint(&[("/a/", None), ("/b/", None)], deprecated_shape),
                match_constraint(&[(remaining, None)], deprecated_shape),
            );
            assert_row(&old, &new, Category::ConstraintChanged, Verdict::Compatible);
        }
        for clauses in [
            [("/b/", None), ("/a/", None)],
            [("/a/", None), ("/b/", None)],
        ] {
            let (old, new) = constraint_case(
                match_constraint(&[("/b/", None)], deprecated_shape),
                match_constraint(&clauses, deprecated_shape),
            );
            assert_row(&old, &new, Category::ConstraintChanged, Verdict::Breaking);
        }
    }
}

#[test]
#[allow(deprecated)]
fn inline_scalar_match_constraints_compare_semantically() {
    for &deprecated_shape in DEPRECATED_PATTERN_SHAPES {
        let package = |constraint| {
            let mut member = field("text", 1, "unused");
            let Some(v2::struct_member::Member::Field(field)) = &mut member.member else {
                unreachable!()
            };
            field.r#type = Some(v2::FieldType {
                kind: Some(v2::field_type::Kind::InlineScalar(Box::new(v2::TypeDef {
                    backing: Some(v2::Backing {
                        kind: Some(v2::backing::Kind::Primitive(
                            v2::PrimitiveType::String as i32,
                        )),
                    }),
                    constraint: Some(constraint),
                    ..Default::default()
                }))),
                ..Default::default()
            });
            decl_pkg(vec![struct_decl("S", vec![member])])
        };
        let legacy = v2::Constraint {
            pattern: Some("/a/".into()),
            ..Default::default()
        };
        for (old, new) in [
            (legacy, match_constraint(&[("/a/", None)], deprecated_shape)),
            (
                match_constraint(&[("/a/", None), ("/b/", None)], deprecated_shape),
                match_constraint(&[("/b/", None), ("/a/", None)], deprecated_shape),
            ),
        ] {
            for (old, new) in [
                (package(old.clone()), package(new.clone())),
                (package(new), package(old)),
            ] {
                assert!(
                    diff_packages(&old, &new).changes.is_empty(),
                    "{:?}",
                    diff_packages(&old, &new)
                );
            }
        }
        assert_row(
            &package(match_constraint(&[("/a/", None)], deprecated_shape)),
            &package(match_constraint(&[("/b/", None)], deprecated_shape)),
            Category::ConstraintChanged,
            Verdict::Breaking,
        );
    }
}

#[test]
fn adding_a_second_match_clause_is_breaking() {
    for &deprecated_shape in DEPRECATED_PATTERN_SHAPES {
        let (old, new) = constraint_case(
            match_constraint(&[("/a/", None)], deprecated_shape),
            match_constraint(&[("/a/", None), ("/b/", None)], deprecated_shape),
        );
        assert_row(&old, &new, Category::ConstraintChanged, Verdict::Breaking);
    }
}

#[test]
fn removing_a_match_clause_is_compatible() {
    for &deprecated_shape in DEPRECATED_PATTERN_SHAPES {
        let (old, new) = constraint_case(
            match_constraint(&[("/a/", None), ("/b/", None)], deprecated_shape),
            match_constraint(&[("/a/", None)], deprecated_shape),
        );
        assert_row(&old, &new, Category::ConstraintChanged, Verdict::Compatible);
    }
}

#[test]
fn swapping_match_clauses_is_compatible() {
    for &deprecated_shape in DEPRECATED_PATTERN_SHAPES {
        assert_match_constraints_unchanged(
            match_constraint(&[("/a/", Some("A")), ("/b/", Some("B"))], deprecated_shape),
            match_constraint(&[("/b/", Some("B")), ("/a/", Some("A"))], deprecated_shape),
            false,
        );
    }
}

#[test]
#[allow(deprecated)]
fn a_legacy_pattern_and_the_same_match_clause_are_compatible() {
    for &deprecated_shape in DEPRECATED_PATTERN_SHAPES {
        let legacy = v2::Constraint {
            pattern: Some("/a/".into()),
            ..Default::default()
        };
        let current = match_constraint(&[("/a/", None)], deprecated_shape);
        assert_match_constraints_unchanged(legacy, current, false);
    }
}

#[test]
fn deprecated_pattern_does_not_override_match_clauses() {
    for &deprecated_shape in DEPRECATED_PATTERN_SHAPES {
        let authoritative = match_constraint(&[("/a/", None)], deprecated_shape);
        let mut stale = match_constraint(&[("/stale/", None)], deprecated_shape);
        stale.matches = authoritative.matches.clone();
        assert_match_constraints_unchanged(authoritative, stale, false);
    }
}

#[test]
fn rewriting_a_match_clause_is_breaking() {
    for &deprecated_shape in DEPRECATED_PATTERN_SHAPES {
        let (old, new) = constraint_case(
            match_constraint(&[("/a/", None), ("/b/", None)], deprecated_shape),
            match_constraint(&[("/a/", None), ("/c/", None)], deprecated_shape),
        );
        assert_row(&old, &new, Category::ConstraintChanged, Verdict::Breaking);
    }
}

#[test]
fn changing_a_match_clause_constant_is_breaking() {
    assert_match_constant_change(Some("A"), Some("B"), true, Verdict::Breaking);
}

#[test]
fn adding_a_match_clause_constant_is_breaking() {
    assert_match_constant_change(None, Some("A"), true, Verdict::Breaking);
}

#[test]
fn removing_a_match_clause_constant_does_not_narrow() {
    assert_match_constant_change(Some("A"), None, false, Verdict::Compatible);
}

fn assert_match_constant_change(
    old_constant: Option<&str>,
    new_constant: Option<&str>,
    narrows: bool,
    sent_verdict: Verdict,
) {
    for &deprecated_shape in DEPRECATED_PATTERN_SHAPES {
        let old = match_constraint(&[("/a/", old_constant)], deprecated_shape);
        let new = match_constraint(&[("/a/", new_constant)], deprecated_shape);
        assert_eq!(super::narrows(Some(&old), Some(&new)), narrows);
        for (received, verdict) in [(false, sent_verdict), (true, Verdict::Breaking)] {
            let (mut old, mut new) = constraint_case(old.clone(), new.clone());
            if received {
                old.interfaces[0].interactions = vec![signal("receive", 1, "S")];
                new.interfaces[0].interactions = old.interfaces[0].interactions.clone();
            }
            assert_row(&old, &new, Category::ConstraintChanged, verdict);
        }
    }
}

#[test]
fn duplicating_a_match_clause_is_compatible() {
    for &deprecated_shape in DEPRECATED_PATTERN_SHAPES {
        assert_match_constraints_unchanged(
            match_constraint(&[("/a/", None)], deprecated_shape),
            match_constraint(&[("/a/", None), ("/a/", None)], deprecated_shape),
            false,
        );
    }
}

#[test]
#[allow(deprecated)]
fn equivalent_remote_match_constraints_draw_no_rows() {
    for &deprecated_shape in DEPRECATED_PATTERN_SHAPES {
        let legacy = v2::Constraint {
            pattern: Some("/a/".into()),
            ..Default::default()
        };
        let current = match_constraint(&[("/a/", None)], deprecated_shape);
        for (old, new) in [
            (legacy, current),
            (
                match_constraint(&[("/a/", None), ("/b/", None)], deprecated_shape),
                match_constraint(&[("/b/", None), ("/a/", None)], deprecated_shape),
            ),
            (
                match_constraint(&[("/a/", None)], deprecated_shape),
                match_constraint(&[("/a/", None), ("/a/", None)], deprecated_shape),
            ),
        ] {
            assert_match_constraints_unchanged(old, new, true);
        }
    }
}

#[test]
fn constraint_text_includes_every_match_clause_in_order() {
    for &deprecated_shape in DEPRECATED_PATTERN_SHAPES {
        let constraint = match_constraint(&[("/b/", None), ("/a/", Some("A"))], deprecated_shape);
        assert_eq!(
            crate::walk::constraint_str(Some(&constraint)),
            "[pattern=/b/ pattern=/a/]"
        );
    }
}

// ==========================================================================
// Timing.
// ==========================================================================

fn timed(timing: v2::Timing) -> v2::Package {
    pkg(vec![decl(
        "a",
        1,
        v2::decl::Kind::SignalDef(v2::SignalDef {
            payload: "T".to_string(),
            declared_init: None,
            init: None,
            timing: Some(timing),
            family: ridl_ir::v2::Family::Dispatch as i32,
        }),
    )])
}

/// The same signal with no `Timing` at all — a different state from a `Timing`
/// whose bounds are unset.
fn untimed() -> v2::Package {
    let mut package = timed(range(None, None));
    let Some(v2::decl::Kind::SignalDef(def)) = &mut package.interfaces[0].interactions[0].kind
    else {
        unreachable!("timed builds a SignalDef")
    };
    def.timing = None;
    package
}

/// The event carrier of the same timing, so the rules can be read on both kinds
/// that carry one.
fn timed_event(timing: v2::Timing) -> v2::Package {
    pkg(vec![decl(
        "a",
        1,
        v2::decl::Kind::EventDef(v2::EventDef {
            payload: "T".to_string(),
            timing: Some(timing),
            family: ridl_ir::v2::Family::Dispatch as i32,
        }),
    )])
}

#[test]
fn a_lowered_timing_minimum_is_breaking() {
    let old = timed(range(Some("10000"), Some("100000")));
    let new = timed(range(Some("5000"), Some("100000")));
    assert_row(&old, &new, Category::TimingChanged, Verdict::Breaking);
}

#[test]
fn a_raised_timing_minimum_is_compatible() {
    let old = timed(range(Some("5000"), Some("100000")));
    let new = timed(range(Some("10000"), Some("100000")));
    assert_row(&old, &new, Category::TimingChanged, Verdict::Compatible);
}

#[test]
fn a_raised_timing_maximum_is_breaking() {
    let old = timed(range(Some("10000"), Some("100000")));
    let new = timed(range(Some("10000"), Some("200000")));
    assert_row(&old, &new, Category::TimingChanged, Verdict::Breaking);
}

#[test]
fn a_lowered_timing_maximum_is_compatible() {
    let old = timed(range(Some("10000"), Some("200000")));
    let new = timed(range(Some("10000"), Some("100000")));
    assert_row(&old, &new, Category::TimingChanged, Verdict::Compatible);
}

#[test]
fn a_timing_bound_added_where_none_was_is_breaking() {
    let old = timed(range(None, Some("100000")));
    let new = timed(range(Some("10000"), Some("100000")));
    assert_row(&old, &new, Category::TimingChanged, Verdict::Breaking);
}

#[test]
fn a_timing_bound_removed_is_breaking() {
    let old = timed(range(Some("10000"), Some("100000")));
    let new = timed(range(Some("10000"), None));
    assert_row(&old, &new, Category::TimingChanged, Verdict::Breaking);
}

/// The floor removed, which is a separate term from the ceiling removed above.
/// A consumer that could assume a publish rate can assume nothing now.
#[test]
fn a_timing_minimum_removed_is_breaking() {
    let old = timed(range(Some("20000"), Some("100000")));
    let new = timed(range(None, Some("100000")));
    assert_row(&old, &new, Category::TimingChanged, Verdict::Breaking);
}

/// The whole `Timing` gone rather than one bound within it. `ridlc` resolves a
/// timing onto every signal and event (ADR-0008 decision 12), so this state
/// arrives the way an unorderable bound does: through
/// [`load_ir_json`](crate::load_ir_json), which deserializes whatever the
/// snapshot on disk holds.
#[test]
fn timing_present_on_one_side_only_is_breaking() {
    let old = timed(range(Some("20000"), Some("100000")));
    let new = untimed();
    assert_row(&old, &new, Category::TimingChanged, Verdict::Breaking);

    assert_row(&new, &old, Category::TimingChanged, Verdict::Breaking);
}

/// Timing rides two interaction kinds and every test above uses a signal. The
/// compatible direction is the one that proves the event arm is read: a kind the
/// classifier cannot recognise falls through to breaking, so only a case that
/// must come out compatible can tell the difference.
#[test]
fn a_lowered_timing_maximum_on_an_event_is_compatible() {
    let old = timed_event(range(Some("10000"), Some("200000")));
    let new = timed_event(range(Some("10000"), Some("100000")));
    assert_row(&old, &new, Category::TimingChanged, Verdict::Compatible);
}

#[test]
fn a_timing_mode_flip_from_strict_to_range_is_breaking() {
    let old = timed(strict("10000"));
    let new = timed(range(Some("10000"), Some("10000")));
    assert_row(&old, &new, Category::TimingChanged, Verdict::Breaking);
}

#[test]
fn a_timing_mode_flip_from_range_to_strict_is_breaking() {
    let old = timed(range(Some("10000"), Some("10000")));
    let new = timed(strict("10000"));
    assert_row(&old, &new, Category::TimingChanged, Verdict::Breaking);
}

/// A default made explicit: the same resolved bounds, now written in source.
#[test]
fn a_default_applied_flip_over_identical_bounds_is_compatible() {
    let mut defaulted = range(Some("100000"), Some("1000000"));
    defaulted.default_applied = true;
    let old = timed(defaulted);
    let new = timed(range(Some("100000"), Some("1000000")));
    assert_row(&old, &new, Category::TimingChanged, Verdict::Compatible);
}

/// The `[defaults].timing` rule at the unit level: a manifest edit reaches the
/// classifier as resolved bounds on a still-defaulted interaction, and the bound
/// rules decide it. The end-to-end proof over two source trees lives in
/// `crates/ridl/tests/diff_gate.rs`.
#[test]
fn a_defaults_timing_edit_classifies_by_its_resolved_bounds() {
    let defaulted = |min: &str, max: &str| {
        let mut timing = range(Some(min), Some(max));
        timing.default_applied = true;
        timing
    };
    // The configured default loosened its staleness bound.
    let old = timed(defaulted("100000", "1000000"));
    let new = timed(defaulted("100000", "2000000"));
    assert_row(&old, &new, Category::TimingChanged, Verdict::Breaking);

    // The configured default tightened it.
    let old = timed(defaulted("100000", "2000000"));
    let new = timed(defaulted("100000", "1000000"));
    assert_row(&old, &new, Category::TimingChanged, Verdict::Compatible);
}

// ==========================================================================
// RPC bounds (ADR-0015 decision 8).
//
// The direction table these tests pin is the one no compiler can check: `min`
// on an RPC constrains the caller, so its two directional rows are the exact
// inverse of `TimingChanged`'s. Every row of the ADR-0015 decision 8 table has
// a test here, the two inversions first.
// ==========================================================================

/// A command carrying the given resolved RPC bounds. `None` is a state only an
/// older catalog can carry: the current compiler resolves every command to a
/// bound, the default one when none is written (ridl §9.3).
fn bounded_command(timing: Option<v2::Timing>) -> v2::Package {
    pkg(vec![decl(
        "a",
        1,
        v2::decl::Kind::CommandDef(v2::CommandDef {
            params: Vec::new(),
            contracts: Vec::new(),
            timing,
            family: ridl_ir::v2::Family::Dispatch as i32,
            shape: ridl_ir::v2::Shape::None as i32,
        }),
    )])
}

/// The query carrier of the same bounds, so the rules can be read on both RPC
/// kinds.
fn bounded_query(timing: Option<v2::Timing>) -> v2::Package {
    pkg(vec![decl(
        "a",
        1,
        v2::decl::Kind::QueryDef(v2::QueryDef {
            params: Vec::new(),
            return_type: Some(value_return("T")),
            contracts: Vec::new(),
            timing,
            family: ridl_ir::v2::Family::Dispatch as i32,
        }),
    )])
}

/// The first inversion: a raised `min` is compatible on a signal and breaking
/// here — the caller may no longer call as often.
#[test]
fn a_raised_rpc_throttle_is_breaking() {
    let old = bounded_command(Some(range(Some("10000"), Some("100000"))));
    let new = bounded_command(Some(range(Some("20000"), Some("100000"))));
    assert_row(&old, &new, Category::RpcBoundChanged, Verdict::Breaking);
}

/// The second inversion: a lowered `min` is breaking on a signal and
/// compatible here — the caller is less constrained.
#[test]
fn a_lowered_rpc_throttle_is_compatible() {
    let old = bounded_command(Some(range(Some("20000"), Some("100000"))));
    let new = bounded_command(Some(range(Some("10000"), Some("100000"))));
    assert_row(&old, &new, Category::RpcBoundChanged, Verdict::Compatible);
}

/// A raised response bound is a weaker provider promise — the same direction
/// as a signal's staleness bound.
#[test]
fn a_raised_rpc_response_bound_is_breaking() {
    let old = bounded_command(Some(range(Some("10000"), Some("100000"))));
    let new = bounded_command(Some(range(Some("10000"), Some("200000"))));
    assert_row(&old, &new, Category::RpcBoundChanged, Verdict::Breaking);
}

/// A lowered response bound is a stronger provider promise.
#[test]
fn a_lowered_rpc_response_bound_is_compatible() {
    let old = bounded_command(Some(range(Some("10000"), Some("200000"))));
    let new = bounded_command(Some(range(Some("10000"), Some("100000"))));
    assert_row(&old, &new, Category::RpcBoundChanged, Verdict::Compatible);
}

#[test]
fn an_rpc_bound_added_where_none_was_is_breaking() {
    let old = bounded_command(Some(range(None, Some("100000"))));
    let new = bounded_command(Some(range(Some("10000"), Some("100000"))));
    assert_row(&old, &new, Category::RpcBoundChanged, Verdict::Breaking);
}

#[test]
fn an_rpc_bound_removed_is_breaking() {
    let old = bounded_command(Some(range(Some("10000"), Some("100000"))));
    let new = bounded_command(Some(range(Some("10000"), None)));
    assert_row(&old, &new, Category::RpcBoundChanged, Verdict::Breaking);
}

/// The whole annotation appearing or disappearing is a bound added or removed
/// — breaking in both directions. The checker now resolves every command and
/// query to a bound, so the absent side arrives from a catalog built before
/// the response-bound default (ridl §9.3), compared with one built after it:
/// a call that could not time out now can.
#[test]
fn an_rpc_annotation_present_on_one_side_only_is_breaking() {
    let declared = bounded_command(Some(range(Some("10000"), Some("100000"))));
    let undeclared = bounded_command(None);
    assert_row(
        &undeclared,
        &declared,
        Category::RpcBoundChanged,
        Verdict::Breaking,
    );
    assert_row(
        &declared,
        &undeclared,
        Category::RpcBoundChanged,
        Verdict::Breaking,
    );
}

/// RPC bounds ride two interaction kinds and every test above uses a command.
/// The compatible direction is the one that proves the query arm is read: a
/// kind the classifier cannot recognise falls through to breaking, so only a
/// case that must come out compatible can tell the difference.
#[test]
fn a_lowered_rpc_throttle_on_a_query_is_compatible() {
    let old = bounded_query(Some(range(Some("20000"), Some("100000"))));
    let new = bounded_query(Some(range(Some("10000"), Some("100000"))));
    assert_row(&old, &new, Category::RpcBoundChanged, Verdict::Compatible);
}

/// The mode arm: the mode is always `Range` on an RPC (ADR-0015 decision 7),
/// so a snapshot flipping it is erroneous IR and breaking regardless. The
/// bounds are identical on both sides, so no other arm can decide this.
#[test]
fn an_rpc_timing_mode_flip_is_breaking() {
    let old = bounded_command(Some(range(Some("10000"), Some("10000"))));
    let new = bounded_command(Some(strict("10000")));
    assert_row(&old, &new, Category::RpcBoundChanged, Verdict::Breaking);
}

/// A defaulted RPC bound made explicit over identical bounds is compatible,
/// the rule [`a_default_applied_flip_over_identical_bounds_is_compatible`]
/// gives a signal (ADR-0015 decision 7).
#[test]
fn rpc_default_made_explicit_is_compatible() {
    let mut defaulted = range(None, Some("1000000"));
    defaulted.default_applied = true;
    let old = bounded_command(Some(defaulted));
    let new = bounded_command(Some(range(None, Some("1000000"))));
    assert_row(&old, &new, Category::RpcBoundChanged, Verdict::Compatible);
}

/// The reverse flip, an explicit bound replaced by an equal default, is compatible.
#[test]
fn rpc_explicit_bound_replaced_by_equal_default_is_compatible() {
    let mut defaulted = range(None, Some("1000000"));
    defaulted.default_applied = true;
    let old = bounded_command(Some(range(None, Some("1000000"))));
    let new = bounded_command(Some(defaulted));
    assert_row(&old, &new, Category::RpcBoundChanged, Verdict::Compatible);
}

/// A defaulted bound appearing where there was none is breaking, as for any bound added.
#[test]
fn rpc_defaulted_bound_added_is_breaking() {
    let mut defaulted = range(None, Some("1000000"));
    defaulted.default_applied = true;
    let old = bounded_command(None);
    let new = bounded_command(Some(defaulted));
    assert_row(&old, &new, Category::RpcBoundChanged, Verdict::Breaking);
}

/// A default flip does not hide a raised max, which stays breaking.
#[test]
fn rpc_default_flip_with_a_raised_max_is_breaking() {
    let mut defaulted = range(None, Some("1000000"));
    defaulted.default_applied = true;
    let old = bounded_command(Some(defaulted));
    let new = bounded_command(Some(range(None, Some("2000000"))));
    assert_row(&old, &new, Category::RpcBoundChanged, Verdict::Breaking);
}

/// A flip over identical `min` and `max` is compatible.
#[test]
fn rpc_default_flip_over_identical_min_and_max_is_compatible() {
    let mut defaulted = range(Some("10000"), Some("100000"));
    defaulted.default_applied = true;
    let old = bounded_command(Some(defaulted));
    let new = bounded_command(Some(range(Some("10000"), Some("100000"))));
    assert_row(&old, &new, Category::RpcBoundChanged, Verdict::Compatible);
}

/// A default flip does not hide a raised throttle, which stays breaking.
#[test]
fn rpc_default_flip_with_a_raised_min_is_breaking() {
    let mut defaulted = range(Some("10000"), Some("100000"));
    defaulted.default_applied = true;
    let old = bounded_command(Some(defaulted));
    let new = bounded_command(Some(range(Some("20000"), Some("100000"))));
    assert_row(&old, &new, Category::RpcBoundChanged, Verdict::Breaking);
}

/// The category-mismatch fallback in `rpc_bound`, the mirror of
/// [`a_timing_change_on_a_kind_that_carries_no_timing_is_breaking`]: the walk
/// emits `RpcBoundChanged` only from its command and query arms, but
/// [`classify`](super::classify) is public and takes any `Change`, so the arm
/// is reachable and pinned. The input change carries `Compatible` so a verdict
/// read back off the input rather than computed would fail this.
#[test]
fn an_rpc_bound_change_on_a_kind_that_carries_no_rpc_bound_is_breaking() {
    let package = pkg(vec![signal("s", 1, "T")]);
    let change = Change {
        old_ordinal: None,
        old_was_tombstone: false,
        pattern_sides: (false, false),
        path: "veh.cluster/I/s".to_string(),
        category: Category::RpcBoundChanged,
        verdict: Verdict::Compatible,
        before: None,
        after: None,
    };
    assert_eq!(
        super::classify(&change, &package, &package),
        Verdict::Breaking
    );
}

// ==========================================================================
// Payload limits (ADR-0030 decision 13).
// ==========================================================================

fn limited(limit: Option<u32>) -> v2::Package {
    let mut interaction = signal("a", 1, "T");
    interaction.limit = limit;
    pkg(vec![interaction])
}

#[test]
fn a_raised_limit_is_breaking() {
    assert_row(
        &limited(Some(64)),
        &limited(Some(128)),
        Category::LimitChanged,
        Verdict::Breaking,
    );
}

#[test]
fn a_lowered_limit_is_breaking() {
    assert_row(
        &limited(Some(128)),
        &limited(Some(64)),
        Category::LimitChanged,
        Verdict::Breaking,
    );
}

#[test]
fn a_limit_added_is_breaking() {
    assert_row(
        &limited(None),
        &limited(Some(64)),
        Category::LimitChanged,
        Verdict::Breaking,
    );
}

#[test]
fn a_limit_removed_is_breaking() {
    assert_row(
        &limited(Some(64)),
        &limited(None),
        Category::LimitChanged,
        Verdict::Breaking,
    );
}

#[test]
fn an_unchanged_limit_reports_nothing() {
    let report = diff_packages(&limited(Some(64)), &limited(Some(64)));
    assert!(
        report
            .changes
            .iter()
            .all(|change| change.category != Category::LimitChanged),
        "{:?}",
        report.changes
    );
}

// ==========================================================================
// Fallible returns and the inline `T | E` transport identity.
// ==========================================================================

/// ADR-0008 decision 4: the identity is interface + interaction ordinal +
/// ordered arm types, so swapping the error arm flips it. The rendered
/// before/after must name both identities, because the identity — not the arm
/// spelling — is what a backend keys on.
#[test]
fn an_error_arm_swapped_for_another_error_type_is_breaking_and_names_the_identity() {
    let old = pkg(vec![query(
        "q",
        3,
        vec![],
        fallible_return("Speed", "FaultCode"),
        vec![],
    )]);
    let new = pkg(vec![query(
        "q",
        3,
        vec![],
        fallible_return("Speed", "OtherFault"),
        vec![],
    )]);

    let report = diff_packages(&old, &new);
    let change = row(&report, Category::ReturnChanged);
    assert_eq!(change.verdict, Verdict::Breaking);
    let before = change.before.as_deref().expect("a before value");
    let after = change.after.as_deref().expect("an after value");
    assert!(
        before.contains(&v2::fallible_transport_identity(
            "I",
            3,
            &v2::FallibleType {
                ok: "Speed".to_string(),
                err: "FaultCode".to_string(),
            }
        )),
        "the old transport identity must be named, got {before:?}"
    );
    assert!(
        after.contains(&v2::fallible_transport_identity(
            "I",
            3,
            &v2::FallibleType {
                ok: "Speed".to_string(),
                err: "OtherFault".to_string(),
            }
        )),
        "the new transport identity must be named, got {after:?}"
    );
}

#[test]
fn an_error_arm_added_is_breaking() {
    let old = pkg(vec![query("q", 1, vec![], value_return("Speed"), vec![])]);
    let new = pkg(vec![query(
        "q",
        1,
        vec![],
        fallible_return("Speed", "FaultCode"),
        vec![],
    )]);
    assert_row(&old, &new, Category::ReturnChanged, Verdict::Breaking);
}

#[test]
fn an_error_arm_removed_is_breaking() {
    let old = pkg(vec![query(
        "q",
        1,
        vec![],
        fallible_return("Speed", "FaultCode"),
        vec![],
    )]);
    let new = pkg(vec![query("q", 1, vec![], value_return("Speed"), vec![])]);
    assert_row(&old, &new, Category::ReturnChanged, Verdict::Breaking);
}

#[test]
fn an_ok_arm_change_is_breaking() {
    let old = pkg(vec![query(
        "q",
        1,
        vec![],
        fallible_return("Speed", "FaultCode"),
        vec![],
    )]);
    let new = pkg(vec![query(
        "q",
        1,
        vec![],
        fallible_return("Rpm", "FaultCode"),
        vec![],
    )]);
    assert_row(&old, &new, Category::ReturnChanged, Verdict::Breaking);
}

// ==========================================================================
// Contracts.
// ==========================================================================

fn with_contracts(contracts: Vec<v2::Contract>) -> v2::Package {
    pkg(vec![command("c", 1, vec![], contracts)])
}

#[test]
fn a_require_added_is_breaking() {
    let old = with_contracts(vec![]);
    let new = with_contracts(vec![clause(v2::ContractKind::Require, "speed > 0")]);
    assert_row(&old, &new, Category::ContractChanged, Verdict::Breaking);
}

#[test]
fn a_require_removed_is_compatible() {
    let old = with_contracts(vec![clause(v2::ContractKind::Require, "speed > 0")]);
    let new = with_contracts(vec![]);
    assert_row(&old, &new, Category::ContractChanged, Verdict::Compatible);
}

/// Any `require` text change is breaking: the classifier compares canonical
/// clause text and never proves that the new clause is implied by the old one.
#[test]
fn a_require_text_change_is_breaking() {
    let old = with_contracts(vec![clause(v2::ContractKind::Require, "speed > 0")]);
    let new = with_contracts(vec![clause(v2::ContractKind::Require, "speed >= 0")]);
    assert_row(&old, &new, Category::ContractChanged, Verdict::Breaking);
}

#[test]
fn an_ensure_removed_is_breaking() {
    let old = with_contracts(vec![clause(v2::ContractKind::Ensure, "result > 0")]);
    let new = with_contracts(vec![]);
    assert_row(&old, &new, Category::ContractChanged, Verdict::Breaking);
}

#[test]
fn an_ensure_added_is_compatible() {
    let old = with_contracts(vec![]);
    let new = with_contracts(vec![clause(v2::ContractKind::Ensure, "result > 0")]);
    assert_row(&old, &new, Category::ContractChanged, Verdict::Compatible);
}

// ==========================================================================
// Family and shape.
// ==========================================================================

fn with_class(family: v2::Family, shape: v2::Shape) -> v2::Package {
    let mut package = pkg(vec![command("c", 1, vec![], vec![])]);
    let Some(v2::decl::Kind::CommandDef(def)) = package.interfaces[0].interactions[0].kind.as_mut()
    else {
        unreachable!("the builder wrote a command");
    };
    def.family = family as i32;
    def.shape = shape as i32;
    package
}

/// A package holding one interaction of `kind`, with `family` written on it.
/// The four kinds that carry a family, so that every arm of the walk is
/// exercised; `fixed` carries none.
fn with_family(kind: &str, family: v2::Family) -> v2::Package {
    let interaction = match kind {
        "signal" => signal("s", 1, "Speed"),
        "event" => event("e", 1, "Speed"),
        "command" => command("c", 1, vec![], vec![]),
        "query" => query("q", 1, vec![], value_return("Speed"), vec![]),
        other => unreachable!("no builder for `{other}`"),
    };
    let mut package = pkg(vec![interaction]);
    match package.interfaces[0].interactions[0].kind.as_mut() {
        Some(v2::decl::Kind::SignalDef(def)) => def.family = family as i32,
        Some(v2::decl::Kind::EventDef(def)) => def.family = family as i32,
        Some(v2::decl::Kind::CommandDef(def)) => def.family = family as i32,
        Some(v2::decl::Kind::QueryDef(def)) => def.family = family as i32,
        other => unreachable!("the builder wrote {other:?}"),
    }
    package
}

/// The walk compares `family` on every kind that carries one, not on the
/// command alone: each arm of `diff_interaction` is pinned here.
#[test]
fn a_family_change_is_reported_on_every_kind() {
    for (kind, family) in [
        ("signal", v2::Family::Control),
        ("event", v2::Family::Presentation),
        ("command", v2::Family::Control),
        ("query", v2::Family::Acquisition),
    ] {
        let dispatch = with_family(kind, v2::Family::Dispatch);
        let other = with_family(kind, family);
        let report = diff_packages(&dispatch, &other);
        let change = report
            .changes
            .iter()
            .find(|change| change.category == Category::InteractionClassChanged)
            .unwrap_or_else(|| panic!("a {kind} family change must be reported: {report:?}"));
        assert_eq!(change.verdict, Verdict::Breaking, "{kind}");
        assert_eq!(change.before.as_deref(), Some("dispatch"), "{kind}");
    }
}

/// A family or shape change on a name-paired interaction is breaking in both
/// directions (ADR-0012 decision 12: evolution rules are uniform). No source
/// can write a family other than dispatch yet; the walk compares the fields
/// from the start so the diff fails closed.
#[test]
fn a_family_or_shape_change_is_breaking_both_ways() {
    let dispatch = with_class(v2::Family::Dispatch, v2::Shape::None);
    let control = with_class(v2::Family::Control, v2::Shape::None);
    assert_row(
        &dispatch,
        &control,
        Category::InteractionClassChanged,
        Verdict::Breaking,
    );
    assert_row(
        &control,
        &dispatch,
        Category::InteractionClassChanged,
        Verdict::Breaking,
    );
    let toggle = with_class(v2::Family::Intent, v2::Shape::Toggle);
    let select = with_class(v2::Family::Intent, v2::Shape::Select);
    assert_row(
        &toggle,
        &select,
        Category::InteractionClassChanged,
        Verdict::Breaking,
    );
    let report = diff_packages(&toggle, &select);
    let change = report
        .changes
        .iter()
        .find(|change| change.category == Category::InteractionClassChanged)
        .expect("the change is listed");
    assert_eq!(change.before.as_deref(), Some("intent toggle"));
    assert_eq!(change.after.as_deref(), Some("intent select"));
}

/// The mirror of the `require` rule, for the same reason.
#[test]
fn an_ensure_text_change_is_breaking() {
    let old = with_contracts(vec![clause(v2::ContractKind::Ensure, "result > 0")]);
    let new = with_contracts(vec![clause(v2::ContractKind::Ensure, "result >= 0")]);
    assert_row(&old, &new, Category::ContractChanged, Verdict::Breaking);
}

/// Contracts ride two interaction kinds and every case above uses a command.
/// As with the event timing row, the compatible direction is the one that
/// proves the query arm is read: an unrecognised kind falls through to
/// breaking, so a breaking case cannot tell the two apart.
#[test]
fn a_require_removed_from_a_query_is_compatible() {
    let with_query_contracts = |contracts: Vec<v2::Contract>| {
        pkg(vec![query("q", 1, vec![], value_return("T"), contracts)])
    };
    let old = with_query_contracts(vec![clause(v2::ContractKind::Require, "speed > 0")]);
    let new = with_query_contracts(vec![]);
    assert_row(&old, &new, Category::ContractChanged, Verdict::Compatible);
}

/// The category-mismatch fallback in `timing`. The walk cannot reach it — it
/// emits `TimingChanged` only from its signal and event arms — but
/// [`classify`](super::classify) is public and takes any `Change`, so the arm is
/// reachable and is pinned by a test rather than asserted away. A
/// `debug_assert!` here would abort a debug build on a legal call.
///
/// The input change carries `Compatible` so a verdict read back off the input
/// rather than computed would fail this.
#[test]
fn a_timing_change_on_a_kind_that_carries_no_timing_is_breaking() {
    let package = pkg(vec![command("c", 1, vec![], vec![])]);
    let change = Change {
        old_ordinal: None,
        old_was_tombstone: false,
        pattern_sides: (false, false),
        path: "veh.cluster/I/c".to_string(),
        category: Category::TimingChanged,
        verdict: Verdict::Compatible,
        before: None,
        after: None,
    };
    assert_eq!(
        super::classify(&change, &package, &package),
        Verdict::Breaking
    );
}

// ==========================================================================
// Interfaces and services.
// ==========================================================================

fn service_pkg(services: Vec<v2::Service>) -> v2::Package {
    v2::Package {
        name: "veh.cluster".to_string(),
        decls: Vec::new(),
        interfaces: Vec::new(),
        services,
        retired: Vec::new(),
        unit: String::new(),
    }
}

fn service_ref(name: &str, interface_ref: &str) -> v2::Service {
    service_shapes(name, vec![ref_slot(interface_ref)])
}

/// A named-form service carrying an explicit shape list (ADR-0015
/// decision 12).
fn service_shapes(name: &str, shapes: Vec<v2::ServiceShape>) -> v2::Service {
    v2::Service {
        name: name.to_string(),
        visibility: v2::Visibility::Public as i32,
        doc: String::new(),
        labels: Vec::new(),
        deprecated: None,
        shapes,
        links: Vec::new(),
        see: Vec::new(),
        since: Vec::new(),
    }
}

/// One interface reference of a service's list.
fn ref_slot(interface_ref: &str) -> v2::ServiceShape {
    v2::ServiceShape {
        kind: Some(v2::service_shape::Kind::InterfaceRef(
            interface_ref.to_string(),
        )),
    }
}

/// A service with an inline shape (ridl §14.5). Its `Interface.name` is `""`
/// and its `Interface.visibility` is `VISIBILITY_UNSPECIFIED`, both by
/// construction — the service carries the identity and the authoritative
/// visibility.
fn service_inline(
    name: &str,
    visibility: v2::Visibility,
    interactions: Vec<v2::Decl>,
) -> v2::Service {
    v2::Service {
        name: name.to_string(),
        visibility: visibility as i32,
        doc: String::new(),
        labels: Vec::new(),
        deprecated: None,
        shapes: vec![v2::ServiceShape {
            kind: Some(v2::service_shape::Kind::Inline(v2::Interface {
                name: String::new(),
                visibility: v2::Visibility::Unspecified as i32,
                doc: String::new(),
                labels: Vec::new(),
                deprecated: None,
                interactions,
                number: 0,
                provisional: false,
                links: Vec::new(),
                see: Vec::new(),
                since: Vec::new(),
            })),
        }],
        links: Vec::new(),
        see: Vec::new(),
        since: Vec::new(),
    }
}

#[test]
fn a_service_removed_is_breaking() {
    let old = service_pkg(vec![service_ref("Cluster", "I")]);
    let new = service_pkg(vec![]);
    assert_row(&old, &new, Category::DeclRemoved, Verdict::Breaking);
}

/// The classifier resolves a member path under a service's global name into
/// the service's inline shape. That shape is not in `Package.interfaces`, so
/// `find_interface` walks `Package::shapes()`; without it the append guard
/// cannot see which slot the new interaction took, and every append inside an
/// inline shape would classify breaking on a missing container.
#[test]
fn an_interaction_appended_inside_an_inline_shape_is_compatible() {
    let old = service_pkg(vec![service_inline(
        "veh.hvac.Cabin",
        v2::Visibility::Public,
        vec![signal("a", 1, "T")],
    )]);
    let new = service_pkg(vec![service_inline(
        "veh.hvac.Cabin",
        v2::Visibility::Public,
        vec![signal("a", 1, "T"), event("b", 2, "U")],
    )]);
    assert_row(
        &old,
        &new,
        Category::InteractionAppended,
        Verdict::Compatible,
    );
}

/// The same path with the ordinal reused rather than appended: the guard has
/// to read the OLD inline shape's slots to see that ordinal 2 was occupied.
#[test]
fn an_ordinal_reused_inside_an_inline_shape_is_breaking() {
    let old = service_pkg(vec![service_inline(
        "veh.hvac.Cabin",
        v2::Visibility::Public,
        vec![signal("a", 1, "T"), signal("b", 2, "T")],
    )]);
    let new = service_pkg(vec![service_inline(
        "veh.hvac.Cabin",
        v2::Visibility::Public,
        vec![signal("a", 1, "T"), event("c", 2, "U")],
    )]);
    assert_row(&old, &new, Category::InteractionAppended, Verdict::Breaking);
}

/// A service's visibility is read from the `Service`, never from its inline
/// shape's own field, which is `VISIBILITY_UNSPECIFIED` by construction. If it
/// were read from the shape, both sides would be unspecified and the widening
/// below would classify breaking under the unlisted-is-breaking rule.
#[test]
fn widening_an_inline_shape_service_reads_the_services_own_visibility() {
    let interactions = vec![signal("a", 1, "T")];
    let old = service_pkg(vec![service_inline(
        "veh.hvac.Cabin",
        v2::Visibility::Internal,
        interactions.clone(),
    )]);
    let new = service_pkg(vec![service_inline(
        "veh.hvac.Cabin",
        v2::Visibility::Public,
        interactions,
    )]);
    assert_row(&old, &new, Category::VisibilityChanged, Verdict::Compatible);
}

#[test]
fn a_service_appended_is_compatible() {
    let old = service_pkg(vec![]);
    let new = service_pkg(vec![service_ref("Cluster", "I")]);
    assert_row(&old, &new, Category::DeclAdded, Verdict::Compatible);
}

/// A changed reference is a removal and an addition in the service's set
/// (ADR-0015 decision 19 as amended on 2026-09-15): the old interface leaves
/// the set, the new one joins it, and both are compatible.
#[test]
fn a_service_interface_ref_change_is_a_removal_plus_an_addition() {
    let old = service_pkg(vec![service_ref("Cluster", "I")]);
    let new = service_pkg(vec![service_ref("Cluster", "J")]);
    assert_row(
        &old,
        &new,
        Category::ServiceInterfaceRemoved,
        Verdict::Compatible,
    );
    assert_row(
        &old,
        &new,
        Category::ServiceInterfaceAdded,
        Verdict::Compatible,
    );
}

// ==========================================================================
// A service's set of interfaces (ADR-0015 decision 19 as amended).
// ==========================================================================

/// An interface joining a service's set is compatible: nothing that existed
/// moved, and the routing key does not contain the service.
#[test]
fn adding_an_interface_to_a_service_is_compatible() {
    let old = service_pkg(vec![service_shapes("Cluster", vec![ref_slot("I")])]);
    let new = service_pkg(vec![service_shapes(
        "Cluster",
        vec![ref_slot("I"), ref_slot("J")],
    )]);
    let report = diff_packages(&old, &new);
    assert_eq!(
        report.verdict,
        Verdict::Compatible,
        "got {:?}",
        report.changes
    );
    assert_eq!(
        report.changes,
        vec![Change {
            old_ordinal: None,
            old_was_tombstone: false,
            pattern_sides: (false, false),
            path: "veh.cluster/Cluster/J".to_string(),
            category: Category::ServiceInterfaceAdded,
            verdict: Verdict::Compatible,
            before: None,
            after: Some("J".to_string()),
        }]
    );
}

/// An interface leaving a service's set is compatible too — a split is a
/// removal plus an addition, and a consumer that loses its only provider is
/// a wiring error for rsdl, not a package diff. It is visible in source, so
/// the text report lists it under its heading.
#[test]
fn removing_an_interface_from_a_service_is_compatible_under_the_heading() {
    let old = service_pkg(vec![service_shapes(
        "Cluster",
        vec![ref_slot("I"), ref_slot("J")],
    )]);
    let new = service_pkg(vec![service_shapes("Cluster", vec![ref_slot("I")])]);
    let report = diff_packages(&old, &new);
    assert_eq!(
        report.verdict,
        Verdict::Compatible,
        "got {:?}",
        report.changes
    );
    assert_eq!(
        report.changes,
        vec![Change {
            old_ordinal: None,
            old_was_tombstone: false,
            pattern_sides: (false, false),
            path: "veh.cluster/Cluster/J".to_string(),
            category: Category::ServiceInterfaceRemoved,
            verdict: Verdict::Compatible,
            before: Some("J".to_string()),
            after: None,
        }]
    );
    assert_eq!(
        crate::heading(Category::ServiceInterfaceRemoved),
        Some("compatible on the wire, visible in source")
    );
    assert_eq!(crate::heading(Category::ServiceInterfaceAdded), None);
}

/// A service's list is a set, so its order carries nothing and a reorder is
/// no change at all.
#[test]
fn reordering_a_services_list_is_identical() {
    let old = service_pkg(vec![service_shapes(
        "Cluster",
        vec![ref_slot("I"), ref_slot("J")],
    )]);
    let new = service_pkg(vec![service_shapes(
        "Cluster",
        vec![ref_slot("J"), ref_slot("I")],
    )]);
    let report = diff_packages(&old, &new);
    assert_eq!(
        report.verdict,
        Verdict::Identical,
        "got {:?}",
        report.changes
    );
}

/// Two references with one final segment are two members of the set: the set
/// is keyed on the canonical reference, so retargeting one to the other is a
/// removal plus an addition, both compatible, and never `identical` (the
/// regression of ADR-0015 decision 24 stays covered).
#[test]
fn a_retargeted_reference_with_the_same_final_name_is_a_removal_plus_an_addition() {
    let old = service_pkg(vec![service_shapes(
        "fleet.app.diag",
        vec![ref_slot("fleet.c1.DiagBlock")],
    )]);
    let new = service_pkg(vec![service_shapes(
        "fleet.app.diag",
        vec![ref_slot("fleet.c2.DiagBlock")],
    )]);
    let report = diff_packages(&old, &new);
    assert_eq!(
        report.verdict,
        Verdict::Compatible,
        "got {:?}",
        report.changes
    );
    assert_eq!(
        report.changes,
        vec![
            Change {
                old_ordinal: None,
                old_was_tombstone: false,
                pattern_sides: (false, false),
                path: "veh.cluster/fleet.app.diag/fleet.c1.DiagBlock".to_string(),
                category: Category::ServiceInterfaceRemoved,
                verdict: Verdict::Compatible,
                before: Some("fleet.c1.DiagBlock".to_string()),
                after: None,
            },
            Change {
                old_ordinal: None,
                old_was_tombstone: false,
                pattern_sides: (false, false),
                path: "veh.cluster/fleet.app.diag/fleet.c2.DiagBlock".to_string(),
                category: Category::ServiceInterfaceAdded,
                verdict: Verdict::Compatible,
                before: None,
                after: Some("fleet.c2.DiagBlock".to_string()),
            },
        ]
    );
}

/// The switch between the named list and the inline shape stays
/// `ServiceChanged` — the half ADR-0015 decision 19 keeps: extraction
/// rewrites the transport identity of every fallible query in the shape
/// (decision 15).
#[test]
fn a_service_form_switch_stays_service_changed_and_breaking() {
    let old = service_pkg(vec![service_inline(
        "veh.hvac.Cabin",
        v2::Visibility::Public,
        vec![signal("a", 1, "T")],
    )]);
    let new = service_pkg(vec![service_shapes(
        "veh.hvac.Cabin",
        vec![ref_slot("Cabin")],
    )]);
    assert_row(&old, &new, Category::ServiceChanged, Verdict::Breaking);
}

#[test]
fn an_interface_removed_is_breaking() {
    let old = pkg(vec![signal("a", 1, "T")]);
    let new = v2::Package {
        name: "veh.cluster".to_string(),
        decls: Vec::new(),
        interfaces: Vec::new(),
        services: Vec::new(),
        retired: Vec::new(),
        unit: String::new(),
    };
    assert_row(&old, &new, Category::DeclRemoved, Verdict::Breaking);
}

#[test]
fn an_interface_appended_is_compatible() {
    let old = v2::Package {
        name: "veh.cluster".to_string(),
        decls: Vec::new(),
        interfaces: Vec::new(),
        services: Vec::new(),
        retired: Vec::new(),
        unit: String::new(),
    };
    let new = pkg(vec![signal("a", 1, "T")]);
    assert_row(&old, &new, Category::DeclAdded, Verdict::Compatible);
}

#[test]
fn a_new_package_level_declaration_is_compatible() {
    let old = decl_pkg(vec![]);
    let new = decl_pkg(vec![scalar(
        "S",
        bounds(Some("0"), Some("250")),
        v2::IntWidth::U8,
    )]);
    assert_row(&old, &new, Category::DeclAdded, Verdict::Compatible);
}

// ==========================================================================
// Composite bodies.
// ==========================================================================

/// An open enum accepts any integer, so an appended value is compatible. The
/// same append to a strict enum is one `strict_enum_append` line, breaking, and
/// the classifier alone judges a `decl_added` line of a strict declaration
/// breaking too.
#[test]
fn an_enum_value_appended_is_compatible_only_when_the_enum_is_open() {
    let with_open = |values: Vec<v2::EnumValue>, open: bool| {
        let mut decl = enum_decl("E", values, vec![]);
        if let Some(v2::decl::Kind::EnumDef(def)) = &mut decl.kind {
            def.open = open;
        }
        decl_pkg(vec![decl])
    };
    let old_values = || vec![enum_value("A", 0), enum_value("B", 1)];
    let new_values = || vec![enum_value("A", 0), enum_value("B", 1), enum_value("C", 2)];
    assert_row(
        &with_open(old_values(), true),
        &with_open(new_values(), true),
        Category::DeclAdded,
        Verdict::Compatible,
    );
    assert_row(
        &with_open(old_values(), false),
        &with_open(new_values(), false),
        Category::StrictEnumAppend,
        Verdict::Breaking,
    );
    // The `decl_added` line of the open diff, judged against the strict pair.
    let report = diff_packages(
        &with_open(old_values(), true),
        &with_open(new_values(), true),
    );
    let line = row(&report, Category::DeclAdded);
    assert_eq!(
        classify(
            line,
            &with_open(old_values(), false),
            &with_open(new_values(), false)
        ),
        Verdict::Breaking
    );
}

/// The enum-set counterpart of the test above.
#[test]
fn an_enum_set_flag_appended_is_compatible_only_when_the_set_is_open() {
    let with_open = |bits: Vec<v2::EnumValue>, open: bool| {
        let mut decl = enum_decl("E", bits.clone(), vec![]);
        decl.kind = Some(v2::decl::Kind::EnumSetDef(v2::EnumSetDef {
            bits,
            width: v2::IntWidth::U8 as i32,
            open,
            ..Default::default()
        }));
        decl_pkg(vec![decl])
    };
    let old_bits = || vec![enum_value("A", 0), enum_value("B", 1)];
    let new_bits = || vec![enum_value("A", 0), enum_value("B", 1), enum_value("C", 2)];
    assert_row(
        &with_open(old_bits(), true),
        &with_open(new_bits(), true),
        Category::DeclAdded,
        Verdict::Compatible,
    );
    assert_row(
        &with_open(old_bits(), false),
        &with_open(new_bits(), false),
        Category::StrictEnumAppend,
        Verdict::Breaking,
    );
    let report = diff_packages(&with_open(old_bits(), true), &with_open(new_bits(), true));
    let line = row(&report, Category::DeclAdded);
    assert_eq!(
        classify(
            line,
            &with_open(old_bits(), false),
            &with_open(new_bits(), false)
        ),
        Verdict::Breaking
    );
}

/// A value squeezed in below the top renumbers the values above it, so the same
/// wire number now means something else.
#[test]
fn an_enum_value_inserted_below_the_top_is_breaking() {
    let old = decl_pkg(vec![enum_decl(
        "E",
        vec![enum_value("A", 0), enum_value("B", 1)],
        vec![],
    )]);
    let new = decl_pkg(vec![enum_decl(
        "E",
        vec![enum_value("A", 0), enum_value("X", 1), enum_value("B", 2)],
        vec![],
    )]);
    assert_row(&old, &new, Category::DeclAdded, Verdict::Breaking);
}

/// A retired number is never reused with a new meaning (typl §7.4).
#[test]
fn an_enum_value_taking_a_retired_number_is_breaking() {
    let old = decl_pkg(vec![enum_decl("E", vec![enum_value("A", 0)], vec![3])]);
    let new = decl_pkg(vec![enum_decl(
        "E",
        vec![enum_value("A", 0), enum_value("C", 2)],
        vec![3],
    )]);
    assert_row(&old, &new, Category::DeclAdded, Verdict::Breaking);
}

#[test]
fn an_enum_value_removed_is_breaking() {
    let old = decl_pkg(vec![enum_decl(
        "E",
        vec![enum_value("A", 0), enum_value("B", 1)],
        vec![],
    )]);
    let new = decl_pkg(vec![enum_decl("E", vec![enum_value("A", 0)], vec![])]);
    assert_row(&old, &new, Category::DeclRemoved, Verdict::Breaking);
}

#[test]
fn a_union_arm_appended_at_the_end_is_compatible() {
    let old = decl_pkg(vec![union_decl(
        "U",
        vec![union_arm("a", 1, "A"), union_arm("b", 2, "B")],
        false,
    )]);
    let new = decl_pkg(vec![union_decl(
        "U",
        vec![
            union_arm("a", 1, "A"),
            union_arm("b", 2, "B"),
            union_arm("c", 3, "C"),
        ],
        false,
    )]);
    assert_row(&old, &new, Category::DeclAdded, Verdict::Compatible);
}

#[test]
fn a_union_arm_inserted_before_the_end_is_breaking() {
    let old = decl_pkg(vec![union_decl(
        "U",
        vec![union_arm("a", 1, "A"), union_arm("b", 2, "B")],
        false,
    )]);
    let new = decl_pkg(vec![union_decl(
        "U",
        vec![
            union_arm("a", 1, "A"),
            union_arm("x", 2, "X"),
            union_arm("b", 3, "B"),
        ],
        false,
    )]);
    assert_row(&old, &new, Category::DeclAdded, Verdict::Breaking);
}

/// A result union's arms are its transport identity (ADR-0008 decision 4), so
/// even an appended arm flips it.
#[test]
fn a_union_arm_appended_to_a_result_union_is_breaking() {
    let old = decl_pkg(vec![union_decl(
        "R",
        vec![union_arm("ok", 1, "A"), union_arm("err", 2, "E")],
        true,
    )]);
    let new = decl_pkg(vec![union_decl(
        "R",
        vec![
            union_arm("ok", 1, "A"),
            union_arm("err", 2, "E"),
            union_arm("other", 3, "O"),
        ],
        true,
    )]);
    assert_row(&old, &new, Category::DeclAdded, Verdict::Breaking);
}

#[test]
fn a_struct_field_appended_at_the_end_is_compatible() {
    let a = scalar("A", bounds(Some("0"), Some("10")), v2::IntWidth::U8);
    let b = scalar("B", bounds(Some("0"), Some("10")), v2::IntWidth::U8);
    let old = decl_pkg(vec![
        a.clone(),
        b.clone(),
        struct_decl("S", vec![field("a", 1, "A")]),
    ]);
    let new = decl_pkg(vec![
        a,
        b,
        struct_decl("S", vec![field("a", 1, "A"), field("b", 2, "B")]),
    ]);
    assert_row(&old, &new, Category::DeclAdded, Verdict::Compatible);
}

// --------------------------------------------------------------------------
// An appended struct field, read from the side of a reader built against the
// new version that receives a payload of the old one (driftsys/ridl#598). The
// field is absent from that payload. An optional field reads as absent. A
// non-optional scalar, enum or enum set reads as 0 when 0 is a legal value of
// its type. Any other absent non-optional field is refused as a missing
// required field, so appending it is breaking.
// --------------------------------------------------------------------------

/// A field of any type at `ordinal`.
fn typed_field(name: &str, ordinal: u32, r#type: v2::FieldType) -> v2::StructMember {
    v2::StructMember {
        member: Some(v2::struct_member::Member::Field(Box::new(v2::Field {
            name: name.to_string(),
            ordinal,
            r#type: Some(r#type),
            declared_init: None,
            init: None,
            doc: String::new(),
            labels: Vec::new(),
            deprecated: None,
            links: Vec::new(),
            see: Vec::new(),
            since: Vec::new(),
        }))),
    }
}

fn optional(mut r#type: v2::FieldType) -> v2::FieldType {
    r#type.optional = true;
    r#type
}

fn kind(kind: v2::field_type::Kind) -> v2::FieldType {
    v2::FieldType {
        optional: false,
        kind: Some(kind),
    }
}

fn primitive(primitive: v2::PrimitiveType) -> v2::FieldType {
    kind(v2::field_type::Kind::Primitive(primitive as i32))
}

fn inline(constraint: v2::Constraint) -> v2::FieldType {
    kind(v2::field_type::Kind::InlineScalar(Box::new(v2::TypeDef {
        backing: Some(v2::Backing {
            kind: Some(v2::backing::Kind::Primitive(
                v2::PrimitiveType::Integer as i32,
            )),
        }),
        constraint: Some(constraint),
        declared_init: None,
        init: None,
        width: Some(v2::type_def::Width::IntWidth(v2::IntWidth::U8 as i32)),
    })))
}

/// A named scalar over `backing` with no width, the shape of a boolean, a
/// string or a bytes type.
fn backed(name: &str, backing: v2::PrimitiveType, constraint: Option<v2::Constraint>) -> v2::Decl {
    decl(
        name,
        0,
        v2::decl::Kind::TypeDef(v2::TypeDef {
            backing: Some(v2::Backing {
                kind: Some(v2::backing::Kind::Primitive(backing as i32)),
            }),
            constraint,
            declared_init: None,
            init: None,
            width: None,
        }),
    )
}

fn stepped(min: &str, max: &str, step: &str) -> v2::Constraint {
    let mut constraint = bounds(Some(min), Some(max));
    constraint.step = Some(step.to_string());
    constraint
}

/// A named float scalar over `backing` — the `float` primitive or a unit —
/// with a range.
fn float_scalar(name: &str, backing: v2::backing::Kind, min: &str, max: &str) -> v2::Decl {
    decl(
        name,
        0,
        v2::decl::Kind::TypeDef(v2::TypeDef {
            backing: Some(v2::Backing {
                kind: Some(backing),
            }),
            constraint: Some(bounds(Some(min), Some(max))),
            declared_init: None,
            init: None,
            width: Some(v2::type_def::Width::FloatWidth(v2::FloatWidth::F64 as i32)),
        }),
    )
}

fn enum_set_decl(name: &str) -> v2::Decl {
    decl(
        name,
        0,
        v2::decl::Kind::EnumSetDef(v2::EnumSetDef {
            backing_enum: None,
            bits: vec![enum_value("A", 0), enum_value("B", 1)],
            width: v2::IntWidth::U8 as i32,
            open: false,
        }),
    )
}

/// The declarations every append case below can name: `Count` holds 0,
/// `Level` does not, `Gear` declares no zero member, `Mode` declares its zero
/// member second.
fn append_decls() -> Vec<v2::Decl> {
    vec![
        scalar("Count", bounds(Some("0"), Some("200")), v2::IntWidth::U8),
        scalar("Level", bounds(Some("1"), Some("10")), v2::IntWidth::U8),
        scalar("Below", bounds(Some("-10"), Some("-1")), v2::IntWidth::I8),
        unconstrained("Free", v2::IntWidth::I64),
        scalar("Even", stepped("-1.0", "1.0", "1.0"), v2::IntWidth::I8),
        scalar("Odd", stepped("-1.5", "1.5", "1.0"), v2::IntWidth::I8),
        enum_decl(
            "Gear",
            vec![enum_value("PARK", 1), enum_value("DRIVE", 2)],
            vec![],
        ),
        enum_decl(
            "Mode",
            vec![enum_value("ON", 1), enum_value("OFF", 0)],
            vec![],
        ),
        {
            let mut open_gear = enum_decl(
                "OpenGear",
                vec![enum_value("PARK", 1), enum_value("DRIVE", 2)],
                vec![],
            );
            if let Some(v2::decl::Kind::EnumDef(def)) = &mut open_gear.kind {
                def.open = true;
            }
            open_gear
        },
        enum_set_decl("Flags"),
        backed("Flag", v2::PrimitiveType::Boolean, None),
        float_scalar(
            "Ratio",
            v2::backing::Kind::Primitive(v2::PrimitiveType::Float as i32),
            "0.0",
            "1.0",
        ),
        float_scalar(
            "Upper",
            v2::backing::Kind::Primitive(v2::PrimitiveType::Float as i32),
            "0.5",
            "1.0",
        ),
        float_scalar(
            "Speed",
            v2::backing::Kind::Unit("km/h".to_string()),
            "0.0",
            "300.0",
        ),
        float_scalar(
            "Moving",
            v2::backing::Kind::Unit("km/h".to_string()),
            "10.0",
            "300.0",
        ),
        backed(
            "Label",
            v2::PrimitiveType::String,
            Some(v2::Constraint {
                len_min: Some(1),
                len_max: Some(64),
                ..bounds(None, None)
            }),
        ),
        backed(
            "Blob",
            v2::PrimitiveType::Bytes,
            Some(v2::Constraint {
                len_min: Some(1),
                len_max: Some(64),
                ..bounds(None, None)
            }),
        ),
        struct_decl("Inner", vec![field("x", 1, "Count")]),
        union_decl("Choice", vec![union_arm("count", 1, "Count")], false),
    ]
}

/// The verdict of appending `b : <appended>` to `struct S { a : Count }`,
/// over the declarations of [`append_decls`].
#[track_caller]
fn append_verdict(appended: v2::FieldType) -> Verdict {
    let old = decl_pkg(
        append_decls()
            .into_iter()
            .chain([struct_decl("S", vec![field("a", 1, "Count")])])
            .collect(),
    );
    let new = decl_pkg(
        append_decls()
            .into_iter()
            .chain([struct_decl(
                "S",
                vec![field("a", 1, "Count"), typed_field("b", 2, appended)],
            )])
            .collect(),
    );
    let report = diff_packages(&old, &new);
    let change = row(&report, Category::DeclAdded);
    assert_eq!(change.path, "veh.cluster/S/b");
    assert_eq!(
        report.verdict, change.verdict,
        "the append is the only change, so it is the report verdict: {:?}",
        report.changes
    );
    change.verdict
}

#[test]
fn an_appended_optional_field_is_compatible_whatever_its_type() {
    for name in [
        "Level", "Gear", "Label", "Blob", "Inner", "Choice", "Missing",
    ] {
        assert_eq!(
            append_verdict(optional(named(name))),
            Verdict::Compatible,
            "an appended `b : {name}?` reads as absent from an old payload"
        );
    }
    let array = kind(v2::field_type::Kind::Array(Box::new(v2::ArrayType {
        element: Some(Box::new(named("Count"))),
        min: 0,
        max: 4,
    })));
    assert_eq!(append_verdict(optional(array)), Verdict::Compatible);
}

#[test]
fn an_appended_scalar_whose_type_holds_zero_is_compatible() {
    for name in ["Count", "Free", "Even", "Flag", "Ratio", "Speed"] {
        assert_eq!(
            append_verdict(named(name)),
            Verdict::Compatible,
            "an absent `b : {name}` reads as 0, a legal value of its type"
        );
    }
    for primitive_type in [
        v2::PrimitiveType::Boolean,
        v2::PrimitiveType::Integer,
        v2::PrimitiveType::Float,
    ] {
        assert_eq!(
            append_verdict(primitive(primitive_type)),
            Verdict::Compatible,
            "an absent `b : {primitive_type:?}` reads as 0"
        );
    }
    assert_eq!(
        append_verdict(inline(bounds(Some("0"), Some("10")))),
        Verdict::Compatible,
        "an absent `b : integer [0..10]` reads as 0"
    );
}

/// `Odd` is `[-1.5..1.5 step 1.0]`: 0 lies inside the range and is not on its
/// grid -1.5, -0.5, 0.5, 1.5.
#[test]
fn an_appended_scalar_whose_type_excludes_zero_is_breaking() {
    for name in ["Level", "Below", "Odd", "Upper", "Moving"] {
        assert_eq!(
            append_verdict(named(name)),
            Verdict::Breaking,
            "an absent `b : {name}` is refused: 0 is not a legal value of its type"
        );
    }
    assert_eq!(
        append_verdict(inline(bounds(Some("1"), Some("10")))),
        Verdict::Breaking,
        "an absent `b : integer [1..10]` is refused"
    );
}

#[test]
fn an_appended_enum_follows_its_zero_member() {
    assert_eq!(
        append_verdict(named("Gear")),
        Verdict::Breaking,
        "an enum with no zero member refuses an absent field"
    );
    assert_eq!(
        append_verdict(named("Mode")),
        Verdict::Compatible,
        "an enum that declares a zero member, in any position, reads an absent field as it"
    );
}

/// Every integer is a value of an open enum, so an absent field reads as the
/// unknown value 0 even when no member is numbered 0.
#[test]
fn an_appended_open_enum_without_a_zero_member_is_compatible() {
    assert_eq!(append_verdict(named("OpenGear")), Verdict::Compatible);
}

/// An enum set at 0 is the empty set, which is always a legal value.
#[test]
fn an_appended_enum_set_is_compatible() {
    assert_eq!(append_verdict(named("Flags")), Verdict::Compatible);
}

#[test]
fn an_appended_string_or_bytes_field_is_breaking() {
    for name in ["Label", "Blob"] {
        assert_eq!(
            append_verdict(named(name)),
            Verdict::Breaking,
            "an absent `b : {name}` is an absent offset, which has no default"
        );
    }
    for primitive_type in [v2::PrimitiveType::String, v2::PrimitiveType::Bytes] {
        assert_eq!(
            append_verdict(primitive(primitive_type)),
            Verdict::Breaking,
            "an absent `b : {primitive_type:?}` has no default"
        );
    }
}

#[test]
fn an_appended_table_or_union_field_is_breaking() {
    for name in ["Inner", "Choice"] {
        assert_eq!(
            append_verdict(named(name)),
            Verdict::Breaking,
            "an absent `b : {name}` is an absent offset, which has no default"
        );
    }
}

#[test]
fn an_appended_collection_or_tuple_field_is_breaking() {
    let array = kind(v2::field_type::Kind::Array(Box::new(v2::ArrayType {
        element: Some(Box::new(named("Count"))),
        min: 0,
        max: 4,
    })));
    let map = kind(v2::field_type::Kind::Map(Box::new(v2::MapType {
        key: Some(Box::new(primitive(v2::PrimitiveType::String))),
        value: Some(Box::new(named("Count"))),
        min: 0,
        max: 4,
    })));
    let tuple = kind(v2::field_type::Kind::Tuple(v2::TupleType {
        fields: vec![v2::TupleField {
            name: "x".to_string(),
            r#type: Some(named("Count")),
        }],
    }));
    for (what, appended) in [("an array", array), ("a map", map), ("a tuple", tuple)] {
        assert_eq!(
            append_verdict(appended),
            Verdict::Breaking,
            "{what} absent from an old payload has no default, even with a minimum of 0"
        );
    }
}

/// A type the classifier cannot find is not read as legal at 0: unlisted is
/// breaking.
#[test]
fn an_appended_field_of_an_unresolved_type_is_breaking() {
    assert_eq!(append_verdict(named("Missing")), Verdict::Breaking);
}

/// A field typed from another package is judged by that package's
/// declaration, which [`diff_sets`](crate::diff_sets) holds and
/// [`diff_packages`] does not: over one package pair the type is unresolved,
/// and so breaking.
#[test]
fn an_appended_field_typed_from_another_package_is_judged_by_its_declaration() {
    let units = v2::Package {
        name: "veh.units".to_string(),
        decls: append_decls(),
        interfaces: Vec::new(),
        services: Vec::new(),
        retired: Vec::new(),
        unit: String::new(),
    };
    let body = |appended: &str| -> v2::Package {
        let mut members = vec![field("a", 1, "veh.units.Count")];
        if !appended.is_empty() {
            members.push(field("b", 2, appended));
        }
        decl_pkg(vec![struct_decl("S", members)])
    };
    for (appended, verdict) in [
        ("veh.units.Count", Verdict::Compatible),
        ("veh.units.Level", Verdict::Breaking),
        ("veh.units.Gear", Verdict::Breaking),
        ("veh.units.Flags", Verdict::Compatible),
    ] {
        let report = crate::diff_sets(&[units.clone(), body("")], &[units.clone(), body(appended)]);
        let change = row(&report, Category::DeclAdded);
        assert_eq!(change.verdict, verdict, "`b : {appended}` across packages");
    }
    assert_eq!(
        diff_packages(&body(""), &body("veh.units.Count")).verdict,
        Verdict::Breaking,
        "one package pair cannot resolve `veh.units.Count`"
    );
}

/// Two fields appended in one edit are judged each by its own type: the
/// classifier looks the appended field up by name, not by position.
#[test]
fn two_fields_appended_in_one_edit_are_judged_each_by_its_own_type() {
    for (first, second) in [("Level", "Count"), ("Count", "Level")] {
        let old = decl_pkg(
            append_decls()
                .into_iter()
                .chain([struct_decl("S", vec![field("a", 1, "Count")])])
                .collect(),
        );
        let new = decl_pkg(
            append_decls()
                .into_iter()
                .chain([struct_decl(
                    "S",
                    vec![
                        field("a", 1, "Count"),
                        field("b", 2, first),
                        field("c", 3, second),
                    ],
                )])
                .collect(),
        );
        let report = diff_packages(&old, &new);
        let verdict_of = |path: &str| {
            report
                .changes
                .iter()
                .find(|change| change.path == path)
                .map(|change| change.verdict)
        };
        let expected = |name: &str| {
            Some(if name == "Level" {
                Verdict::Breaking
            } else {
                Verdict::Compatible
            })
        };
        assert_eq!(
            verdict_of("veh.cluster/S/b"),
            expected(first),
            "`b : {first}`"
        );
        assert_eq!(
            verdict_of("veh.cluster/S/c"),
            expected(second),
            "`c : {second}`"
        );
    }
}

/// A field whose type is declared in the same edit is judged by the new
/// package's declaration: the old package does not hold the type at all.
#[test]
fn an_appended_field_whose_type_is_new_in_the_same_edit_is_judged_by_the_new_package() {
    for (fresh, verdict) in [
        (
            scalar("Fresh", bounds(Some("0"), Some("5")), v2::IntWidth::U8),
            Verdict::Compatible,
        ),
        (
            scalar("Fresh", bounds(Some("1"), Some("5")), v2::IntWidth::U8),
            Verdict::Breaking,
        ),
    ] {
        let old = decl_pkg(vec![
            scalar("Count", bounds(Some("0"), Some("200")), v2::IntWidth::U8),
            struct_decl("S", vec![field("a", 1, "Count")]),
        ]);
        let new = decl_pkg(vec![
            scalar("Count", bounds(Some("0"), Some("200")), v2::IntWidth::U8),
            fresh,
            struct_decl("S", vec![field("a", 1, "Count"), field("b", 2, "Fresh")]),
        ]);
        let report = diff_packages(&old, &new);
        let change = report
            .changes
            .iter()
            .find(|change| change.path == "veh.cluster/S/b")
            .expect("the appended field is reported");
        assert_eq!(change.verdict, verdict, "{:?}", report.changes);
    }
}

/// `diff_sets` resolves a type of another package against the **new**
/// snapshot's packages. Here the old `veh.units` declares `Count` over
/// `[1..10]` and the new one over `[0..10]`, so the old declaration would
/// give the opposite verdict.
#[test]
fn diff_sets_resolves_a_foreign_field_type_against_the_new_snapshot() {
    let units = |min: &str| v2::Package {
        name: "veh.units".to_string(),
        decls: vec![scalar(
            "Count",
            bounds(Some(min), Some("10")),
            v2::IntWidth::U8,
        )],
        interfaces: Vec::new(),
        services: Vec::new(),
        retired: Vec::new(),
        unit: String::new(),
    };
    let body = |appended: bool| -> v2::Package {
        let mut members = vec![field("a", 1, "veh.units.Count")];
        if appended {
            members.push(field("b", 2, "veh.units.Count"));
        }
        decl_pkg(vec![struct_decl("S", members)])
    };
    for (old_min, new_min, verdict) in [
        ("1", "0", Verdict::Compatible),
        ("0", "1", Verdict::Breaking),
    ] {
        let report = crate::diff_sets(
            &[units(old_min), body(false)],
            &[units(new_min), body(true)],
        );
        let change = report
            .changes
            .iter()
            .find(|change| change.path == "veh.cluster/S/b")
            .expect("the appended field is reported");
        assert_eq!(
            change.verdict, verdict,
            "`Count` from [{old_min}..10] to [{new_min}..10]: {:?}",
            report.changes
        );
    }
}

/// The classifier alone sees that `b` moved, so this is the module's own
/// documented worst case: "a false compatible ships a wire break".
///
/// `reserved 2` is written into the middle of the body, which pushes the
/// surviving `b` from ordinal 2 to 3 while `c` is appended at 4. The walk's
/// composite comparison is keyed on member names, so it reports that `c` was
/// added and, as `constraint_changed`, that a tombstone was added, and says
/// nothing about `b` moving. Without `appended_slot`'s surviving-member check the
/// addition reads as a clean append, although the field `b` now carries a
/// different wire ordinal.
///
/// The verdict is asserted on the report as well as on the change: the report
/// verdict is what the `ridl diff` facade turns into its exit code — breaking is
/// exit 1, compatible or identical is exit 0 (`run_diff` in
/// `crates/ridl/src/main.rs`, the contract of ADR-0008 decision 9).
#[test]
fn an_addition_that_moves_a_surviving_struct_field_is_breaking() {
    let old = decl_pkg(vec![struct_decl(
        "Frame",
        vec![field("a", 1, "Speed"), field("b", 2, "Speed")],
    )]);
    let new = decl_pkg(vec![struct_decl(
        "Frame",
        vec![
            field("a", 1, "Speed"),
            reserved_field(2),
            field("b", 3, "Speed"),
            field("c", 4, "Speed"),
        ],
    )]);

    let report = diff_packages(&old, &new);
    assert_eq!(
        report
            .changes
            .iter()
            .map(|c| c.category)
            .collect::<Vec<_>>(),
        [Category::DeclAdded, Category::ConstraintChanged],
        "the walk reports the added field and the added tombstone, and nothing \
         about b moving, got {:?}",
        report.changes
    );
    let added = row(&report, Category::DeclAdded);
    assert_eq!(added.path, "veh.cluster/Frame/c");
    assert_eq!(
        added.verdict,
        Verdict::Breaking,
        "b moved from ordinal 2 to 3, so the addition is not an append, got {:?}",
        report.changes
    );
    assert_eq!(
        report.verdict,
        Verdict::Breaking,
        "the report verdict is the exit code: this must be exit 1, got {:?}",
        report.changes
    );
}

/// The same guard over the other half of `appended_slot`: a retired ordinal is
/// never handed to a new member (typl §7.4). The tombstone lives in the *old*
/// body — deleting it and reusing ordinal 3 is what an author does by hand, and
/// the new body on its own looks perfectly legal.
#[test]
fn a_struct_field_taking_a_retired_ordinal_is_breaking() {
    let old = decl_pkg(vec![struct_decl(
        "Frame",
        vec![field("a", 1, "A"), field("b", 2, "B"), reserved_field(3)],
    )]);
    let new = decl_pkg(vec![struct_decl(
        "Frame",
        vec![field("a", 1, "A"), field("b", 2, "B"), field("c", 3, "C")],
    )]);
    assert_row(&old, &new, Category::DeclAdded, Verdict::Breaking);
}

/// The union body carries the same rule over its own `reserved` list.
#[test]
fn a_union_arm_taking_a_retired_ordinal_is_breaking() {
    let old = decl_pkg(vec![union_with_reserved(
        "U",
        vec![union_arm("a", 1, "A"), union_arm("b", 2, "B")],
        vec![3],
    )]);
    let new = decl_pkg(vec![union_with_reserved(
        "U",
        vec![
            union_arm("a", 1, "A"),
            union_arm("b", 2, "B"),
            union_arm("c", 3, "C"),
        ],
        vec![],
    )]);
    assert_row(&old, &new, Category::DeclAdded, Verdict::Breaking);
}

#[test]
fn a_struct_field_inserted_before_the_end_is_breaking() {
    let old = decl_pkg(vec![struct_decl(
        "S",
        vec![field("a", 1, "A"), field("b", 2, "B")],
    )]);
    let new = decl_pkg(vec![struct_decl(
        "S",
        vec![field("a", 1, "A"), field("x", 2, "X"), field("b", 3, "B")],
    )]);
    assert_row(&old, &new, Category::DeclAdded, Verdict::Breaking);
}

// ==========================================================================
// Metadata and inits.
// ==========================================================================

#[test]
fn a_doc_only_change_is_compatible() {
    let old = pkg(vec![signal("a", 1, "T")]);
    let mut new = old.clone();
    new.interfaces[0].interactions[0].doc = "the current road speed".to_string();
    assert_row(&old, &new, Category::DocOnly, Verdict::Compatible);
}

/// The interface-level twin of the case above. Each envelope field is exercised
/// on its own, because dropping a single term from the comparison drops that one
/// edit out of the report: an interface's `@deprecated` notice appearing or
/// changing is a migration-planning signal, and a diff that never mentions it
/// tells a reader the interface is unchanged.
#[test]
fn an_interface_envelope_change_is_doc_only_and_compatible() {
    let base = pkg(vec![signal("a", 1, "T")]);

    let mut documented = base.clone();
    documented.interfaces[0].doc = "the vehicle status interface".to_string();
    let report = diff_packages(&base, &documented);
    let change = row(&report, Category::DocOnly);
    assert_eq!(
        change.path, "veh.cluster/I",
        "the change is the interface's own, not an interaction's, got {:?}",
        report.changes
    );
    assert_eq!(change.verdict, Verdict::Compatible);

    let mut labelled = base.clone();
    labelled.interfaces[0].labels = vec!["cluster".to_string()];
    assert_row(&base, &labelled, Category::DocOnly, Verdict::Compatible);

    let mut deprecated = base.clone();
    deprecated.interfaces[0].deprecated = Some("use VehicleStatus2".to_string());
    assert_row(&base, &deprecated, Category::DocOnly, Verdict::Compatible);
}

/// And the service-level twin, which carries a third copy of the same
/// comparison.
#[test]
fn a_service_envelope_change_is_doc_only_and_compatible() {
    let base = service_pkg(vec![service_ref("Cluster", "I")]);

    let mut documented = base.clone();
    documented.services[0].doc = "the cluster service".to_string();
    assert_row(&base, &documented, Category::DocOnly, Verdict::Compatible);

    let mut labelled = base.clone();
    labelled.services[0].labels = vec!["cluster".to_string()];
    assert_row(&base, &labelled, Category::DocOnly, Verdict::Compatible);

    let mut deprecated = base.clone();
    deprecated.services[0].deprecated = Some("use Cluster2".to_string());
    assert_row(&base, &deprecated, Category::DocOnly, Verdict::Compatible);
}

// ==========================================================================
// Visibility.
//
// `internal` maps to the target's package-private mechanism (ADR-0002 §8), so
// narrowing deletes the declaration from every out-of-package consumer. The
// wire layout never moves, which is exactly why this was folded into the doc
// envelope and slipped through as compatible.
// ==========================================================================

/// An interaction published at `visibility`.
fn visible_signal(visibility: v2::Visibility) -> v2::Package {
    let mut package = pkg(vec![signal("a", 1, "T")]);
    package.interfaces[0].interactions[0].visibility = visibility as i32;
    package
}

/// An interface published at `visibility`.
fn visible_interface(visibility: v2::Visibility) -> v2::Package {
    let mut package = pkg(vec![signal("a", 1, "T")]);
    package.interfaces[0].visibility = visibility as i32;
    package
}

#[test]
fn narrowing_a_declaration_from_public_to_internal_is_breaking() {
    let old = visible_signal(v2::Visibility::Public);
    let new = visible_signal(v2::Visibility::Internal);
    assert_row(&old, &new, Category::VisibilityChanged, Verdict::Breaking);
    assert_eq!(
        diff_packages(&old, &new).verdict,
        Verdict::Breaking,
        "the report must gate, not just the change"
    );
}

#[test]
fn widening_a_declaration_from_internal_to_public_is_compatible() {
    let old = visible_signal(v2::Visibility::Internal);
    let new = visible_signal(v2::Visibility::Public);
    assert_row(&old, &new, Category::VisibilityChanged, Verdict::Compatible);
}

#[test]
fn narrowing_an_interface_from_public_to_internal_is_breaking() {
    let old = visible_interface(v2::Visibility::Public);
    let new = visible_interface(v2::Visibility::Internal);
    assert_row(&old, &new, Category::VisibilityChanged, Verdict::Breaking);
    assert_eq!(diff_packages(&old, &new).verdict, Verdict::Breaking);
}

#[test]
fn widening_an_interface_from_internal_to_public_is_compatible() {
    let old = visible_interface(v2::Visibility::Internal);
    let new = visible_interface(v2::Visibility::Public);
    assert_row(&old, &new, Category::VisibilityChanged, Verdict::Compatible);
}

/// Visibility no longer rides the doc envelope, so a visibility edit and a doc
/// edit are two separately classified changes rather than one `DocOnly`.
#[test]
fn a_visibility_change_is_not_reported_as_doc_only() {
    let old = visible_signal(v2::Visibility::Public);
    let new = visible_signal(v2::Visibility::Internal);
    let report = diff_packages(&old, &new);
    assert!(
        report
            .changes
            .iter()
            .all(|change| change.category != Category::DocOnly),
        "visibility must not hide inside the doc envelope, got {:?}",
        report.changes
    );
}

// ==========================================================================
// Tombstones without a name.
// ==========================================================================

/// A tombstone with no name — the `reserved 5` and `reserved "x"` forms both
/// lower to `Reserved { name: None }` — still holds its ordinal. Dropping it
/// from the slot list made the freed ordinal look unused, so a new interaction
/// taking it classified as a clean append.
fn nameless_reserved(ordinal: u32) -> v2::Decl {
    v2::Decl {
        limit: None,
        name: String::new(),
        visibility: v2::Visibility::Unspecified as i32,
        is_error: false,
        doc: String::new(),
        labels: Vec::new(),
        deprecated: None,
        ordinal,
        kind: Some(v2::decl::Kind::ReservedSlot(v2::Reserved {
            ordinal,
            name: None,
            value: None,
        })),
        links: Vec::new(),
        see: Vec::new(),
        since: Vec::new(),
    }
}

#[test]
fn reusing_the_ordinal_of_a_nameless_tombstone_is_breaking() {
    let old = pkg(vec![signal("a", 1, "T"), nameless_reserved(2)]);
    let new = pkg(vec![signal("a", 1, "T"), signal("c", 2, "T")]);

    let report = diff_packages(&old, &new);
    let appended = row(&report, Category::InteractionAppended);
    assert_eq!(appended.path, "veh.cluster/I/c");
    assert_eq!(
        appended.verdict,
        Verdict::Breaking,
        "a name-less tombstone still reserves ordinal 2, got {:?}",
        report.changes
    );
    assert_eq!(report.verdict, Verdict::Breaking);
}

/// The control for the case above: the same reuse against a *named* tombstone
/// was already breaking and must stay so.
#[test]
fn reusing_the_ordinal_of_a_named_tombstone_is_breaking() {
    let old = pkg(vec![signal("a", 1, "T"), reserved("b", 2)]);
    let new = pkg(vec![signal("a", 1, "T"), signal("c", 2, "T")]);

    let report = diff_packages(&old, &new);
    assert_eq!(
        row(&report, Category::InteractionAppended).verdict,
        Verdict::Breaking
    );
    assert_eq!(report.verdict, Verdict::Breaking);
}

/// And the control in the other direction: a name-less tombstone must not turn
/// an honest append into a false breaking. `c` takes a fresh ordinal above it.
fn nameless_tombstone_case() -> (v2::Package, v2::Package) {
    (
        pkg(vec![signal("a", 1, "T"), nameless_reserved(2)]),
        pkg(vec![
            signal("a", 1, "T"),
            nameless_reserved(2),
            signal("c", 3, "T"),
        ]),
    )
}

#[test]
fn appending_past_a_nameless_tombstone_is_still_compatible() {
    let (old, new) = nameless_tombstone_case();
    assert_row(
        &old,
        &new,
        Category::InteractionAppended,
        Verdict::Compatible,
    );
}

#[test]
fn an_init_change_is_breaking() {
    let with_init = |init: &str| {
        pkg(vec![decl(
            "a",
            1,
            v2::decl::Kind::SignalDef(v2::SignalDef {
                payload: "T".to_string(),
                declared_init: Some(init.to_string()),
                init: None,
                timing: Some(range(Some("10000"), Some("100000"))),
                family: ridl_ir::v2::Family::Dispatch as i32,
            }),
        )])
    };
    let old = with_init("0");
    let new = with_init("1");
    assert_row(&old, &new, Category::InitChanged, Verdict::Breaking);
}

/// The init of a *named type*, which the walk emits from `diff_type_def` — a
/// different site from the signal init above, and the one a consumer reads as
/// the pre-publish value of every field of that type.
#[test]
fn a_type_init_change_is_breaking() {
    let old = decl_pkg(vec![scalar_with_init("Speed", v2::IntWidth::U16, "10.0")]);
    let new = decl_pkg(vec![scalar_with_init("Speed", v2::IntWidth::U16, "20.0")]);
    assert_row(&old, &new, Category::InitChanged, Verdict::Breaking);
}

// ==========================================================================
// `--explain` coverage.
// ==========================================================================

/// Every category the report can print has a rule row, and every row names its
/// verdicts — `--explain` is the CI-facing documentation of record, so a
/// category added without a row would leave a reader with nothing.
///
/// This iterates `CATEGORIES`, and since ADR-0008 decision 21 `CATEGORIES` is
/// generated from the `Category` declaration by `declare_categories!` rather
/// than maintained beside it, so iterating it is iterating every variant. The
/// companion test that used to check that claim — one list of names expanded
/// into an exhaustive `match` and an array, asserted to agree with `CATEGORIES`
/// — is gone: it compared `CATEGORIES` against a list inside the test, which is
/// exactly the shadow the generated array removes.
///
/// What is still not proved: rustc forces *an* arm in `classify`, `explain`, and
/// `category_word` for a new variant, not the right one. The assertions below
/// catch a rule row with no verdict in it and a word that does not round-trip;
/// they do not catch a row that describes the wrong rule, or a `classify` arm
/// that silently answers compatible.
#[test]
fn every_category_has_a_rule_row_naming_its_verdicts() {
    for category in crate::CATEGORIES {
        let word = crate::category_word(category);
        let text = super::explain(category);
        assert!(
            text.contains("compatible") || text.contains("breaking"),
            "{word} has no verdict in its rule row: {text}"
        );
        assert_eq!(
            super::category_from_word(word),
            Some(category),
            "{word} must round-trip through category_from_word"
        );
    }
}

/// An always-breaking category composes too: its verdict ends the history.
#[test]
fn only_an_opening_and_a_lowered_count_do_not_compose() {
    for category in crate::CATEGORIES {
        assert_eq!(
            !category.compatible_changes_compose(),
            matches!(
                category,
                Category::EnumOpened | Category::NestedCountLowered
            ),
            "{}",
            crate::category_word(category)
        );
    }
}

#[test]
fn the_limit_changed_rule_row_says_breaking_and_never_compatible() {
    let text = super::explain(Category::LimitChanged);
    assert!(
        text.contains("  breaking    a limit raised, lowered, added where none was, or removed"),
        "{text}"
    );
    assert!(!text.contains("compatible"), "{text}");
}

#[test]
fn an_unknown_category_word_has_no_rule_row() {
    assert_eq!(super::category_from_word("no_such_category"), None);
}

/// A package passed to [`diff_sets_in`](crate::diff_sets_in) as context — the
/// `ridl` CLI passes the built-in `ridl.std`, which no snapshot carries —
/// resolves an appended field's type without being compared. Without it the
/// type is unresolved, and a type the diff cannot resolve is breaking.
#[test]
fn a_context_package_resolves_an_appended_field_type() {
    let std = v2::Package {
        name: "ridl.std".to_string(),
        decls: vec![
            scalar(
                "Timestamp",
                bounds(Some("0"), Some("9223372036854775807")),
                v2::IntWidth::I64,
            ),
            backed(
                "Label",
                v2::PrimitiveType::String,
                Some(v2::Constraint {
                    len_min: Some(1),
                    len_max: Some(64),
                    ..bounds(None, None)
                }),
            ),
        ],
        interfaces: Vec::new(),
        services: Vec::new(),
        retired: Vec::new(),
        unit: String::new(),
    };
    let body = |appended: Option<&str>| -> v2::Package {
        let mut members = vec![field("a", 1, "ridl.std.Timestamp")];
        if let Some(appended) = appended {
            members.push(field("b", 2, appended));
        }
        decl_pkg(vec![struct_decl("S", members)])
    };
    for (appended, with_context) in [
        ("ridl.std.Timestamp", Verdict::Compatible),
        ("ridl.std.Label", Verdict::Breaking),
    ] {
        let old = [body(None)];
        let new = [body(Some(appended))];
        let report = crate::diff_sets_in(&old, &new, std::slice::from_ref(&std));
        assert_eq!(
            row(&report, Category::DeclAdded).verdict,
            with_context,
            "`b : {appended}` with `ridl.std` as context"
        );
        assert_eq!(
            report.changes.len(),
            1,
            "a context package is not compared: {:?}",
            report.changes
        );
        let report = crate::diff_sets(&old, &new);
        assert_eq!(
            row(&report, Category::DeclAdded).verdict,
            Verdict::Breaking,
            "`b : {appended}` with no context is unresolved"
        );
    }
}

#[test]
fn a_lowered_stepped_minimum_that_moves_the_grid_is_breaking() {
    for (old_min, new_min, step) in [
        ("1.0", "0.5", "1.0"),
        ("1.00", "0.6", "0.25"),
        ("0.1", "-0.1", "0.3"),
        ("-0.1", "-0.2", "0.2"),
        (
            "1000000000000000000000000000000.1",
            "1000000000000000000000000000000.0",
            "0.2",
        ),
    ] {
        let make = |min: &str| {
            let mut constraint = bounds(Some(min), None);
            constraint.step = Some(step.to_string());
            constraint
        };
        let (old, new) = constraint_case(make(old_min), make(new_min));
        assert_row(&old, &new, Category::ConstraintChanged, Verdict::Breaking);
    }
}

#[test]
fn a_lowered_stepped_minimum_on_the_same_grid_is_compatible() {
    for (old_min, new_min, step) in [
        ("1.0", "0.0", "0.5"),
        ("-0.1", "-0.3", "0.2"),
        ("1.00", "0.5", "0.25"),
        ("0.1", "-0.2", "0.3"),
        (
            "1000000000000000000000000000000.2",
            "1000000000000000000000000000000.0",
            "0.2",
        ),
    ] {
        let make = |min: &str| {
            let mut constraint = bounds(Some(min), None);
            constraint.step = Some(step.to_string());
            constraint
        };
        let (old, new) = constraint_case(make(old_min), make(new_min));
        assert_row(&old, &new, Category::ConstraintChanged, Verdict::Compatible);
    }
}

#[test]
fn a_lowered_minimum_length_is_compatible() {
    let length = |min: u64| {
        let mut constraint = bounds(None, None);
        constraint.len_min = Some(min);
        constraint.len_max = Some(20);
        constraint
    };
    let (old, new) = constraint_case(length(10), length(5));
    assert_row(&old, &new, Category::ConstraintChanged, Verdict::Compatible);
}

#[test]
fn removing_a_stepped_minimum_uses_zero_as_the_new_origin() {
    for (min, verdict) in [("1.0", Verdict::Compatible), ("1.1", Verdict::Breaking)] {
        let mut before = bounds(Some(min), None);
        before.step = Some("0.5".to_string());
        let mut after = before.clone();
        after.min = None;
        let (old, new) = constraint_case(before, after);
        assert_row(&old, &new, Category::ConstraintChanged, verdict);
    }
}

#[test]
fn unreadable_or_invalid_shifted_grids_fail_closed() {
    for (min, step) in [
        ("1e0", "0.5"),
        ("1.0", "0"),
        ("1.0", "-0.5"),
        ("1.0", "bad"),
    ] {
        let mut before = bounds(Some(min), None);
        before.step = Some(step.to_string());
        let mut after = before.clone();
        after.min = Some("-1.0".to_string());
        let (old, new) = constraint_case(before, after);
        assert_row(&old, &new, Category::ConstraintChanged, Verdict::Breaking);
    }
}

#[test]
fn removing_an_unreadable_stepped_origin_is_breaking() {
    let mut before = bounds(Some("1e0"), None);
    before.step = Some("0.5".to_string());
    let mut after = before.clone();
    after.min = None;
    let (old, new) = constraint_case(before, after);
    assert_row(&old, &new, Category::ConstraintChanged, Verdict::Breaking);
}

/// The input of [`absence_refused`](crate::absence_refused) over a workspace of
/// two packages: the struct `S` is in the second one, so a lookup that takes
/// the first package finds nothing, and its field types come from `ridl.std`,
/// which only the context holds.
fn absence_workspace() -> (Vec<v2::Package>, Vec<v2::Package>) {
    let package = |name: &str, decls: Vec<v2::Decl>| v2::Package {
        name: name.to_string(),
        decls,
        interfaces: Vec::new(),
        services: Vec::new(),
        retired: Vec::new(),
        unit: String::new(),
    };
    let std = package(
        "ridl.std",
        vec![
            scalar(
                "Timestamp",
                bounds(Some("0"), Some("9223372036854775807")),
                v2::IntWidth::I64,
            ),
            backed(
                "Label",
                v2::PrimitiveType::String,
                Some(v2::Constraint {
                    len_min: Some(1),
                    len_max: Some(64),
                    ..bounds(None, None)
                }),
            ),
        ],
    );
    let first = package(
        "first",
        vec![struct_decl(
            "Other",
            vec![field("label", 1, "ridl.std.Label")],
        )],
    );
    let second = package(
        "second",
        vec![
            struct_decl(
                "S",
                vec![
                    field("at", 1, "ridl.std.Timestamp"),
                    field("label", 2, "ridl.std.Label"),
                ],
            ),
            union_decl("U", vec![union_arm("x", 1, "ridl.std.Label")], false),
        ],
    );
    (vec![first, second], vec![std])
}

/// The package is looked up by name, not taken as the first of the set: the
/// struct `S` is in the second package, and each package answers for its own
/// containers only.
#[test]
fn absence_refused_reads_the_struct_of_the_named_package() {
    let (set, context) = absence_workspace();
    assert!(crate::absence_refused(
        &set, &context, "second", "S", "label"
    ));
    assert!(!crate::absence_refused(&set, &context, "second", "S", "at"));
    assert!(crate::absence_refused(
        &set, &context, "first", "Other", "label"
    ));
    assert!(!crate::absence_refused(
        &set, &context, "first", "S", "label"
    ));
    assert!(!crate::absence_refused(
        &set, &context, "missing", "S", "label"
    ));
}

/// A package in `context` resolves a field type without being compared. With
/// no context `ridl.std.Timestamp` is unresolved and reads as refused, which
/// is what the desk check would report if it passed no `ridl.std`.
#[test]
fn absence_refused_resolves_a_field_type_through_the_context() {
    let (set, context) = absence_workspace();
    assert!(!crate::absence_refused(&set, &context, "second", "S", "at"));
    assert!(crate::absence_refused(&set, &[], "second", "S", "at"));
}

/// Only a struct has an absent-field rule. A union arm, or a name that no
/// declaration of the package holds, is not refused, although the type the arm
/// names would be refused as a struct field.
#[test]
fn absence_refused_is_false_for_a_container_that_is_not_a_struct() {
    let (set, context) = absence_workspace();
    assert!(!crate::absence_refused(&set, &context, "second", "U", "x"));
    assert!(!crate::absence_refused(
        &set, &context, "second", "Missing", "x"
    ));
}

mod constraint_direction {
    use super::*;

    fn pair(interactions: Vec<v2::Decl>, drop: bool) -> (v2::Package, v2::Package) {
        let mut old = pkg(interactions);
        old.decls = vec![scalar(
            "S",
            bounds(Some("10"), Some("100")),
            v2::IntWidth::U16,
        )];
        let mut new = old.clone();
        new.decls[0] = if drop {
            unconstrained("S", v2::IntWidth::U16)
        } else {
            scalar("S", bounds(Some("0"), Some("200")), v2::IntWidth::U16)
        };
        (old, new)
    }

    fn check(mut interactions: Vec<v2::Decl>, expected: Verdict) {
        // A breaking expectation adds a send-only control so that received
        // uses and unreached types exercise different cases.
        if expected == Verdict::Breaking && !interactions.is_empty() {
            interactions.push(command(
                "controlSend",
                100,
                vec![param("v", named("S"))],
                vec![],
            ));
        }
        for drop in [false, true] {
            let (old, new) = pair(interactions.clone(), drop);
            assert_row(&old, &new, Category::ConstraintChanged, expected);
            assert_row(&new, &old, Category::ConstraintChanged, Verdict::Breaking);
        }
    }

    #[test]
    fn two_scalars_of_one_package_are_judged_apart() {
        // Both rows of one comparison share a scope, so a verdict kept per
        // scope instead of per declaration would give both rows one answer.
        let mut old = pkg(vec![
            command("send", 1, vec![param("v", named("S"))], vec![]),
            signal("read", 2, "R"),
        ]);
        old.decls = vec![
            scalar("S", bounds(Some("10"), Some("100")), v2::IntWidth::U16),
            scalar("R", bounds(Some("10"), Some("100")), v2::IntWidth::U16),
        ];
        let mut new = old.clone();
        new.decls = vec![
            scalar("S", bounds(Some("0"), Some("200")), v2::IntWidth::U16),
            scalar("R", bounds(Some("0"), Some("200")), v2::IntWidth::U16),
        ];
        let report = diff_packages(&old, &new);
        let verdict_of = |name: &str| {
            report
                .changes
                .iter()
                .find(|c| c.category == Category::ConstraintChanged && c.path.ends_with(name))
                .unwrap_or_else(|| panic!("no constraint row for {name}"))
                .verdict
        };
        assert_eq!(verdict_of("/S"), Verdict::Compatible);
        assert_eq!(verdict_of("/R"), Verdict::Breaking);
    }

    #[test]
    fn signal_received() {
        check(vec![signal("read", 1, "S")], Verdict::Breaking);
    }
    #[test]
    fn event_received() {
        check(vec![event("read", 1, "S")], Verdict::Breaking);
    }
    #[test]
    fn fixed_received() {
        check(
            vec![decl(
                "read",
                1,
                v2::decl::Kind::FixedDef(v2::FixedDef {
                    payload: Some(named("S")),
                }),
            )],
            Verdict::Breaking,
        );
    }
    #[test]
    fn query_reply_received() {
        check(
            vec![query("read", 1, vec![], value_return("S"), vec![])],
            Verdict::Breaking,
        );
    }
    #[test]
    fn fallible_ok_received() {
        check(
            vec![query(
                "read",
                1,
                vec![],
                fallible_return("S", "Other"),
                vec![],
            )],
            Verdict::Breaking,
        );
    }
    #[test]
    fn fallible_err_received_even_when_sent() {
        check(
            vec![
                command("send", 1, vec![param("v", named("S"))], vec![]),
                query("read", 2, vec![], fallible_return("Other", "S"), vec![]),
            ],
            Verdict::Breaking,
        );
    }
    #[test]
    fn command_send_only() {
        check(
            vec![command("send", 1, vec![param("v", named("S"))], vec![])],
            Verdict::Compatible,
        );
    }
    #[test]
    fn query_send_only() {
        check(
            vec![query(
                "send",
                1,
                vec![param("v", named("S"))],
                value_return("Other"),
                vec![],
            )],
            Verdict::Compatible,
        );
    }
    #[test]
    fn stream_parameter_send_only() {
        check(
            vec![command("send", 1, vec![param("v", stream("S"))], vec![])],
            Verdict::Compatible,
        );
    }
    #[test]
    fn both_directions() {
        check(
            vec![
                command("send", 1, vec![param("v", named("S"))], vec![]),
                signal("read", 2, "S"),
            ],
            Verdict::Breaking,
        );
    }
    #[test]
    fn unreached() {
        check(vec![], Verdict::Breaking);
    }

    #[test]
    fn nested_received_overrides_direct_send() {
        let array = v2::FieldType {
            kind: Some(v2::field_type::Kind::Array(Box::new(v2::ArrayType {
                element: Some(Box::new(named("Choice"))),
                min: 0,
                max: 4,
            }))),
            ..Default::default()
        };
        let (mut old, mut new) = pair(
            vec![
                command("send", 1, vec![param("v", named("S"))], vec![]),
                query(
                    "read",
                    2,
                    vec![],
                    v2::ReturnType {
                        kind: Some(v2::return_type::Kind::Value(array)),
                    },
                    vec![],
                ),
            ],
            false,
        );
        for p in [&mut old, &mut new] {
            p.decls
                .push(struct_decl("Record", vec![field("value", 1, "S")]));
            p.decls.push(union_decl(
                "Choice",
                vec![union_arm("record", 1, "Record")],
                false,
            ));
        }
        assert_row(&old, &new, Category::ConstraintChanged, Verdict::Breaking);
    }

    #[test]
    fn tuple_optional_map_and_stream_replies_are_received() {
        let map = v2::FieldType {
            kind: Some(v2::field_type::Kind::Map(Box::new(v2::MapType {
                key: Some(Box::new(named("Other"))),
                value: Some(Box::new(named("S"))),
                ..Default::default()
            }))),
            optional: true,
        };
        let tuple = v2::FieldType {
            kind: Some(v2::field_type::Kind::Tuple(v2::TupleType {
                fields: vec![v2::TupleField {
                    r#type: Some(map),
                    ..Default::default()
                }],
            })),
            ..Default::default()
        };
        for reply in [tuple, stream("S")] {
            check(
                vec![
                    command("send", 1, vec![param("v", named("S"))], vec![]),
                    query(
                        "read",
                        2,
                        vec![],
                        v2::ReturnType {
                            kind: Some(v2::return_type::Kind::Value(reply)),
                        },
                        vec![],
                    ),
                ],
                Verdict::Breaking,
            );
        }
    }

    #[test]
    fn compared_package_scope() {
        let (old, new) = pair(
            vec![command("send", 1, vec![param("v", named("S"))], vec![])],
            false,
        );
        let mut consumer = pkg(vec![signal("read", 1, "veh.cluster.S")]);
        consumer.name = "consumer".into();
        let report = crate::diff_sets(&[old, consumer.clone()], &[new, consumer]);
        assert_eq!(
            row(&report, Category::ConstraintChanged).verdict,
            Verdict::Breaking
        );
    }

    #[test]
    fn direct_classify_uses_only_the_listed_package() {
        let (old, new) = pair(
            vec![command("send", 1, vec![param("v", named("S"))], vec![])],
            false,
        );
        let mut consumer = pkg(vec![signal("read", 1, "veh.cluster.S")]);
        consumer.name = "consumer".into();
        let report = crate::diff_sets(&[old.clone(), consumer.clone()], &[new.clone(), consumer]);
        let change = row(&report, Category::ConstraintChanged);
        assert_eq!(change.verdict, Verdict::Breaking);
        assert_eq!(crate::classify(change, &old, &new), Verdict::Compatible);
    }

    #[test]
    fn qualified_remote_name_ignores_a_local_bare_name() {
        let (mut before, mut after) = pair(vec![], false);
        before.name = "dep".into();
        after.name = "dep".into();
        let mut local = pkg(vec![signal("read", 1, "dep.S")]);
        local.decls = vec![scalar("S", bounds(None, None), v2::IntWidth::I32)];
        let report =
            crate::diff_refs_with_contexts(&[&local], &[&local], &[&before], &[&after], &[])
                .unwrap();
        assert_eq!(report.changes.len(), 1, "{report:?}");
        let change = row(&report, Category::ConstraintChanged);
        assert_eq!(change.path, "veh.cluster/I/read");
        assert_eq!(change.before.as_deref(), Some("dep.S: [min=10 max=100]"));
        assert_eq!(change.verdict, Verdict::Breaking);
    }

    #[test]
    fn unreached_remote_narrowing_has_no_row() {
        let (mut after, mut before) = pair(vec![], false);
        before.name = "dep".into();
        after.name = "dep".into();
        let mut local = pkg(vec![signal("read", 1, "Other")]);
        local.decls = vec![scalar("Other", bounds(None, None), v2::IntWidth::I32)];
        let report =
            crate::diff_refs_with_contexts(&[&local], &[&local], &[&before], &[&after], &[])
                .unwrap();
        assert!(report.changes.is_empty(), "{report:?}");
    }

    #[test]
    fn missing_remote_constraint_context_has_no_row() {
        let (mut before, mut after) = pair(vec![], false);
        before.name = "dep".into();
        after.name = "dep".into();
        let local = pkg(vec![signal("read", 1, "dep.S")]);
        for (old, new) in [(&[][..], &[&after][..]), (&[&before][..], &[][..])] {
            let report =
                crate::diff_refs_with_contexts(&[&local], &[&local], old, new, &[]).unwrap();
            assert!(report.changes.is_empty(), "{report:?}");
        }
    }

    #[test]
    fn remote_nested_constraint_reports_once_per_interaction_and_declaration() {
        let (mut before, mut after) = pair(vec![], false);
        before.name = "dep".into();
        after.name = "dep".into();
        let mut local = pkg(vec![
            command("send", 1, vec![param("v", named("dep.S"))], vec![]),
            query(
                "read",
                2,
                vec![param("v", named("dep.S"))],
                value_return("Record"),
                vec![],
            ),
        ]);
        local.decls = vec![struct_decl(
            "Record",
            vec![field("a", 1, "dep.S"), field("b", 2, "dep.S")],
        )];
        let report =
            crate::diff_refs_with_contexts(&[&local], &[&local], &[&before], &[&after], &[])
                .unwrap();
        assert_eq!(report.changes.len(), 2, "{report:?}");
        for (change, path) in report
            .changes
            .iter()
            .zip(["veh.cluster/I/read", "veh.cluster/I/send"])
        {
            assert_eq!(change.path, path);
            assert_eq!(change.category, Category::ConstraintChanged);
            assert_eq!(change.verdict, Verdict::Breaking);
            assert_eq!(change.before.as_deref(), Some("dep.S: [min=10 max=100]"));
            assert_eq!(change.after.as_deref(), Some("dep.S: [min=0 max=200]"));
        }
    }

    #[test]
    fn remote_constraint_survives_a_frozen_interface_rename() {
        let (mut before, mut after) = pair(vec![], false);
        before.name = "dep".into();
        after.name = "dep".into();
        let mut old = pkg(vec![signal("read", 1, "dep.S")]);
        old.interfaces[0].number = 7;
        let mut new = old.clone();
        new.interfaces[0].name = "J".into();
        let report =
            crate::diff_refs_with_contexts(&[&old], &[&new], &[&before], &[&after], &[]).unwrap();
        let change = row(&report, Category::ConstraintChanged);
        assert_eq!(change.path, "veh.cluster/J/read");
        assert_eq!(change.verdict, Verdict::Breaking);
        assert_eq!(report.changes.len(), 2, "{report:?}");
        assert_eq!(
            row(&report, Category::InterfaceRenamed).verdict,
            Verdict::Compatible
        );
    }

    #[test]
    fn retyped_remote_uses_have_no_scalar_change_rows() {
        for received in [false, true] {
            let mut before = decl_pkg(vec![
                scalar("S", bounds(Some("0"), Some("100")), v2::IntWidth::U8),
                unconstrained("Other", v2::IntWidth::U16),
            ]);
            before.name = "dep".into();
            let mut after = before.clone();
            after.decls[0] = scalar("S", bounds(Some("0"), Some("300")), v2::IntWidth::U16);
            let consumer = |ty| {
                pkg(vec![if received {
                    signal("value", 1, ty)
                } else {
                    command("value", 1, vec![param("v", named(ty))], vec![])
                }])
            };
            let old = consumer("dep.S");
            let new = consumer("dep.Other");
            let report =
                crate::diff_refs_with_contexts(&[&old], &[&new], &[&before], &[&after], &[])
                    .unwrap();
            assert!(
                report.changes.iter().any(|change| change.category
                    == if received {
                        Category::PayloadChanged
                    } else {
                        Category::ParamsChanged
                    }),
                "{report:?}"
            );
            for category in [Category::ConstraintChanged, Category::WidthChanged] {
                assert!(
                    !report.changes.iter().any(|change| {
                        change.category == category
                            && change.path == "veh.cluster/I/value"
                            && change
                                .before
                                .as_deref()
                                .is_some_and(|value| value.starts_with("dep.S: "))
                    }),
                    "retyped received={received}: {report:?}"
                );
            }
        }
    }

    #[test]
    fn remote_scalar_rows_use_the_new_consumer_package() {
        let (mut before, mut after) = pair(vec![], false);
        before.name = "dep".into();
        after.name = "dep".into();
        let Some(v2::decl::Kind::TypeDef(def)) = &mut after.decls[0].kind else {
            unreachable!()
        };
        def.width = Some(v2::type_def::Width::IntWidth(v2::IntWidth::U32 as i32));
        let mut old = pkg(vec![signal("read", 1, "dep.S")]);
        old.unit = "consumer".into();
        old.interfaces[0].number = 7;
        let mut new = old.clone();
        new.name = "consumer.renamed".into();
        let report =
            crate::diff_refs_with_contexts(&[&old], &[&new], &[&before], &[&after], &[]).unwrap();
        for category in [Category::ConstraintChanged, Category::WidthChanged] {
            let change = row(&report, category);
            assert_eq!(change.path, "consumer.renamed/I/read");
            assert_eq!(change.verdict, Verdict::Breaking);
        }
    }

    #[test]
    fn remote_constraint_pairs_an_inline_service_shape() {
        let (mut before, mut after) = pair(vec![], false);
        before.name = "dep".into();
        after.name = "dep".into();
        let mut local = decl_pkg(vec![]);
        local.services.push(v2::Service {
            name: "veh.cluster.Readings".into(),
            shapes: vec![v2::ServiceShape {
                kind: Some(v2::service_shape::Kind::Inline(interface(
                    "",
                    vec![signal("read", 1, "dep.S")],
                ))),
            }],
            ..Default::default()
        });
        let report =
            crate::diff_refs_with_contexts(&[&local], &[&local], &[&before], &[&after], &[])
                .unwrap();
        assert_eq!(report.changes.len(), 1, "{report:?}");
        let change = row(&report, Category::ConstraintChanged);
        assert_eq!(change.path, "veh.cluster/veh.cluster.Readings/read");
        assert_eq!(change.verdict, Verdict::Breaking);
    }

    #[test]
    fn remote_scalar_width_and_backing_changes_break_send_only_uses() {
        for received in [false, true] {
            for backing_only in [false, true] {
                let mut before = decl_pkg(vec![scalar(
                    "S",
                    bounds(Some("0"), Some("100")),
                    v2::IntWidth::U8,
                )]);
                before.name = "dep".into();
                let mut after = before.clone();
                let Some(v2::decl::Kind::TypeDef(def)) = &mut after.decls[0].kind else {
                    unreachable!()
                };
                if backing_only {
                    def.backing = Some(v2::Backing {
                        kind: Some(v2::backing::Kind::Unit("m".into())),
                    });
                } else {
                    def.constraint = Some(bounds(Some("0"), Some("300")));
                    def.width = Some(v2::type_def::Width::IntWidth(v2::IntWidth::U16 as i32));
                }
                let interaction = if received {
                    signal("read", 1, "dep.S")
                } else {
                    command(
                        "send",
                        1,
                        vec![param("a", named("dep.S")), param("b", named("dep.S"))],
                        vec![],
                    )
                };
                let local = pkg(vec![interaction]);
                let report = crate::diff_refs_with_contexts(
                    &[&local],
                    &[&local],
                    &[&before],
                    &[&after],
                    &[],
                )
                .unwrap();
                let change = row(&report, Category::WidthChanged);
                assert_eq!(
                    change.path,
                    if received {
                        "veh.cluster/I/read"
                    } else {
                        "veh.cluster/I/send"
                    }
                );
                assert_eq!(change.verdict, Verdict::Breaking);
                assert_eq!(change.before.as_deref(), Some("dep.S: integer u8"));
                assert_eq!(
                    change.after.as_deref(),
                    Some(if backing_only {
                        "dep.S: m u8"
                    } else {
                        "dep.S: integer u16"
                    })
                );
                assert_eq!(
                    report
                        .changes
                        .iter()
                        .filter(|c| matches!(
                            c.category,
                            Category::WidthChanged | Category::ConstraintChanged
                        ))
                        .count(),
                    if backing_only { 1 } else { 2 },
                    "{report:?}"
                );
                if !backing_only {
                    assert_eq!(
                        row(&report, Category::ConstraintChanged).verdict,
                        if received {
                            Verdict::Breaking
                        } else {
                            Verdict::Compatible
                        }
                    );
                }
            }
        }
    }

    #[test]
    fn one_consumer_path_reports_each_changed_remote_scalar() {
        let mut before = decl_pkg(vec![
            scalar("S", bounds(Some("0"), Some("100")), v2::IntWidth::U16),
            scalar("T", bounds(Some("0"), Some("100")), v2::IntWidth::U16),
        ]);
        before.name = "dep".into();
        let mut after = before.clone();
        for decl in &mut after.decls {
            let Some(v2::decl::Kind::TypeDef(def)) = &mut decl.kind else {
                unreachable!()
            };
            def.constraint = Some(bounds(Some("0"), Some("200")));
        }
        let local = pkg(vec![command(
            "send",
            1,
            vec![param("s", named("dep.S")), param("t", named("dep.T"))],
            vec![],
        )]);
        let report =
            crate::diff_refs_with_contexts(&[&local], &[&local], &[&before], &[&after], &[])
                .unwrap();
        assert_eq!(report.changes.len(), 2, "{report:?}");
        for (change, before) in report
            .changes
            .iter()
            .zip(["dep.S: [min=0 max=100]", "dep.T: [min=0 max=100]"])
        {
            assert_eq!(change.path, "veh.cluster/I/send");
            assert_eq!(change.category, Category::ConstraintChanged);
            assert_eq!(change.verdict, Verdict::Compatible);
            assert_eq!(change.before.as_deref(), Some(before));
        }
    }

    #[test]
    fn local_scalar_changes_have_no_remote_consumer_row() {
        let (old, new) = pair(vec![signal("read", 1, "S")], false);
        let report = crate::diff_refs_with_contexts(&[&old], &[&new], &[], &[], &[]).unwrap();
        assert_eq!(report.changes.len(), 1, "{report:?}");
        let change = &report.changes[0];
        assert_eq!(change.path, "veh.cluster/S");
        assert_eq!(change.category, Category::ConstraintChanged);
        assert_eq!(change.verdict, Verdict::Breaking);
        assert_eq!(change.before.as_deref(), Some("[min=10 max=100]"));
    }

    #[test]
    fn received_map_keys_override_send_only_uses() {
        let map = v2::FieldType {
            kind: Some(v2::field_type::Kind::Map(Box::new(v2::MapType {
                key: Some(Box::new(named("S"))),
                value: Some(Box::new(named("Other"))),
                ..Default::default()
            }))),
            ..Default::default()
        };
        check(
            vec![query(
                "read",
                1,
                vec![],
                v2::ReturnType {
                    kind: Some(v2::return_type::Kind::Value(map)),
                },
                vec![],
            )],
            Verdict::Breaking,
        );
    }

    #[test]
    fn bare_names_resolve_in_the_declaring_package_and_context_interactions_count() {
        let (mut old, mut new) = pair(
            vec![command("send", 1, vec![param("v", named("S"))], vec![])],
            false,
        );
        for p in [&mut old, &mut new] {
            p.decls
                .push(struct_decl("Record", vec![field("v", 1, "S")]));
        }
        let mut context = pkg(vec![signal("read", 1, "veh.cluster.Record")]);
        context.name = "consumer".into();
        context.decls = vec![unconstrained("S", v2::IntWidth::U16)];
        let report = crate::diff_refs_in(&[&old], &[&new], &[&context]);
        assert_eq!(
            row(&report, Category::ConstraintChanged).verdict,
            Verdict::Breaking
        );
    }

    #[test]
    #[allow(deprecated)]
    fn every_widened_facet_uses_consumer_direction() {
        let empty = bounds(None, None);
        let cases = vec![
            (bounds(Some("10"), None), bounds(Some("0"), None)),
            (bounds(None, Some("100")), bounds(None, Some("200"))),
            (
                v2::Constraint {
                    len_min: Some(2),
                    ..empty.clone()
                },
                v2::Constraint {
                    len_min: Some(1),
                    ..empty.clone()
                },
            ),
            (
                v2::Constraint {
                    len_max: Some(8),
                    ..empty.clone()
                },
                v2::Constraint {
                    len_max: Some(16),
                    ..empty.clone()
                },
            ),
            (
                v2::Constraint {
                    step: Some("2".into()),
                    ..empty.clone()
                },
                empty.clone(),
            ),
            (
                v2::Constraint {
                    pattern: Some("x".into()),
                    ..empty.clone()
                },
                empty.clone(),
            ),
            (
                v2::Constraint {
                    pattern_const: Some("P".into()),
                    ..empty.clone()
                },
                empty,
            ),
        ];
        for (before, after) in cases {
            let (mut old, mut new) = constraint_case(before, after);
            assert_row(&old, &new, Category::ConstraintChanged, Verdict::Compatible);
            for p in [&mut old, &mut new] {
                p.interfaces[0].interactions.push(signal("read", 2, "S"));
            }
            assert_row(&old, &new, Category::ConstraintChanged, Verdict::Breaking);
            assert_row(&new, &old, Category::ConstraintChanged, Verdict::Breaking);
        }
    }

    #[test]
    fn shadowed_context_interactions_do_not_change_direction() {
        let (old, new) = pair(
            vec![command("send", 1, vec![param("v", named("S"))], vec![])],
            false,
        );
        let mut consumer = pkg(vec![command(
            "send",
            1,
            vec![param("v", named("veh.cluster.S"))],
            vec![],
        )]);
        consumer.name = "consumer".into();
        let mut shadowed = consumer.clone();
        shadowed.interfaces[0].interactions = vec![signal("read", 1, "veh.cluster.S")];
        let report = crate::diff_refs_in(&[&old, &consumer], &[&new, &consumer], &[&shadowed]);
        assert_eq!(
            row(&report, Category::ConstraintChanged).verdict,
            Verdict::Compatible
        );
    }
}

fn inline_match_type(constraint: v2::Constraint) -> v2::FieldType {
    v2::FieldType {
        kind: Some(v2::field_type::Kind::InlineScalar(Box::new(v2::TypeDef {
            backing: Some(v2::Backing {
                kind: Some(v2::backing::Kind::Primitive(
                    v2::PrimitiveType::String as i32,
                )),
            }),
            constraint: Some(constraint),
            ..Default::default()
        }))),
        ..Default::default()
    }
}

fn nested_match_type(shape: &str, constraint: v2::Constraint) -> v2::FieldType {
    use v2::field_type::Kind;
    let inner = inline_match_type(constraint);
    let kind = match shape {
        "tuple" => Kind::Tuple(v2::TupleType {
            fields: vec![v2::TupleField {
                name: "text".into(),
                r#type: Some(inner),
            }],
        }),
        "array" => Kind::Array(Box::new(v2::ArrayType {
            element: Some(Box::new(inner)),
            min: 1,
            max: 2,
        })),
        "map" => Kind::Map(Box::new(v2::MapType {
            key: Some(Box::new(named("Key"))),
            value: Some(Box::new(inner)),
            min: 1,
            max: 2,
        })),
        "map-key" => Kind::Map(Box::new(v2::MapType {
            key: Some(Box::new(inner)),
            value: Some(Box::new(named("Value"))),
            min: 1,
            max: 2,
        })),
        "scalar" => return inner,
        _ => unreachable!(),
    };
    v2::FieldType {
        kind: Some(kind),
        ..Default::default()
    }
}

fn inline_match_package(site: &str, shape: &str, constraint: v2::Constraint) -> v2::Package {
    let ty = nested_match_type(shape, constraint);
    match site {
        "struct" => {
            let mut second = field("text", 2, "unused");
            let Some(v2::struct_member::Member::Field(member_field)) = &mut second.member else {
                unreachable!()
            };
            member_field.r#type = Some(ty);
            decl_pkg(vec![struct_decl(
                "S",
                vec![field("first", 1, "Key"), second],
            )])
        }
        "command" => pkg(vec![command(
            "send",
            1,
            vec![param("first", named("Key")), param("text", ty)],
            vec![],
        )]),
        "query" => pkg(vec![query(
            "read",
            1,
            vec![param("first", named("Key")), param("text", ty)],
            value_return("Key"),
            vec![],
        )]),
        "return" => pkg(vec![query(
            "read",
            1,
            vec![],
            v2::ReturnType {
                kind: Some(v2::return_type::Kind::Value(ty)),
            },
            vec![],
        )]),
        _ => unreachable!(),
    }
}

#[test]
#[allow(deprecated)]
fn nested_inline_match_constraints_compare_semantically() {
    for &deprecated_shape in DEPRECATED_PATTERN_SHAPES {
        let legacy = v2::Constraint {
            pattern: Some("/a/".into()),
            ..Default::default()
        };
        for site in ["struct", "command", "query", "return"] {
            for shape in ["scalar", "tuple", "array", "map", "map-key"] {
                for (old, new) in [
                    (
                        legacy.clone(),
                        match_constraint(&[("/a/", None)], deprecated_shape),
                    ),
                    (
                        match_constraint(&[("/a/", None), ("/b/", None)], deprecated_shape),
                        match_constraint(&[("/b/", None), ("/a/", None)], deprecated_shape),
                    ),
                ] {
                    let (old, new) = (
                        inline_match_package(site, shape, old),
                        inline_match_package(site, shape, new),
                    );
                    for (old, new) in [(&old, &new), (&new, &old)] {
                        let report = diff_packages(old, new);
                        assert!(report.changes.is_empty(), "{site}/{shape}: {report:?}");
                    }
                }
                let old = inline_match_package(
                    site,
                    shape,
                    match_constraint(&[("/a/", None)], deprecated_shape),
                );
                let new = inline_match_package(
                    site,
                    shape,
                    match_constraint(&[("/b/", None)], deprecated_shape),
                );
                assert!(
                    !diff_packages(&old, &new).changes.is_empty(),
                    "{site}/{shape}: a changed pattern must be reported"
                );
            }
        }
    }
}

#[test]
#[allow(deprecated)]
fn moved_inline_field_with_legacy_constraint_reports_only_reorder() {
    for &deprecated_shape in DEPRECATED_PATTERN_SHAPES {
        let old = inline_match_package(
            "struct",
            "scalar",
            v2::Constraint {
                pattern: Some("/a/".into()),
                ..Default::default()
            },
        );
        let mut new = inline_match_package(
            "struct",
            "scalar",
            match_constraint(&[("/a/", None)], deprecated_shape),
        );
        let Some(v2::decl::Kind::StructDef(body)) = &mut new.decls[0].kind else {
            unreachable!()
        };
        body.members.swap(0, 1);
        for (index, member) in body.members.iter_mut().enumerate() {
            let Some(v2::struct_member::Member::Field(field)) = &mut member.member else {
                unreachable!()
            };
            field.ordinal = index as u32 + 1;
        }
        for (old, new) in [(&old, &new), (&new, &old)] {
            let report = diff_packages(old, new);
            assert_eq!(report.changes.len(), 2, "{report:?}");
            assert!(
                report
                    .changes
                    .iter()
                    .all(|row| row.category == Category::MemberReordered),
                "{report:?}"
            );
        }
    }
}

/// The report of one declaration that changes, as `(path, category, verdict)`.
fn decl_rows(old: v2::Decl, new: v2::Decl) -> Vec<(String, Category, Verdict)> {
    crate::diff_packages(&decl_pkg(vec![old]), &decl_pkg(vec![new]))
        .changes
        .into_iter()
        .map(|change| (change.path, change.category, change.verdict))
        .collect()
}

fn edit_field(mut member: v2::StructMember, edit: impl FnOnce(&mut v2::Field)) -> v2::StructMember {
    let Some(v2::struct_member::Member::Field(field)) = &mut member.member else {
        unreachable!("field builds a Field")
    };
    edit(field);
    member
}

fn optional_field(member: v2::StructMember) -> v2::StructMember {
    edit_field(member, |field| {
        field.r#type.as_mut().unwrap().optional = true
    })
}

fn struct_tombstone(name: &str, ordinal: u32) -> v2::StructMember {
    v2::StructMember {
        member: Some(v2::struct_member::Member::Reserved(v2::Reserved {
            ordinal,
            name: Some(name.to_string()),
            value: None,
        })),
    }
}

fn open_decl(mut decl: v2::Decl) -> v2::Decl {
    match &mut decl.kind {
        Some(v2::decl::Kind::EnumDef(def)) => def.open = true,
        Some(v2::decl::Kind::EnumSetDef(def)) => def.open = true,
        _ => unreachable!("an enum or an enum set"),
    }
    decl
}

fn open_enum_set(backing: Option<&str>, bits: Vec<v2::EnumValue>) -> v2::Decl {
    let mut decl = open_decl(enum_set_decl("S"));
    let Some(v2::decl::Kind::EnumSetDef(def)) = &mut decl.kind else {
        unreachable!()
    };
    def.backing_enum = backing.map(str::to_string);
    def.bits = bits;
    decl
}

/// An added member does not hide another change of the same body
/// (driftsys/ridl#1671).
#[test]
fn another_change_of_the_body_is_reported_beside_an_added_member() {
    let structs = |old, new| (struct_decl("S", old), struct_decl("S", new));
    let unions = |old, new| (union_decl("S", old, false), union_decl("S", new, false));
    let value = enum_value;
    let cases = [
        (
            "the type of the second field",
            structs(
                vec![field("a", 1, "A"), field("c", 2, "A")],
                vec![
                    field("a", 1, "A"),
                    field("c", 2, "B"),
                    optional_field(field("b", 3, "A")),
                ],
            ),
        ),
        (
            "an optional field made required",
            structs(
                vec![optional_field(field("a", 1, "A"))],
                vec![field("a", 1, "A"), optional_field(field("b", 2, "A"))],
            ),
        ),
        (
            "the init of a field",
            structs(
                vec![field("a", 1, "A")],
                vec![
                    edit_field(field("a", 1, "A"), |f| f.declared_init = Some("2".into())),
                    optional_field(field("b", 2, "A")),
                ],
            ),
        ),
        (
            "a tombstone added to a struct",
            structs(
                vec![field("a", 1, "A")],
                vec![
                    field("a", 1, "A"),
                    struct_tombstone("x", 2),
                    optional_field(field("b", 3, "A")),
                ],
            ),
        ),
        (
            "the type of the second arm",
            unions(
                vec![union_arm("a", 1, "A"), union_arm("c", 2, "A")],
                vec![
                    union_arm("a", 1, "A"),
                    union_arm("c", 2, "B"),
                    union_arm("b", 3, "A"),
                ],
            ),
        ),
        (
            "a tombstone added to a union",
            (
                union_decl("S", vec![union_arm("a", 1, "A")], false),
                union_with_reserved(
                    "S",
                    vec![union_arm("a", 1, "A"), union_arm("b", 3, "A")],
                    vec![2],
                ),
            ),
        ),
        (
            "a tombstone added to an enum",
            (
                open_decl(enum_decl("S", vec![value("a", 0)], vec![])),
                open_decl(enum_decl("S", vec![value("a", 0), value("b", 1)], vec![2])),
            ),
        ),
        (
            "a tombstone removed from an enum",
            (
                open_decl(enum_decl("S", vec![value("a", 0)], vec![1])),
                open_decl(enum_decl("S", vec![value("a", 0), value("b", 2)], vec![])),
            ),
        ),
        (
            "another name on a tombstone of a struct",
            structs(
                vec![field("a", 1, "A"), struct_tombstone("x", 2)],
                vec![
                    field("a", 1, "A"),
                    struct_tombstone("y", 2),
                    optional_field(field("b", 3, "A")),
                ],
            ),
        ),
        (
            "another value on a tombstone of an enum",
            (
                open_decl(enum_decl("S", vec![value("a", 0)], vec![3])),
                open_decl(enum_decl("S", vec![value("a", 0), value("b", 9)], vec![4])),
            ),
        ),
        (
            "the backing enum of an enum set",
            (
                open_enum_set(Some("E"), vec![value("a", 0)]),
                open_enum_set(Some("F"), vec![value("a", 0), value("b", 1)]),
            ),
        ),
        (
            "a backing enum given to an enum set",
            (
                open_enum_set(None, vec![value("a", 0)]),
                open_enum_set(Some("F"), vec![value("a", 0), value("b", 1)]),
            ),
        ),
        (
            "a backing enum taken from an enum set",
            (
                open_enum_set(Some("E"), vec![value("a", 0)]),
                open_enum_set(None, vec![value("a", 0), value("b", 1)]),
            ),
        ),
    ];
    for (name, (old, new)) in cases {
        assert_eq!(
            decl_rows(old, new),
            [
                (
                    "veh.cluster/S/b".to_string(),
                    Category::DeclAdded,
                    Verdict::Compatible
                ),
                (
                    "veh.cluster/S".to_string(),
                    Category::ConstraintChanged,
                    Verdict::Breaking
                ),
            ],
            "{name}"
        );
    }
}

/// A removed member does not hide another change. The tombstone that retires
/// the removed member is part of the removal.
#[test]
fn another_change_of_the_body_is_reported_beside_a_removed_member() {
    let alone = vec![Category::DeclRemoved];
    let both = vec![Category::DeclRemoved, Category::ConstraintChanged];
    let old_struct = || struct_decl("S", vec![field("a", 1, "A"), field("b", 2, "A")]);
    let old_union = || {
        let arms = vec![union_arm("a", 1, "A"), union_arm("b", 2, "A")];
        union_decl("S", arms, false)
    };
    let old_enum = || enum_decl("S", vec![enum_value("a", 0), enum_value("b", 1)], vec![]);
    let new_union = |reserved| union_with_reserved("S", vec![union_arm("a", 1, "A")], reserved);
    let new_enum = |reserved| enum_decl("S", vec![enum_value("a", 0)], reserved);
    for (old, new, expected) in [
        (
            old_struct(),
            struct_decl("S", vec![field("a", 1, "A"), struct_tombstone("b", 2)]),
            &alone,
        ),
        (
            old_struct(),
            struct_decl("S", vec![field("a", 1, "B"), struct_tombstone("b", 2)]),
            &both,
        ),
        (
            old_struct(),
            struct_decl(
                "S",
                vec![
                    field("a", 1, "A"),
                    struct_tombstone("b", 2),
                    struct_tombstone("x", 3),
                ],
            ),
            &both,
        ),
        // A named tombstone retires by its name, wherever it stands.
        (
            old_struct(),
            struct_decl("S", vec![struct_tombstone("b", 1), field("a", 2, "A")]),
            &alone,
        ),
        (
            old_struct(),
            struct_decl("S", vec![field("a", 1, "A"), struct_tombstone("x", 2)]),
            &both,
        ),
        (
            open_enum_set(Some("E"), vec![enum_value("a", 0), enum_value("b", 1)]),
            open_enum_set(Some("F"), vec![enum_value("a", 0)]),
            &both,
        ),
        (old_union(), new_union(vec![2]), &alone),
        (old_union(), new_union(vec![2, 3]), &both),
        (old_enum(), new_enum(vec![1]), &alone),
        (old_enum(), new_enum(vec![1, 7]), &both),
    ] {
        let categories: Vec<_> = decl_rows(old, new)
            .into_iter()
            .map(|(_, category, _)| category)
            .collect();
        assert_eq!(&categories, expected);
    }
}

/// Tombstones that only changed places are no change beside an addition.
#[test]
fn reordered_tombstones_beside_an_added_value_are_compatible() {
    let old = enum_decl("S", vec![enum_value("a", 0)], vec![3, 4]);
    let new = enum_decl(
        "S",
        vec![enum_value("a", 0), enum_value("b", 9)],
        vec![4, 3],
    );
    let named = |first, second, rest: Vec<v2::StructMember>| {
        let mut members = vec![
            field("a", 1, "A"),
            struct_tombstone(first, 2),
            struct_tombstone(second, 3),
        ];
        members.extend(rest);
        struct_decl("S", members)
    };
    let added = vec![optional_field(field("b", 4, "A"))];
    for (old, new) in [
        (open_decl(old), open_decl(new)),
        (named("x", "y", vec![]), named("y", "x", added)),
    ] {
        assert_eq!(
            decl_rows(old, new),
            [(
                "veh.cluster/S/b".to_string(),
                Category::DeclAdded,
                Verdict::Compatible
            )]
        );
    }
}

/// Beside an addition, a shared field that moved draws no line of its own, and
/// one that also changed its type still draws the container's.
#[test]
fn a_moved_field_beside_an_added_one_reports_only_its_content_change() {
    let old = struct_decl("S", vec![field("a", 1, "A"), field("b", 2, "A")]);
    let added = || optional_field(field("c", 3, "A"));
    let moved = |r#type| {
        let fields = vec![field("b", 1, "A"), field("a", 2, r#type), added()];
        struct_decl("S", fields)
    };
    for (new, expected) in [
        (moved("A"), vec![Category::DeclAdded]),
        (
            moved("B"),
            vec![Category::DeclAdded, Category::ConstraintChanged],
        ),
    ] {
        let rows = decl_rows(old.clone(), new);
        let categories: Vec<_> = rows.into_iter().map(|(_, category, _)| category).collect();
        assert_eq!(categories, expected);
    }
}

/// A renumbered value or bit beside an addition is breaking through the
/// addition, which the classifier judges over the whole body.
#[test]
fn a_renumbered_value_beside_an_added_one_is_breaking() {
    let value = enum_value;
    for (old, new) in [
        (
            open_decl(enum_decl("S", vec![value("a", 1)], vec![])),
            open_decl(enum_decl("S", vec![value("a", 2), value("b", 3)], vec![])),
        ),
        (
            open_enum_set(Some("E"), vec![value("a", 1)]),
            open_enum_set(Some("E"), vec![value("a", 2), value("b", 3)]),
        ),
    ] {
        assert_eq!(
            decl_rows(old, new),
            [(
                "veh.cluster/S/b".to_string(),
                Category::DeclAdded,
                Verdict::Breaking
            )]
        );
    }
}

/// Two encodings of one `matches` clause are no content change beside an
/// addition.
#[test]
#[allow(deprecated)]
fn an_older_pattern_encoding_beside_an_added_field_is_compatible() {
    let text = |constraint| {
        edit_field(field("a", 1, "A"), |field| {
            field.r#type = Some(v2::FieldType {
                optional: false,
                kind: Some(v2::field_type::Kind::InlineScalar(Box::new(v2::TypeDef {
                    constraint: Some(constraint),
                    ..Default::default()
                }))),
            });
        })
    };
    let older = text(v2::Constraint {
        pattern: Some("/a/".into()),
        ..Default::default()
    });
    let newer = text(v2::Constraint {
        matches: vec![v2::Match {
            pattern: Some("/a/".into()),
            pattern_const: None,
        }],
        ..Default::default()
    });
    assert_eq!(
        decl_rows(
            struct_decl("S", vec![older]),
            struct_decl("S", vec![newer, optional_field(field("b", 2, "A"))]),
        ),
        [(
            "veh.cluster/S/b".to_string(),
            Category::DeclAdded,
            Verdict::Compatible
        )]
    );
}

/// An append that leaves the other members as they are draws one line, and so
/// does an insertion that only moves their ordinals.
#[test]
fn an_added_member_alone_reports_no_content_change() {
    let added = |verdict| [("veh.cluster/S/b".to_string(), Category::DeclAdded, verdict)];
    let arms = |arms| union_decl("S", arms, false);
    assert_eq!(
        decl_rows(
            arms(vec![union_arm("a", 1, "A")]),
            arms(vec![union_arm("a", 1, "A"), union_arm("b", 2, "A")]),
        ),
        added(Verdict::Compatible)
    );
    assert_eq!(
        decl_rows(
            arms(vec![union_arm("a", 1, "A")]),
            arms(vec![union_arm("b", 1, "A"), union_arm("a", 2, "A")]),
        ),
        added(Verdict::Breaking)
    );
    assert_eq!(
        decl_rows(
            struct_decl("S", vec![field("a", 1, "A")]),
            struct_decl("S", vec![field("b", 1, "A"), field("a", 2, "A")]),
        ),
        added(Verdict::Breaking)
    );
}

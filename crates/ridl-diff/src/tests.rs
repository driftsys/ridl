//! Engine tests over constructed IR v2 packages. The engine never reads
//! source, so every fixture is built directly (ADR-0008 decision 14).

use ridl_ir::v2;

use crate::{Category, Change, Verdict, diff_packages, diff_sets, render_json};

// --------------------------------------------------------------------------
// Builders.
// --------------------------------------------------------------------------

fn interaction(name: &str, ordinal: u32, kind: v2::decl::Kind) -> v2::Decl {
    v2::Decl {
        limit: None,
        name: name.to_string(),
        visibility: v2::Visibility::Unspecified as i32,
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
    interaction(
        name,
        ordinal,
        v2::decl::Kind::SignalDef(v2::SignalDef {
            payload: payload.to_string(),
            declared_init: None,
            init: None,
            timing: None,
            family: ridl_ir::v2::Family::Dispatch as i32,
        }),
    )
}

fn event(name: &str, ordinal: u32, payload: &str) -> v2::Decl {
    interaction(
        name,
        ordinal,
        v2::decl::Kind::EventDef(v2::EventDef {
            payload: payload.to_string(),
            timing: None,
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

fn pkg(name: &str, iface: v2::Interface) -> v2::Package {
    v2::Package {
        name: name.to_string(),
        decls: Vec::new(),
        interfaces: vec![iface],
        services: Vec::new(),
        retired: Vec::new(),
        unit: String::new(),
    }
}

#[test]
fn a_limit_only_change_reports_exactly_one_breaking_change() {
    let mut old_signal = signal("a", 1, "T");
    old_signal.limit = None;
    let mut new_signal = signal("a", 1, "T");
    new_signal.limit = Some(64);
    let old = pkg("veh.cluster", interface("I", vec![old_signal]));
    let new = pkg("veh.cluster", interface("I", vec![new_signal]));
    let report = diff_packages(&old, &new);
    assert_eq!(report.changes.len(), 1, "{:?}", report.changes);
    let change = &report.changes[0];
    assert_eq!(change.category, Category::LimitChanged);
    assert_eq!(change.verdict, Verdict::Breaking);
    assert_eq!(change.before.as_deref(), Some("none"));
    assert_eq!(change.after.as_deref(), Some("64"));
    assert_eq!(crate::heading(Category::LimitChanged), None);
}

#[test]
fn a_kind_change_that_also_changes_the_limit_reports_only_the_kind_change() {
    let mut old_signal = signal("a", 1, "T");
    old_signal.limit = Some(64);
    let mut new_event = event("a", 1, "T");
    new_event.limit = Some(128);
    let old = pkg("veh.cluster", interface("I", vec![old_signal]));
    let new = pkg("veh.cluster", interface("I", vec![new_event]));
    let report = diff_packages(&old, &new);
    assert_eq!(report.changes.len(), 1, "{:?}", report.changes);
    assert_eq!(report.changes[0].category, Category::KindChanged);
}

// --------------------------------------------------------------------------
// Required task-16 cases.
// --------------------------------------------------------------------------

#[test]
fn identical_snapshots_report_identical() {
    let iface = interface(
        "VehicleStatus",
        vec![
            signal("currentSpeed", 1, "Speed"),
            event("doorOpened", 2, "DoorEvent"),
        ],
    );
    let old = pkg("veh.cluster", iface.clone());
    let new = pkg("veh.cluster", iface);

    let report = diff_packages(&old, &new);
    assert_eq!(report.verdict, Verdict::Identical);
    assert!(
        report.changes.is_empty(),
        "no differences, got {:?}",
        report.changes
    );
}

#[test]
fn a_doc_edit_is_doc_only_and_compatible() {
    let old = pkg(
        "veh.cluster",
        interface("VehicleStatus", vec![signal("currentSpeed", 1, "Speed")]),
    );
    let mut new = old.clone();
    new.interfaces[0].interactions[0].doc = "the current road speed".to_string();

    let report = diff_packages(&old, &new);
    assert_eq!(
        report.changes.len(),
        1,
        "one change, got {:?}",
        report.changes
    );
    assert_eq!(report.changes[0].category, Category::DocOnly);
    assert_eq!(
        report.changes[0].path,
        "veh.cluster/VehicleStatus/currentSpeed"
    );
    assert_eq!(report.verdict, Verdict::Compatible);
}

#[test]
fn appending_an_interaction_is_compatible() {
    let old = pkg(
        "veh.cluster",
        interface("VehicleStatus", vec![signal("currentSpeed", 1, "Speed")]),
    );
    let new = pkg(
        "veh.cluster",
        interface(
            "VehicleStatus",
            vec![
                signal("currentSpeed", 1, "Speed"),
                event("doorOpened", 2, "DoorEvent"),
            ],
        ),
    );

    let report = diff_packages(&old, &new);
    assert_eq!(
        report.changes.len(),
        1,
        "one change, got {:?}",
        report.changes
    );
    assert_eq!(report.changes[0].category, Category::InteractionAppended);
    assert_eq!(
        report.changes[0].path,
        "veh.cluster/VehicleStatus/doorOpened"
    );
    assert_eq!(report.verdict, Verdict::Compatible);
}

#[test]
fn a_payload_type_change_is_breaking() {
    let old = pkg(
        "veh.cluster",
        interface("VehicleStatus", vec![event("doorOpened", 1, "DoorEvent")]),
    );
    let new = pkg(
        "veh.cluster",
        interface("VehicleStatus", vec![event("doorOpened", 1, "DoorState")]),
    );

    let report = diff_packages(&old, &new);
    assert_eq!(
        report.changes.len(),
        1,
        "one change, got {:?}",
        report.changes
    );
    let change = &report.changes[0];
    assert_eq!(change.category, Category::PayloadChanged);
    assert_eq!(change.path, "veh.cluster/VehicleStatus/doorOpened");
    assert_eq!(change.before.as_deref(), Some("DoorEvent"));
    assert_eq!(change.after.as_deref(), Some("DoorState"));
    assert_eq!(report.verdict, Verdict::Breaking);
}

#[test]
fn removing_without_a_tombstone_is_breaking() {
    let old = pkg(
        "veh.cluster",
        interface(
            "VehicleStatus",
            vec![
                signal("currentSpeed", 1, "Speed"),
                event("doorOpened", 2, "DoorEvent"),
            ],
        ),
    );
    let new = pkg(
        "veh.cluster",
        interface("VehicleStatus", vec![signal("currentSpeed", 1, "Speed")]),
    );

    let report = diff_packages(&old, &new);
    assert_eq!(
        report.changes.len(),
        1,
        "one change, got {:?}",
        report.changes
    );
    assert_eq!(report.changes[0].category, Category::InteractionRemoved);
    assert_eq!(
        report.changes[0].path,
        "veh.cluster/VehicleStatus/doorOpened"
    );
    assert_eq!(report.verdict, Verdict::Breaking);
}

#[test]
fn removing_with_a_tombstone_is_compatible() {
    let old = pkg(
        "veh.cluster",
        interface(
            "VehicleStatus",
            vec![
                signal("currentSpeed", 1, "Speed"),
                event("doorOpened", 2, "DoorEvent"),
            ],
        ),
    );
    let new = pkg(
        "veh.cluster",
        interface(
            "VehicleStatus",
            vec![
                signal("currentSpeed", 1, "Speed"),
                reserved("doorOpened", 2),
            ],
        ),
    );

    let report = diff_packages(&old, &new);
    assert_eq!(
        report.changes.len(),
        1,
        "one change, got {:?}",
        report.changes
    );
    assert_eq!(report.changes[0].category, Category::InteractionRetired);
    assert_eq!(
        report.changes[0].path,
        "veh.cluster/VehicleStatus/doorOpened"
    );
    assert_eq!(report.verdict, Verdict::Compatible);
}

#[test]
fn a_new_package_is_compatible_and_a_dropped_one_is_breaking() {
    let a = pkg("veh.a", interface("A", vec![signal("s", 1, "Speed")]));
    let b = pkg("veh.b", interface("B", vec![signal("s", 1, "Speed")]));

    let added = diff_sets(std::slice::from_ref(&a), &[a.clone(), b.clone()]);
    assert_eq!(
        added.changes.len(),
        1,
        "one change, got {:?}",
        added.changes
    );
    assert_eq!(added.changes[0].category, Category::DeclAdded);
    assert_eq!(added.changes[0].path, "veh.b");
    assert_eq!(added.verdict, Verdict::Compatible);

    let removed = diff_sets(&[a.clone(), b.clone()], std::slice::from_ref(&a));
    assert_eq!(
        removed.changes.len(),
        1,
        "one change, got {:?}",
        removed.changes
    );
    assert_eq!(removed.changes[0].category, Category::DeclRemoved);
    assert_eq!(removed.changes[0].path, "veh.b");
    assert_eq!(removed.verdict, Verdict::Breaking);
}

// --------------------------------------------------------------------------
// Ordinal analysis — supports the classifier.
// --------------------------------------------------------------------------

#[test]
fn reordering_interactions_is_breaking() {
    let old = pkg(
        "veh.cluster",
        interface(
            "I",
            vec![
                signal("a", 1, "T"),
                signal("b", 2, "T"),
                signal("c", 3, "T"),
            ],
        ),
    );
    // b and c swap places.
    let new = pkg(
        "veh.cluster",
        interface(
            "I",
            vec![
                signal("a", 1, "T"),
                signal("c", 2, "T"),
                signal("b", 3, "T"),
            ],
        ),
    );

    let report = diff_packages(&old, &new);
    let reorders: Vec<_> = report
        .changes
        .iter()
        .filter(|change| change.category == Category::InteractionReordered)
        .collect();
    assert_eq!(
        reorders.len(),
        2,
        "both moved names flagged, got {:?}",
        report.changes
    );
    assert_eq!(report.verdict, Verdict::Breaking);
}

#[test]
fn inserting_before_the_end_is_breaking_without_reorder_noise() {
    let old = pkg(
        "veh.cluster",
        interface("I", vec![signal("a", 1, "T"), signal("b", 2, "T")]),
    );
    // x is inserted between a and b, shifting b from ordinal 2 to 3.
    let new = pkg(
        "veh.cluster",
        interface(
            "I",
            vec![
                signal("a", 1, "T"),
                signal("x", 2, "T"),
                signal("b", 3, "T"),
            ],
        ),
    );

    let report = diff_packages(&old, &new);
    let inserted: Vec<_> = report
        .changes
        .iter()
        .filter(|change| change.category == Category::InteractionInserted)
        .collect();
    assert_eq!(inserted.len(), 1, "one insert, got {:?}", report.changes);
    assert_eq!(inserted[0].path, "veh.cluster/I/x");
    // The shift of b is a consequence of the insert, not an independent reorder.
    assert!(
        report
            .changes
            .iter()
            .all(|change| change.category != Category::InteractionReordered),
        "no reorder noise, got {:?}",
        report.changes
    );
    assert_eq!(report.verdict, Verdict::Breaking);
}

#[test]
fn redeclaring_a_reserved_name_is_breaking() {
    let old = pkg(
        "veh.cluster",
        interface("I", vec![signal("a", 1, "T"), reserved("b", 2)]),
    );
    let new = pkg(
        "veh.cluster",
        interface("I", vec![signal("a", 1, "T"), signal("b", 2, "T")]),
    );

    let report = diff_packages(&old, &new);
    assert!(
        report
            .changes
            .iter()
            .any(|change| change.category == Category::ReservedNameRedeclared),
        "reserved name redeclared, got {:?}",
        report.changes
    );
    assert_eq!(report.verdict, Verdict::Breaking);
}

#[test]
fn a_kind_change_is_breaking() {
    let old = pkg(
        "veh.cluster",
        interface("I", vec![signal("doorOpened", 1, "DoorEvent")]),
    );
    let new = pkg(
        "veh.cluster",
        interface("I", vec![event("doorOpened", 1, "DoorEvent")]),
    );

    let report = diff_packages(&old, &new);
    assert_eq!(
        report.changes.len(),
        1,
        "one change, got {:?}",
        report.changes
    );
    assert_eq!(report.changes[0].category, Category::KindChanged);
    assert_eq!(report.changes[0].before.as_deref(), Some("signal"));
    assert_eq!(report.changes[0].after.as_deref(), Some("event"));
    assert_eq!(report.verdict, Verdict::Breaking);
}

// --------------------------------------------------------------------------
// Rendering — the stable JSON schema.
// --------------------------------------------------------------------------

#[test]
fn render_json_matches_the_stable_schema() {
    let old = pkg(
        "veh.cluster",
        interface("VehicleStatus", vec![event("doorOpened", 1, "DoorEvent")]),
    );
    let new = pkg(
        "veh.cluster",
        interface("VehicleStatus", vec![event("doorOpened", 1, "DoorState")]),
    );

    let report = diff_packages(&old, &new);
    let value: serde_json::Value =
        serde_json::from_str(&render_json(&report)).expect("render_json emits valid JSON");

    assert_eq!(value["verdict"], "breaking");
    let changes = value["changes"].as_array().expect("changes is an array");
    assert_eq!(changes.len(), 1);
    let change = &changes[0];
    assert_eq!(change["path"], "veh.cluster/VehicleStatus/doorOpened");
    assert_eq!(change["category"], "payload_changed");
    assert_eq!(change["verdict"], "breaking");
    assert_eq!(change["before"], "DoorEvent");
    assert_eq!(change["after"], "DoorState");
}

// --------------------------------------------------------------------------
// Tombstone slot integrity (ridl §11).
//
// A tombstone holds the ordinal it retired. A tombstone edit that frees a slot
// lets the surviving interactions slide into it — a wire-identity shift, which
// ADR-0008 decision 14 lists first among breaking changes. Because a straight
// retirement is compatible, these shifts must reach a `Change` here or the
// classifier downstream has nothing to judge.
// --------------------------------------------------------------------------

/// Retiring `b` but writing `reserved b` at the end frees ordinal 2, so the
/// surviving `c` slides 3 -> 2. This is not a compatible retirement.
#[test]
fn a_tombstone_written_out_of_its_slot_is_breaking() {
    let old = pkg(
        "veh.cluster",
        interface(
            "I",
            vec![
                signal("a", 1, "T"),
                signal("b", 2, "T"),
                signal("c", 3, "T"),
            ],
        ),
    );
    let new = pkg(
        "veh.cluster",
        interface(
            "I",
            vec![signal("a", 1, "T"), signal("c", 2, "T"), reserved("b", 3)],
        ),
    );

    let report = diff_packages(&old, &new);
    assert_eq!(
        report.verdict,
        Verdict::Breaking,
        "an out-of-slot tombstone frees a wire slot, got {:?}",
        report.changes
    );
    assert!(
        report
            .changes
            .iter()
            .all(|change| change.category != Category::InteractionRetired),
        "an out-of-slot tombstone is not a compatible retirement, got {:?}",
        report.changes
    );
}

/// Deleting a `reserved b` tombstone releases ordinal 2, so `c` slides 3 -> 2.
/// A wire reservation is permanent (ridl §11).
#[test]
fn dropping_a_tombstone_is_breaking() {
    let old = pkg(
        "veh.cluster",
        interface(
            "I",
            vec![signal("a", 1, "T"), reserved("b", 2), signal("c", 3, "T")],
        ),
    );
    let new = pkg(
        "veh.cluster",
        interface("I", vec![signal("a", 1, "T"), signal("c", 2, "T")]),
    );

    let report = diff_packages(&old, &new);
    assert_eq!(
        report.verdict,
        Verdict::Breaking,
        "a dropped tombstone frees a wire slot, got {:?}",
        report.changes
    );
    assert!(
        report.changes.iter().any(|change| {
            change.category == Category::InteractionRemoved && change.path == "veh.cluster/I/b"
        }),
        "the dropped tombstone is itself a change, got {:?}",
        report.changes
    );
}

/// Moving a tombstone to a different slot shifts the interactions between the
/// two positions.
#[test]
fn moving_a_tombstone_is_breaking() {
    let old = pkg(
        "veh.cluster",
        interface(
            "I",
            vec![signal("a", 1, "T"), reserved("b", 2), signal("c", 3, "T")],
        ),
    );
    let new = pkg(
        "veh.cluster",
        interface(
            "I",
            vec![signal("a", 1, "T"), signal("c", 2, "T"), reserved("b", 3)],
        ),
    );

    let report = diff_packages(&old, &new);
    assert_eq!(
        report.verdict,
        Verdict::Breaking,
        "a moved tombstone shifts wire identities, got {:?}",
        report.changes
    );
}

/// Control: a tombstone written in the retired interaction's own slot keeps
/// every later ordinal, so the retirement stays compatible.
#[test]
fn a_tombstone_written_in_its_slot_is_compatible() {
    let old = pkg(
        "veh.cluster",
        interface(
            "I",
            vec![
                signal("a", 1, "T"),
                signal("b", 2, "T"),
                signal("c", 3, "T"),
            ],
        ),
    );
    let new = pkg(
        "veh.cluster",
        interface(
            "I",
            vec![signal("a", 1, "T"), reserved("b", 2), signal("c", 3, "T")],
        ),
    );

    let report = diff_packages(&old, &new);
    assert_eq!(
        report.changes.len(),
        1,
        "one change, got {:?}",
        report.changes
    );
    assert_eq!(report.changes[0].category, Category::InteractionRetired);
    assert_eq!(report.verdict, Verdict::Compatible);
}

/// Control: retiring the last interaction shifts nothing.
#[test]
fn retiring_the_last_interaction_is_compatible() {
    let old = pkg(
        "veh.cluster",
        interface("I", vec![signal("a", 1, "T"), signal("b", 2, "T")]),
    );
    let new = pkg(
        "veh.cluster",
        interface("I", vec![signal("a", 1, "T"), reserved("b", 2)]),
    );

    let report = diff_packages(&old, &new);
    assert_eq!(
        report.changes.len(),
        1,
        "one change, got {:?}",
        report.changes
    );
    assert_eq!(report.changes[0].category, Category::InteractionRetired);
    assert_eq!(report.verdict, Verdict::Compatible);
}

/// Control: an untouched tombstone is no change at all.
#[test]
fn an_unchanged_tombstone_is_identical() {
    let iface = interface(
        "I",
        vec![signal("a", 1, "T"), reserved("b", 2), signal("c", 3, "T")],
    );
    let old = pkg("veh.cluster", iface.clone());
    let new = pkg("veh.cluster", iface);

    let report = diff_packages(&old, &new);
    assert_eq!(report.verdict, Verdict::Identical);
    assert!(report.changes.is_empty(), "got {:?}", report.changes);
}

/// A tombstone minted mid-body for a name that was never live pushes every
/// later interaction down a slot — the same wire break as an inserted
/// interaction.
#[test]
fn a_fresh_tombstone_before_the_end_is_breaking() {
    let old = pkg(
        "veh.cluster",
        interface("I", vec![signal("a", 1, "T"), signal("b", 2, "T")]),
    );
    let new = pkg(
        "veh.cluster",
        interface(
            "I",
            vec![signal("a", 1, "T"), reserved("z", 2), signal("b", 3, "T")],
        ),
    );

    let report = diff_packages(&old, &new);
    assert_eq!(
        report.verdict,
        Verdict::Breaking,
        "a fresh mid-body tombstone shifts later ordinals, got {:?}",
        report.changes
    );
    assert!(
        report.changes.iter().any(|change| {
            change.category == Category::InteractionInserted && change.path == "veh.cluster/I/z"
        }),
        "the minted tombstone is reported at its own path, got {:?}",
        report.changes
    );
}

/// Control: a fresh tombstone appended at the end reserves an unused slot and
/// shifts nothing.
#[test]
fn a_fresh_tombstone_at_the_end_is_compatible() {
    let old = pkg(
        "veh.cluster",
        interface("I", vec![signal("a", 1, "T"), signal("b", 2, "T")]),
    );
    let new = pkg(
        "veh.cluster",
        interface(
            "I",
            vec![signal("a", 1, "T"), signal("b", 2, "T"), reserved("z", 3)],
        ),
    );

    let report = diff_packages(&old, &new);
    assert_eq!(
        report.changes.len(),
        1,
        "one change, got {:?}",
        report.changes
    );
    assert_eq!(report.changes[0].category, Category::InteractionAppended);
    assert_eq!(report.verdict, Verdict::Compatible);
}

// --------------------------------------------------------------------------
// Projection contract property 3, at the name level (ADR-0016).
// --------------------------------------------------------------------------

/// For any delta the classifier calls compatible, a surviving member's raw
/// name — and therefore its projection, since the transform is a pure
/// function of the name — is left untouched.
///
/// This does not pin that `snake_case` is applied at all, or applied
/// correctly: a compatible delta cannot move a raw name today, so the
/// equality checked below is vacuous with respect to the transform itself —
/// it would hold under any deterministic function of the name, not
/// `snake_case` specifically. The transform's own behaviour is pinned
/// separately, by the unit tests in `crates/ridl-ir/src/name.rs`.
///
/// Names are the only identity assigned today; when a
/// projection assigns numbers, this arm gains real content: a
/// projection can assign a number that a compatible delta moves
/// independently of the name it numbers.
///
/// The deltas are the compatible ones the classifier recognises: appending an
/// interaction into a never-occupied slot, and retiring one to a tombstone.
#[test]
fn a_compatible_delta_moves_no_projected_name() {
    let base = vec![
        signal("currentSpeed", 1, "Speed"),
        signal("parseHTTPResponse", 2, "Ratio"),
    ];

    let appended = {
        let mut v = base.clone();
        v.push(signal("wheelTicks", 3, "Ratio"));
        v
    };
    let retired = vec![
        signal("currentSpeed", 1, "Speed"),
        reserved("parseHTTPResponse", 2),
    ];

    for (label, new_members) in [("append", appended), ("retire", retired)] {
        let old = pkg("veh.cluster", interface("VehicleStatus", base.clone()));
        let new = pkg("veh.cluster", interface("VehicleStatus", new_members));

        let report = diff_packages(&old, &new);
        assert_eq!(
            report.verdict,
            Verdict::Compatible,
            "{label}: fixture is not a compatible delta"
        );

        // Every member the delta kept must project to the same name it did
        // before. A tombstone carries no name to project.
        for old_member in &old.interfaces[0].interactions {
            let survivor = new.interfaces[0]
                .interactions
                .iter()
                .find(|m| m.name == old_member.name && !m.name.is_empty());
            if let Some(survivor) = survivor {
                assert_eq!(
                    ridl_ir::name::snake_case(&old_member.name),
                    ridl_ir::name::snake_case(&survivor.name),
                    "{label}: `{}` changed projection under a compatible delta",
                    old_member.name
                );
            }
        }
    }

    // The discriminating arm. Without it the loop above could pass because
    // nothing in the fixtures ever moves a projection, rather than because
    // compatibility is what preserves it. A rename moves the projection, and
    // the classifier calls a rename breaking — so the two sides of the
    // invariant are both exercised.
    let renamed = vec![
        signal("vehicleSpeed", 1, "Speed"),
        signal("parseHTTPResponse", 2, "Ratio"),
    ];
    let old = pkg("veh.cluster", interface("VehicleStatus", base.clone()));
    let new = pkg("veh.cluster", interface("VehicleStatus", renamed));

    assert_eq!(
        diff_packages(&old, &new).verdict,
        Verdict::Breaking,
        "a rename must classify breaking, or the invariant above is vacuous"
    );
    assert_ne!(
        ridl_ir::name::snake_case("currentSpeed"),
        ridl_ir::name::snake_case("vehicleSpeed"),
        "the rename must move the projection, or this arm proves nothing"
    );
}

// --------------------------------------------------------------------------
// Interface identity — the number from `interfaces.lock` (lock design §7,
// plan decisions PD-1 and PD-14). One test per row of the design's §7 table,
// rows 1 to 8, then the cases PD-1 adds.
// --------------------------------------------------------------------------

/// An interface with a frozen number from the lock.
fn frozen(name: &str, number: u32, interactions: Vec<v2::Decl>) -> v2::Interface {
    v2::Interface {
        number,
        provisional: false,
        ..interface(name, interactions)
    }
}

/// An interface with a provisional number — a declaration with no lock entry.
fn provisional(name: &str, number: u32, interactions: Vec<v2::Decl>) -> v2::Interface {
    v2::Interface {
        number,
        provisional: true,
        ..interface(name, interactions)
    }
}

/// A package holding `interfaces`, the inline-form `services`, and the
/// lock's retired entries.
fn package(
    interfaces: Vec<v2::Interface>,
    services: Vec<v2::Service>,
    retired: Vec<v2::RetiredInterface>,
) -> v2::Package {
    v2::Package {
        name: "veh.cluster".to_string(),
        decls: Vec::new(),
        interfaces,
        services,
        retired,
        unit: String::new(),
    }
}

/// An inline-form service whose shape carries a frozen number — the lock
/// entry keyed `service:<name>`. The shape's own name is `""` and its own
/// visibility unspecified, both by construction (ridl §14.5).
fn inline_service(name: &str, number: u32, interactions: Vec<v2::Decl>) -> v2::Service {
    v2::Service {
        name: name.to_string(),
        visibility: v2::Visibility::Public as i32,
        doc: String::new(),
        labels: Vec::new(),
        deprecated: None,
        shapes: vec![v2::ServiceShape {
            kind: Some(v2::service_shape::Kind::Inline(v2::Interface {
                visibility: v2::Visibility::Unspecified as i32,
                ..frozen("", number, interactions)
            })),
        }],
        links: Vec::new(),
        see: Vec::new(),
        since: Vec::new(),
    }
}

fn retired(name: &str, number: u32) -> v2::RetiredInterface {
    v2::RetiredInterface {
        name: name.to_string(),
        number,
    }
}

fn change(
    path: &str,
    category: Category,
    verdict: Verdict,
    before: Option<&str>,
    after: Option<&str>,
) -> Change {
    Change {
        old_ordinal: None,
        old_was_tombstone: false,
        pattern_sides: (false, false),
        path: path.to_string(),
        category,
        verdict,
        before: before.map(str::to_string),
        after: after.map(str::to_string),
    }
}

fn door_opened(payload: &str) -> Vec<v2::Decl> {
    vec![event("doorOpened", 1, payload)]
}

/// Row 1: the same frozen number on both sides is one interface, and its
/// interactions are diffed exactly as before the lock.
#[test]
fn a_matched_number_diffs_the_interactions_as_today() {
    let old = package(
        vec![frozen("Doors", 1, door_opened("DoorEvent"))],
        vec![],
        vec![],
    );
    let new = package(
        vec![frozen("Doors", 1, door_opened("DoorState"))],
        vec![],
        vec![],
    );
    let report = diff_packages(&old, &new);
    assert_eq!(
        report.changes,
        vec![change(
            "veh.cluster/Doors/doorOpened",
            Category::PayloadChanged,
            Verdict::Breaking,
            Some("DoorEvent"),
            Some("DoorState"),
        )]
    );
}

/// Row 2: the same number under a new name is `InterfaceRenamed`, compatible
/// — the number is the routing identity — and listed under the heading; the
/// path carries the new name (PD-14).
#[test]
fn a_rename_on_the_same_number_is_compatible_under_the_heading() {
    let old = package(
        vec![frozen("Doors", 1, door_opened("DoorState"))],
        vec![],
        vec![],
    );
    let new = package(
        vec![frozen("DoorStatus", 1, door_opened("DoorState"))],
        vec![],
        vec![],
    );
    let report = diff_packages(&old, &new);
    assert_eq!(report.verdict, Verdict::Compatible);
    assert_eq!(
        report.changes,
        vec![change(
            "veh.cluster/DoorStatus",
            Category::InterfaceRenamed,
            Verdict::Compatible,
            Some("Doors"),
            Some("DoorStatus"),
        )]
    );
    assert_eq!(
        crate::heading(Category::InterfaceRenamed),
        Some("compatible on the wire, visible in source")
    );
    assert_eq!(crate::heading(Category::InterfaceRetired), None);
}

/// Row 3: a frozen number the old side never held is a new interface.
#[test]
fn a_fresh_frozen_number_is_decl_added() {
    let old = package(
        vec![frozen("Doors", 1, door_opened("DoorState"))],
        vec![],
        vec![],
    );
    let new = package(
        vec![
            frozen("Doors", 1, door_opened("DoorState")),
            frozen("Lights", 2, vec![event("on", 1, "DoorState")]),
        ],
        vec![],
        vec![],
    );
    let report = diff_packages(&old, &new);
    assert_eq!(report.verdict, Verdict::Compatible);
    assert_eq!(
        report.changes,
        vec![change(
            "veh.cluster/Lights",
            Category::DeclAdded,
            Verdict::Compatible,
            None,
            Some("interface"),
        )]
    );
}

/// Row 4, and the second PD-1 case: a provisional number is no identity, so a
/// frozen old number is never matched to a new provisional interface — not
/// even one spelled the same and numbered the same. The old one is
/// `DeclRemoved`, the new one `DeclAdded`, breaking, until `ridl lock` records
/// the number.
#[test]
fn a_provisional_interface_is_decl_added_and_never_matched() {
    let old = package(
        vec![frozen("Doors", 1, door_opened("DoorState"))],
        vec![],
        vec![],
    );
    let new = package(
        vec![provisional("Doors", 1, door_opened("DoorState"))],
        vec![],
        vec![],
    );
    let report = diff_packages(&old, &new);
    assert_eq!(report.verdict, Verdict::Breaking);
    assert_eq!(
        report.changes,
        vec![
            change(
                "veh.cluster/Doors",
                Category::DeclRemoved,
                Verdict::Breaking,
                Some("interface"),
                None,
            ),
            change(
                "veh.cluster/Doors",
                Category::DeclAdded,
                Verdict::Compatible,
                None,
                Some("interface"),
            ),
        ]
    );
}

/// Row 5: a number gone from the new side and listed in its retired entries
/// is the sanctioned removal, `InterfaceRetired`, compatible.
#[test]
fn a_number_in_the_retired_list_is_interface_retired() {
    let lights = || frozen("Lights", 2, vec![event("on", 1, "DoorState")]);
    let old = package(
        vec![frozen("Doors", 1, door_opened("DoorState")), lights()],
        vec![],
        vec![],
    );
    let new = package(vec![lights()], vec![], vec![retired("Doors", 1)]);
    let report = diff_packages(&old, &new);
    assert_eq!(report.verdict, Verdict::Compatible);
    assert_eq!(
        report.changes,
        vec![change(
            "veh.cluster/Doors",
            Category::InterfaceRetired,
            Verdict::Compatible,
            Some("interface"),
            Some("retired"),
        )]
    );
}

/// Row 6: a number gone from the new side and not retired there is
/// `DeclRemoved`, breaking — the number could be allocated again.
#[test]
fn a_number_absent_and_not_retired_is_decl_removed() {
    let lights = || frozen("Lights", 2, vec![event("on", 1, "DoorState")]);
    let old = package(
        vec![frozen("Doors", 1, door_opened("DoorState")), lights()],
        vec![],
        vec![],
    );
    let new = package(vec![lights()], vec![], vec![]);
    let report = diff_packages(&old, &new);
    assert_eq!(report.verdict, Verdict::Breaking);
    assert_eq!(
        report.changes,
        vec![change(
            "veh.cluster/Doors",
            Category::DeclRemoved,
            Verdict::Breaking,
            Some("interface"),
            None,
        )]
    );
}

/// Row 7: the same name on another frozen number is a removal plus an
/// addition — two existing categories, breaking, and no third one.
#[test]
fn a_hand_changed_number_is_removed_plus_added() {
    let old = package(
        vec![frozen("Doors", 1, door_opened("DoorState"))],
        vec![],
        vec![],
    );
    let new = package(
        vec![frozen("Doors", 2, door_opened("DoorState"))],
        vec![],
        vec![],
    );
    let report = diff_packages(&old, &new);
    assert_eq!(report.verdict, Verdict::Breaking);
    assert_eq!(
        report.changes,
        vec![
            change(
                "veh.cluster/Doors",
                Category::DeclRemoved,
                Verdict::Breaking,
                Some("interface"),
                None,
            ),
            change(
                "veh.cluster/Doors",
                Category::DeclAdded,
                Verdict::Compatible,
                None,
                Some("interface"),
            ),
        ]
    );
}

/// Row 8: a snapshot published before the lock existed carries `number` 0,
/// which is never allocated, so its interfaces are matched by name — the one
/// transition case — whatever number the new side froze.
#[test]
fn a_published_number_zero_is_matched_by_name() {
    let old = package(
        vec![interface("Doors", door_opened("DoorEvent"))],
        vec![],
        vec![],
    );
    let new = package(
        vec![frozen("Doors", 3, door_opened("DoorState"))],
        vec![],
        vec![],
    );
    let report = diff_packages(&old, &new);
    assert_eq!(
        report.changes,
        vec![change(
            "veh.cluster/Doors/doorOpened",
            Category::PayloadChanged,
            Verdict::Breaking,
            Some("DoorEvent"),
            Some("DoorState"),
        )]
    );
}

/// The first PD-1 case: two source trees compiled with no lock file lower
/// every interface provisional on both sides. An old interface with no
/// identity is matched by name and its body is diffed as any matched pair's.
/// A sibling added before it in byte order moves its provisional number, and
/// the number is the routing key, so the moved number is
/// `InterfaceNumberChanged`, breaking (driftsys/ridl#700).
#[test]
fn a_provisional_old_side_is_matched_by_name() {
    let old = package(
        vec![provisional("Doors", 1, door_opened("DoorState"))],
        vec![],
        vec![],
    );
    let new = package(
        vec![
            provisional("Aux", 1, vec![event("on", 1, "DoorState")]),
            provisional(
                "Doors",
                2,
                vec![
                    event("doorOpened", 1, "DoorState"),
                    event("doorClosed", 2, "DoorState"),
                ],
            ),
        ],
        vec![],
        vec![],
    );
    let report = diff_packages(&old, &new);
    assert_eq!(report.verdict, Verdict::Breaking);
    assert_eq!(
        report.changes,
        vec![
            change(
                "veh.cluster/Doors",
                Category::InterfaceNumberChanged,
                Verdict::Breaking,
                Some("1 (provisional)"),
                Some("2 (provisional)"),
            ),
            change(
                "veh.cluster/Doors/doorClosed",
                Category::InteractionAppended,
                Verdict::Compatible,
                None,
                Some("event doorClosed"),
            ),
            change(
                "veh.cluster/Aux",
                Category::DeclAdded,
                Verdict::Compatible,
                None,
                Some("interface"),
            ),
        ]
    );
}

/// `ridl lock` freezes a provisional number in place: the pair is matched by
/// name, the number is the same on both sides, and the provisional flag went
/// from true to false. Nothing moves on the wire, but the catalog hash covers
/// the flag, so the change is `InterfaceFrozen`, compatible, under its own
/// heading (driftsys/ridl#700).
#[test]
fn a_provisional_number_frozen_in_place_is_interface_frozen() {
    let old = package(
        vec![provisional("Doors", 1, door_opened("DoorState"))],
        vec![],
        vec![],
    );
    let new = package(
        vec![frozen("Doors", 1, door_opened("DoorState"))],
        vec![],
        vec![],
    );
    let report = diff_packages(&old, &new);
    assert_eq!(report.verdict, Verdict::Compatible);
    assert_eq!(
        report.changes,
        vec![change(
            "veh.cluster/Doors",
            Category::InterfaceFrozen,
            Verdict::Compatible,
            Some("1 (provisional)"),
            Some("1"),
        )]
    );
    assert_eq!(
        crate::heading(Category::InterfaceFrozen),
        Some("compatible on the wire, may change the catalog hash")
    );
    assert_eq!(crate::heading(Category::InterfaceNumberChanged), None);
}

/// A provisional number frozen as another number — the lock allocated a
/// number other than the provisional one — moves the routing key:
/// `InterfaceNumberChanged`, breaking, and no `InterfaceFrozen` beside it.
#[test]
fn a_provisional_number_frozen_as_another_number_is_interface_number_changed() {
    let old = package(
        vec![provisional("Doors", 2, door_opened("DoorState"))],
        vec![],
        vec![],
    );
    let new = package(
        vec![frozen("Doors", 1, door_opened("DoorState"))],
        vec![],
        vec![],
    );
    let report = diff_packages(&old, &new);
    assert_eq!(report.verdict, Verdict::Breaking);
    assert_eq!(
        report.changes,
        vec![change(
            "veh.cluster/Doors",
            Category::InterfaceNumberChanged,
            Verdict::Breaking,
            Some("2 (provisional)"),
            Some("1"),
        )]
    );
}

/// An old number 0 marks a snapshot written before the lock existed. It is
/// never allocated, so it is not compared with the new side's number or flag:
/// a pair matched by name across that transition reports nothing of its own.
#[test]
fn an_old_number_zero_is_not_compared() {
    let old = package(
        vec![interface("Doors", door_opened("DoorState"))],
        vec![],
        vec![],
    );
    for new_interface in [
        provisional("Doors", 2, door_opened("DoorState")),
        frozen("Doors", 3, door_opened("DoorState")),
    ] {
        let new = package(vec![new_interface], vec![], vec![]);
        let report = diff_packages(&old, &new);
        assert_eq!(report.verdict, Verdict::Identical);
        assert_eq!(report.changes, vec![]);
    }
}

/// Two provisional builds with the same number and the same flag report
/// nothing for the interface itself.
#[test]
fn an_unchanged_provisional_number_is_identical() {
    let side = || {
        package(
            vec![provisional("Doors", 1, door_opened("DoorState"))],
            vec![],
            vec![],
        )
    };
    let report = diff_packages(&side(), &side());
    assert_eq!(report.verdict, Verdict::Identical);
    assert_eq!(report.changes, vec![]);
}

/// A new number 0 is the reversed comparison: the new side is a snapshot
/// written before the lock existed. That number was never allocated either, so
/// it is not compared with the old side's number or flag.
#[test]
fn a_new_number_zero_is_not_compared() {
    let new = package(
        vec![interface("Doors", door_opened("DoorState"))],
        vec![],
        vec![],
    );
    let old = package(
        vec![provisional("Doors", 2, door_opened("DoorState"))],
        vec![],
        vec![],
    );
    let report = diff_packages(&old, &new);
    assert_eq!(report.verdict, Verdict::Identical);
    assert_eq!(report.changes, vec![]);
}

/// `inline_service` with its shape's number marked provisional — an inline
/// service with no lock entry.
fn provisional_inline_service(name: &str, number: u32, interactions: Vec<v2::Decl>) -> v2::Service {
    let mut service = inline_service(name, number, interactions);
    if let Some(v2::service_shape::Kind::Inline(shape)) = &mut service.shapes[0].kind {
        shape.provisional = true;
    }
    service
}

/// An inline shape's number is compared as a declared interface's is: the
/// same number frozen in place is `InterfaceFrozen`, compatible, under the
/// service's path.
#[test]
fn an_inline_shape_frozen_in_place_is_interface_frozen() {
    let old = package(
        vec![],
        vec![provisional_inline_service(
            "veh.cluster.Hvac",
            5,
            door_opened("DoorState"),
        )],
        vec![],
    );
    let new = package(
        vec![],
        vec![inline_service(
            "veh.cluster.Hvac",
            5,
            door_opened("DoorState"),
        )],
        vec![],
    );
    let report = diff_packages(&old, &new);
    assert_eq!(report.verdict, Verdict::Compatible);
    assert_eq!(
        report.changes,
        vec![change(
            "veh.cluster/veh.cluster.Hvac",
            Category::InterfaceFrozen,
            Verdict::Compatible,
            Some("5 (provisional)"),
            Some("5"),
        )]
    );
}

/// An inline shape whose provisional number is frozen as another number moves
/// the routing key: `InterfaceNumberChanged`, breaking.
#[test]
fn an_inline_shape_frozen_as_another_number_is_interface_number_changed() {
    let old = package(
        vec![],
        vec![provisional_inline_service(
            "veh.cluster.Hvac",
            6,
            door_opened("DoorState"),
        )],
        vec![],
    );
    let new = package(
        vec![],
        vec![inline_service(
            "veh.cluster.Hvac",
            5,
            door_opened("DoorState"),
        )],
        vec![],
    );
    let report = diff_packages(&old, &new);
    assert_eq!(report.verdict, Verdict::Breaking);
    assert_eq!(
        report.changes,
        vec![change(
            "veh.cluster/veh.cluster.Hvac",
            Category::InterfaceNumberChanged,
            Verdict::Breaking,
            Some("6 (provisional)"),
            Some("5"),
        )]
    );
}

/// An inline shape is an interface with its own number (lock design §3), so
/// it follows that number across a rename of its service: the shape is
/// `InterfaceRenamed` and its body is diffed, while the service itself — which
/// is identified by its global name, D-7 — is a removal plus an addition.
#[test]
fn an_inline_shape_follows_its_number_across_a_service_rename() {
    let old = package(
        vec![],
        vec![inline_service(
            "veh.cluster.Hvac",
            5,
            vec![event("cabinTemp", 1, "DoorState")],
        )],
        vec![],
    );
    let new = package(
        vec![],
        vec![inline_service(
            "veh.cluster.Climate",
            5,
            vec![
                event("cabinTemp", 1, "DoorState"),
                event("filterClogged", 2, "DoorState"),
            ],
        )],
        vec![],
    );
    let report = diff_packages(&old, &new);
    assert_eq!(
        report.changes,
        vec![
            change(
                "veh.cluster/veh.cluster.Climate",
                Category::InterfaceRenamed,
                Verdict::Compatible,
                Some("veh.cluster.Hvac"),
                Some("veh.cluster.Climate"),
            ),
            change(
                "veh.cluster/veh.cluster.Climate/filterClogged",
                Category::InteractionAppended,
                Verdict::Compatible,
                None,
                Some("event filterClogged"),
            ),
            change(
                "veh.cluster/veh.cluster.Hvac",
                Category::DeclRemoved,
                Verdict::Breaking,
                Some("service"),
                None,
            ),
            change(
                "veh.cluster/veh.cluster.Climate",
                Category::DeclAdded,
                Verdict::Compatible,
                None,
                Some("service"),
            ),
        ]
    );
    assert_eq!(
        report.verdict,
        Verdict::Breaking,
        "a service is identified by its global name, so the rename of the service is breaking \
         even though its shape kept its number"
    );
}

/// A renamed interface's member changes are classified as any other
/// interface's: the classifier re-finds the old side by number. The append
/// rule answers breaking when it cannot find the old body, so a compatible
/// verdict here proves the lookup.
#[test]
fn a_renamed_interfaces_member_change_classifies_as_before() {
    let old = package(
        vec![frozen("Doors", 1, door_opened("DoorState"))],
        vec![],
        vec![],
    );
    let new = package(
        vec![frozen(
            "DoorStatus",
            1,
            vec![
                event("doorOpened", 1, "DoorState"),
                event("doorClosed", 2, "DoorState"),
            ],
        )],
        vec![],
        vec![],
    );
    let report = diff_packages(&old, &new);
    assert_eq!(report.verdict, Verdict::Compatible, "{:?}", report.changes);
    assert_eq!(
        report.changes,
        vec![
            change(
                "veh.cluster/DoorStatus",
                Category::InterfaceRenamed,
                Verdict::Compatible,
                Some("Doors"),
                Some("DoorStatus"),
            ),
            change(
                "veh.cluster/DoorStatus/doorClosed",
                Category::InteractionAppended,
                Verdict::Compatible,
                None,
                Some("event doorClosed"),
            ),
        ]
    );
}

/// The JSON report is unchanged by the heading: a headed change carries the
/// same five fields as any other, and the report the same two.
#[test]
fn a_headed_change_renders_json_with_no_heading_field() {
    let old = package(
        vec![frozen("Doors", 1, door_opened("DoorState"))],
        vec![],
        vec![],
    );
    let new = package(
        vec![frozen("DoorStatus", 1, door_opened("DoorState"))],
        vec![],
        vec![],
    );
    let report = diff_packages(&old, &new);
    let value: serde_json::Value =
        serde_json::from_str(&render_json(&report)).expect("render_json emits valid JSON");

    let mut report_keys: Vec<&str> = value
        .as_object()
        .expect("the report is an object")
        .keys()
        .map(String::as_str)
        .collect();
    report_keys.sort_unstable();
    assert_eq!(report_keys, ["changes", "verdict"]);

    let change = &value["changes"][0];
    let mut change_keys: Vec<&str> = change
        .as_object()
        .expect("a change is an object")
        .keys()
        .map(String::as_str)
        .collect();
    change_keys.sort_unstable();
    assert_eq!(
        change_keys,
        ["after", "before", "category", "path", "verdict"]
    );
    assert_eq!(change["category"], "interface_renamed");
}

// --------------------------------------------------------------------------
// Doc fields (ADR-0026): a change to `doc`, `links`, `see` or `since` on any
// carrier is `DocOnly`.
// --------------------------------------------------------------------------

/// `set(level: Level)`, a command with one parameter.
fn command_with_param() -> v2::Decl {
    interaction(
        "set",
        1,
        v2::decl::Kind::CommandDef(v2::CommandDef {
            params: vec![v2::Param {
                name: "level".to_string(),
                r#type: Some(v2::FieldType {
                    optional: false,
                    kind: Some(v2::field_type::Kind::Named("Level".to_string())),
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
    )
}

fn only_doc_only(report: &crate::DiffReport, path: &str) {
    assert_eq!(
        report.changes,
        vec![change(
            path,
            Category::DocOnly,
            Verdict::Compatible,
            None,
            None
        )],
    );
    assert_eq!(report.verdict, Verdict::Compatible);
}

#[test]
fn a_parameter_doc_change_is_doc_only() {
    let old = pkg(
        "veh.cluster",
        interface("Control", vec![command_with_param()]),
    );
    let mut new = old.clone();
    let Some(v2::decl::Kind::CommandDef(def)) = &mut new.interfaces[0].interactions[0].kind else {
        panic!("not a command");
    };
    def.params[0].doc = "the requested level".to_string();
    def.params[0].links.push(v2::DocLink {
        text: "Level".to_string(),
        offset: 0,
        len: 5,
        target: "veh.cluster.Level".to_string(),
    });

    only_doc_only(&diff_packages(&old, &new), "veh.cluster/Control/set");
}

#[test]
fn a_since_change_is_doc_only() {
    let old = pkg(
        "veh.cluster",
        interface("Control", vec![command_with_param()]),
    );

    let mut on_interaction = old.clone();
    on_interaction.interfaces[0].interactions[0]
        .since
        .push("1.2".to_string());
    only_doc_only(
        &diff_packages(&old, &on_interaction),
        "veh.cluster/Control/set",
    );

    let mut on_interface = old.clone();
    on_interface.interfaces[0].since.push("1.2".to_string());
    only_doc_only(&diff_packages(&old, &on_interface), "veh.cluster/Control");
}

#[test]
fn a_see_change_on_a_declaration_or_a_service_is_doc_only() {
    let see = v2::DocLink {
        text: "Other".to_string(),
        target: "veh.cluster.Other".to_string(),
        ..Default::default()
    };
    let mut old = pkg(
        "veh.cluster",
        interface("Control", vec![command_with_param()]),
    );
    old.decls.push(v2::Decl {
        name: "Level".to_string(),
        kind: Some(v2::decl::Kind::TypeDef(v2::TypeDef::default())),
        ..Default::default()
    });
    old.services.push(v2::Service {
        name: "veh.cluster.Control".to_string(),
        ..Default::default()
    });

    let mut on_decl = old.clone();
    on_decl.decls[0].see.push(see.clone());
    only_doc_only(&diff_packages(&old, &on_decl), "veh.cluster/Level");

    let mut on_service = old.clone();
    on_service.services[0].see.push(see);
    only_doc_only(
        &diff_packages(&old, &on_service),
        "veh.cluster/veh.cluster.Control",
    );
}

/// A member of a struct, enum, enum set or union carries the same doc
/// fields. A change to them is `DocOnly` on the declaration, not a
/// `ConstraintChanged` on its body.
#[test]
fn a_member_doc_change_is_doc_only() {
    let field = v2::Field {
        name: "x".to_string(),
        ordinal: 1,
        ..Default::default()
    };
    let value = v2::EnumValue {
        name: "ON".to_string(),
        value: 1,
        ..Default::default()
    };
    let arm = v2::UnionArm {
        name: "a".to_string(),
        ordinal: 1,
        type_ref: "S".to_string(),
        ..Default::default()
    };
    let decl = |name: &str, kind| v2::Decl {
        name: name.to_string(),
        kind: Some(kind),
        ..Default::default()
    };
    let mut old = pkg("veh.cluster", interface("Control", Vec::new()));
    old.decls = vec![
        decl(
            "S",
            v2::decl::Kind::StructDef(v2::StructDef {
                members: vec![v2::StructMember {
                    member: Some(v2::struct_member::Member::Field(Box::new(field))),
                }],
                fixed_layout: false,
            }),
        ),
        decl(
            "E",
            v2::decl::Kind::EnumDef(v2::EnumDef {
                values: vec![value.clone()],
                ..Default::default()
            }),
        ),
        decl(
            "F",
            v2::decl::Kind::EnumSetDef(v2::EnumSetDef {
                bits: vec![value],
                ..Default::default()
            }),
        ),
        decl(
            "U",
            v2::decl::Kind::UnionDef(v2::UnionDef {
                arms: vec![arm],
                ..Default::default()
            }),
        ),
    ];

    let mut on_field = old.clone();
    if let Some(v2::decl::Kind::StructDef(def)) = &mut on_field.decls[0].kind
        && let Some(v2::struct_member::Member::Field(field)) = &mut def.members[0].member
    {
        field.doc = "documented".to_string();
    }
    only_doc_only(&diff_packages(&old, &on_field), "veh.cluster/S");

    let mut on_value = old.clone();
    if let Some(v2::decl::Kind::EnumDef(def)) = &mut on_value.decls[1].kind {
        def.values[0].since.push("1.2".to_string());
    }
    only_doc_only(&diff_packages(&old, &on_value), "veh.cluster/E");

    let mut on_bit = old.clone();
    if let Some(v2::decl::Kind::EnumSetDef(def)) = &mut on_bit.decls[2].kind {
        def.bits[0].doc = "documented".to_string();
    }
    only_doc_only(&diff_packages(&old, &on_bit), "veh.cluster/F");

    let mut on_arm = old.clone();
    if let Some(v2::decl::Kind::UnionDef(def)) = &mut on_arm.decls[3].kind {
        def.arms[0].see.push(v2::DocLink {
            text: "S".to_string(),
            target: "veh.cluster.S".to_string(),
            ..Default::default()
        });
    }
    only_doc_only(&diff_packages(&old, &on_arm), "veh.cluster/U");
}

// --------------------------------------------------------------------------
// Units — a frozen number is matched within the unit of its package, and a
// number the unit retired sanctions the removal whichever package held it.
// --------------------------------------------------------------------------

/// `package`, placed in `unit` under `name`.
fn in_unit(unit: &str, name: &str, package: v2::Package) -> v2::Package {
    v2::Package {
        name: name.to_string(),
        unit: unit.to_string(),
        ..package
    }
}

/// A frozen number that moved from one package of the unit to a sibling is
/// one interface: `InterfaceRenamed`, compatible, under the new package's
/// path, with the catalog names as its sides. `u.climate` sorts before
/// `u.cluster`, so its pair is walked first: the moved shape is claimed
/// before that walk, and is not also `DeclAdded`. `u.climate` is on both
/// sides on purpose: a package on the new side only is a package-level
/// `DeclAdded`, which is not what this test pins.
#[test]
fn a_frozen_number_moved_to_a_sibling_package_is_a_rename() {
    let speed = || frozen("Speed", 1, door_opened("DoorState"));
    let old = [
        in_unit("u", "u.cluster", package(vec![speed()], vec![], vec![])),
        in_unit("u", "u.climate", package(vec![], vec![], vec![])),
    ];
    let new = [
        in_unit("u", "u.cluster", package(vec![], vec![], vec![])),
        in_unit("u", "u.climate", package(vec![speed()], vec![], vec![])),
    ];
    let report = diff_sets(&old, &new);
    assert_eq!(report.verdict, Verdict::Compatible);
    assert_eq!(
        report.changes,
        vec![change(
            "u.climate/Speed",
            Category::InterfaceRenamed,
            Verdict::Compatible,
            Some("cluster.Speed"),
            Some("climate.Speed"),
        )]
    );
}

/// The body of a moved interface is compared as any other pair's, under the
/// new package's path, and classified against the package that holds it: an
/// appended interaction is compatible.
#[test]
fn a_moved_interface_has_its_body_compared_and_classified() {
    let old = [
        in_unit(
            "u",
            "u.cluster",
            package(
                vec![frozen("Speed", 1, door_opened("DoorState"))],
                vec![],
                vec![],
            ),
        ),
        in_unit("u", "u.climate", package(vec![], vec![], vec![])),
    ];
    let new = [
        in_unit("u", "u.cluster", package(vec![], vec![], vec![])),
        in_unit(
            "u",
            "u.climate",
            package(
                vec![frozen(
                    "Speed",
                    1,
                    vec![
                        event("doorOpened", 1, "DoorState"),
                        event("doorClosed", 2, "DoorState"),
                    ],
                )],
                vec![],
                vec![],
            ),
        ),
    ];
    let report = diff_sets(&old, &new);
    assert_eq!(report.verdict, Verdict::Compatible);
    assert_eq!(
        report
            .changes
            .iter()
            .map(|change| (change.path.as_str(), change.category, change.verdict))
            .collect::<Vec<_>>(),
        vec![
            (
                "u.climate/Speed",
                Category::InterfaceRenamed,
                Verdict::Compatible
            ),
            (
                "u.climate/Speed/doorClosed",
                Category::InteractionAppended,
                Verdict::Compatible
            ),
        ]
    );
}

/// A number the unit retired sanctions the removal in whichever package held
/// it: the retired entry is carried by the unit's anchor package under its
/// lock key, `cluster.Old` on `u`.
#[test]
fn a_retired_number_carried_by_the_anchor_sanctions_a_removal_in_a_sibling() {
    let old = [
        in_unit("u", "u", package(vec![], vec![], vec![])),
        in_unit(
            "u",
            "u.cluster",
            package(
                vec![frozen("Old", 3, door_opened("DoorState"))],
                vec![],
                vec![],
            ),
        ),
    ];
    let new = [
        in_unit(
            "u",
            "u",
            package(vec![], vec![], vec![retired("cluster.Old", 3)]),
        ),
        in_unit("u", "u.cluster", package(vec![], vec![], vec![])),
    ];
    let report = diff_sets(&old, &new);
    assert_eq!(report.verdict, Verdict::Compatible);
    assert_eq!(
        report.changes,
        vec![change(
            "u.cluster/Old",
            Category::InterfaceRetired,
            Verdict::Compatible,
            Some("interface"),
            Some("retired"),
        )]
    );
}

/// A package gone from the new side while its unit is still there is read
/// shape by shape, not as one package-level `DeclRemoved`: a number the unit
/// retired is `InterfaceRetired`.
#[test]
fn a_retired_number_sanctions_the_removal_of_a_package_of_a_living_unit() {
    let old = [
        in_unit("u", "u", package(vec![], vec![], vec![])),
        in_unit(
            "u",
            "u.cluster",
            package(
                vec![frozen("Old", 3, door_opened("DoorState"))],
                vec![],
                vec![],
            ),
        ),
    ];
    let new = [in_unit(
        "u",
        "u",
        package(vec![], vec![], vec![retired("cluster.Old", 3)]),
    )];
    let report = diff_sets(&old, &new);
    assert_eq!(report.verdict, Verdict::Compatible);
    assert_eq!(
        report.changes,
        vec![change(
            "u.cluster/Old",
            Category::InterfaceRetired,
            Verdict::Compatible,
            Some("interface"),
            Some("retired"),
        )]
    );
}

/// In a package gone from a living unit, a shape whose number moved to a
/// sibling is `InterfaceRenamed`; a shape that is neither moved nor retired,
/// and every other declaration of the package, is `DeclRemoved` on its own
/// line. A package whose whole unit is gone stays one package-level
/// `DeclRemoved` (`a_new_package_is_compatible_and_a_dropped_one_is_breaking`).
#[test]
fn a_package_gone_from_a_living_unit_is_read_declaration_by_declaration() {
    let speed = || frozen("Speed", 1, door_opened("DoorState"));
    let mut cluster = package(
        vec![speed(), frozen("Gone", 2, door_opened("DoorState"))],
        vec![],
        vec![],
    );
    cluster.decls.push(v2::Decl {
        name: "Level".to_string(),
        ..Default::default()
    });
    let old = [
        in_unit("u", "u", package(vec![], vec![], vec![])),
        in_unit("u", "u.cluster", cluster),
    ];
    let new = [in_unit("u", "u", package(vec![speed()], vec![], vec![]))];
    let report = diff_sets(&old, &new);
    assert_eq!(report.verdict, Verdict::Breaking);
    assert_eq!(
        report.changes,
        vec![
            change(
                "u.cluster/Level",
                Category::DeclRemoved,
                Verdict::Breaking,
                Some("declaration"),
                None,
            ),
            change(
                "u.cluster/Gone",
                Category::DeclRemoved,
                Verdict::Breaking,
                Some("interface"),
                None,
            ),
            change(
                "u/Speed",
                Category::InterfaceRenamed,
                Verdict::Compatible,
                Some("cluster.Speed"),
                Some("Speed"),
            ),
        ]
    );
}

/// A snapshot written before the IR carried `unit` has an empty one, and is
/// its own unit: for the root package, that unit is the one the new side
/// records, so the two match number for number.
#[test]
fn a_snapshot_without_a_unit_is_its_own_unit() {
    let foo = || frozen("Foo", 1, door_opened("DoorState"));
    let old = [in_unit("", "p", package(vec![foo()], vec![], vec![]))];
    let new = [in_unit("p", "p", package(vec![foo()], vec![], vec![]))];
    let report = diff_sets(&old, &new);
    assert_eq!(report.verdict, Verdict::Identical);
    assert_eq!(report.changes, vec![]);
}

/// For a package below the root, the unit an old snapshot without `unit`
/// stands for is the package itself, and the new side's unit is another one:
/// no number is matched across them, which is why the migration publishes a
/// new baseline.
#[test]
fn a_sub_package_snapshot_without_a_unit_is_outside_the_new_unit() {
    let speed = || frozen("Speed", 1, door_opened("DoorState"));
    let old = [in_unit(
        "",
        "u.cluster",
        package(vec![speed()], vec![], vec![]),
    )];
    let new = [in_unit(
        "u",
        "u.cluster",
        package(vec![speed()], vec![], vec![]),
    )];
    let report = diff_sets(&old, &new);
    assert_eq!(report.verdict, Verdict::Breaking);
    assert_eq!(
        report
            .changes
            .iter()
            .map(|change| (change.path.as_str(), change.category))
            .collect::<Vec<_>>(),
        vec![
            ("u.cluster/Speed", Category::DeclRemoved),
            ("u.cluster/Speed", Category::DeclAdded),
        ]
    );
}

// --------------------------------------------------------------------------
// Enum and enum-set slots — the slot is the explicit number, not the position.
// --------------------------------------------------------------------------

/// A package holding one declaration `name` of `kind`.
fn with_decl(name: &str, kind: v2::decl::Kind) -> v2::Package {
    let mut package = package(vec![], vec![], vec![]);
    package.decls = vec![v2::Decl {
        name: name.to_string(),
        kind: Some(kind),
        ..Default::default()
    }];
    package
}

/// Enum values or enum-set bits, each with its explicit number.
fn numbered(members: &[(&str, i64)]) -> Vec<v2::EnumValue> {
    members
        .iter()
        .map(|(name, value)| v2::EnumValue {
            name: name.to_string(),
            value: *value,
            ..Default::default()
        })
        .collect()
}

fn enum_def(members: &[(&str, i64)]) -> v2::decl::Kind {
    v2::decl::Kind::EnumDef(v2::EnumDef {
        values: numbered(members),
        ..Default::default()
    })
}

fn enum_set_def(members: &[(&str, i64)]) -> v2::decl::Kind {
    v2::decl::Kind::EnumSetDef(v2::EnumSetDef {
        bits: numbered(members),
        ..Default::default()
    })
}

/// A textual reorder of an enum body moves no explicit number, so nothing
/// moves on the wire. The catalog hash covers the order of the values when an
/// interface reaches the enum: the change is `EnumReordered` on the container,
/// compatible, with no detail.
#[test]
fn an_enum_pure_reorder_is_enum_reordered() {
    let old = with_decl("Mode", enum_def(&[("OFF", 0), ("ON", 1)]));
    let new = with_decl("Mode", enum_def(&[("ON", 1), ("OFF", 0)]));
    let report = diff_packages(&old, &new);
    assert_eq!(report.verdict, Verdict::Compatible);
    assert_eq!(
        report.changes,
        vec![Change {
            old_ordinal: None,
            old_was_tombstone: false,
            pattern_sides: (false, false),
            path: "veh.cluster/Mode".to_string(),
            category: Category::EnumReordered,
            verdict: Verdict::Compatible,
            before: None,
            after: None,
        }]
    );
    assert_eq!(
        crate::heading(Category::EnumReordered),
        Some("compatible on the wire, may change the catalog hash"),
    );
}

/// A textual reorder of an enum-set body moves no bit, so it is
/// `EnumReordered` on the container, compatible.
#[test]
fn an_enum_set_pure_reorder_is_enum_reordered() {
    let old = with_decl("Flags", enum_set_def(&[("A", 0), ("B", 1)]));
    let new = with_decl("Flags", enum_set_def(&[("B", 1), ("A", 0)]));
    let report = diff_packages(&old, &new);
    assert_eq!(report.verdict, Verdict::Compatible);
    assert_eq!(
        report.changes,
        vec![Change {
            old_ordinal: None,
            old_was_tombstone: false,
            pattern_sides: (false, false),
            path: "veh.cluster/Flags".to_string(),
            category: Category::EnumReordered,
            verdict: Verdict::Compatible,
            before: None,
            after: None,
        }]
    );
}

/// Enum values renumbered in place — the text order is kept — are each
/// `MemberReordered` with the old and new explicit number as a `value`
/// detail. Every difference between the two bodies is a changed number, so the
/// container's `ConstraintChanged` is not reported beside them.
#[test]
fn an_enum_renumber_is_member_reordered_with_the_value() {
    let old = with_decl("Mode", enum_def(&[("OFF", 0), ("ON", 1)]));
    let new = with_decl("Mode", enum_def(&[("OFF", 1), ("ON", 0)]));
    let report = diff_packages(&old, &new);
    let summary: Vec<_> = report
        .changes
        .iter()
        .map(|change| {
            (
                change.path.as_str(),
                change.category,
                change.before.as_deref(),
                change.after.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        summary,
        vec![
            (
                "veh.cluster/Mode/OFF",
                Category::MemberReordered,
                Some("value 0"),
                Some("value 1"),
            ),
            (
                "veh.cluster/Mode/ON",
                Category::MemberReordered,
                Some("value 1"),
                Some("value 0"),
            ),
        ]
    );
}

/// An enum body with the given values and the given retired numbers.
fn enum_with_reserved(members: &[(&str, i64)], retired: &[i64]) -> v2::decl::Kind {
    v2::decl::Kind::EnumDef(v2::EnumDef {
        values: numbered(members),
        reserved: retired
            .iter()
            .map(|value| v2::Reserved {
                value: Some(*value),
                ..Default::default()
            })
            .collect(),
        open: false,
    })
}

/// A reserved list reordered with nothing else changed is `EnumReordered`,
/// like a reorder of the values.
#[test]
fn an_enum_reserved_list_reorder_is_enum_reordered() {
    let old = with_decl("Mode", enum_with_reserved(&[("OFF", 0)], &[3, 4]));
    let new = with_decl("Mode", enum_with_reserved(&[("OFF", 0)], &[4, 3]));
    let report = diff_packages(&old, &new);
    assert_eq!(report.verdict, Verdict::Compatible);
    let summary: Vec<_> = report
        .changes
        .iter()
        .map(|change| (change.path.as_str(), change.category))
        .collect();
    assert_eq!(summary, vec![("veh.cluster/Mode", Category::EnumReordered)]);
}

/// Two values that swap their numbers, in an edit that also retires another
/// number, report the changed numbers and the container's `ConstraintChanged`:
/// the reserved list is a difference that is not a changed number, so it must
/// not hide behind the `MemberReordered` lines.
#[test]
fn an_enum_renumber_beside_a_reserved_list_change_keeps_constraint_changed() {
    let old = with_decl("Mode", enum_with_reserved(&[("OFF", 0), ("ON", 1)], &[]));
    let new = with_decl("Mode", enum_with_reserved(&[("OFF", 1), ("ON", 0)], &[5]));
    let report = diff_packages(&old, &new);
    assert_eq!(report.verdict, Verdict::Breaking);
    let summary: Vec<_> = report
        .changes
        .iter()
        .map(|change| (change.path.as_str(), change.category))
        .collect();
    assert_eq!(
        summary,
        vec![
            ("veh.cluster/Mode/OFF", Category::MemberReordered),
            ("veh.cluster/Mode/ON", Category::MemberReordered),
            ("veh.cluster/Mode", Category::ConstraintChanged),
        ]
    );
}

/// Two values that swap their numbers, in an edit that also reorders the
/// reserved list with no entry changed, report the changed numbers alone: a
/// reordered reserved list is order only, so it adds no `ConstraintChanged`
/// on the container.
#[test]
fn an_enum_renumber_beside_a_reserved_list_reorder_reports_only_the_values() {
    let old = with_decl(
        "Mode",
        enum_with_reserved(&[("OFF", 0), ("ON", 1)], &[3, 4]),
    );
    let new = with_decl(
        "Mode",
        enum_with_reserved(&[("OFF", 1), ("ON", 0)], &[4, 3]),
    );
    let report = diff_packages(&old, &new);
    assert_eq!(report.verdict, Verdict::Breaking);
    let summary: Vec<_> = report
        .changes
        .iter()
        .map(|change| (change.path.as_str(), change.category))
        .collect();
    assert_eq!(
        summary,
        vec![
            ("veh.cluster/Mode/OFF", Category::MemberReordered),
            ("veh.cluster/Mode/ON", Category::MemberReordered),
        ]
    );
}

/// An enum-set bit renumbered beside a change to the set's backing enum
/// reports the container's `ConstraintChanged` as well.
#[test]
fn an_enum_set_renumber_beside_another_change_keeps_constraint_changed() {
    let old = with_decl("Flags", enum_set_def(&[("A", 0), ("B", 1)]));
    let mut new = with_decl("Flags", enum_set_def(&[("A", 2), ("B", 1)]));
    if let Some(v2::decl::Kind::EnumSetDef(def)) = &mut new.decls[0].kind {
        def.backing_enum = Some("Mode".to_string());
    }
    let report = diff_packages(&old, &new);
    let summary: Vec<_> = report
        .changes
        .iter()
        .map(|change| (change.path.as_str(), change.category))
        .collect();
    assert_eq!(
        summary,
        vec![
            ("veh.cluster/Flags/A", Category::MemberReordered),
            ("veh.cluster/Flags", Category::ConstraintChanged),
        ]
    );
}

/// An enum-set bit renumbered with nothing else changed reports the bit alone,
/// with no `ConstraintChanged` on the container.
#[test]
fn an_enum_set_renumber_alone_reports_only_the_bit() {
    let old = with_decl("Flags", enum_set_def(&[("A", 0), ("B", 1)]));
    let new = with_decl("Flags", enum_set_def(&[("B", 1), ("A", 2)]));
    let report = diff_packages(&old, &new);
    let summary: Vec<_> = report
        .changes
        .iter()
        .map(|change| {
            (
                change.path.as_str(),
                change.category,
                change.before.as_deref(),
                change.after.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        summary,
        vec![(
            "veh.cluster/Flags/A",
            Category::MemberReordered,
            Some("bit 0"),
            Some("bit 2"),
        )]
    );
}

/// The snapshot loader stays reachable under its earlier path, re-exported
/// from `ridl-ir` (ADR-0008 decision 9): this fails to compile without the
/// re-export.
#[test]
fn the_snapshot_loader_is_re_exported() {
    let load: fn(&std::path::Path) -> Result<v2::Package, crate::LoadError> = crate::load_ir_json;
    let _ = load;
}

// ==========================================================================
// The podbuf break rules: an append to a struct nested inline in a head.
// ==========================================================================

mod podbuf {
    use ridl_ir::v2;

    use crate::{Category, Verdict, diff_refs_with, render_text};

    #[test]
    fn remote_inline_growth_without_local_append_is_breaking() {
        let local = package(
            "app.api",
            vec![struct_decl(
                "Sample",
                vec![
                    field("reading", 1, named("dep.types.Reading")),
                    field("sequence", 2, wide()),
                ],
            )],
        );
        let old_remote = package(
            "dep.types",
            vec![struct_decl("Reading", vec![field("value", 1, wide())])],
        );
        let new_remote = package(
            "dep.types",
            vec![struct_decl(
                "Reading",
                vec![field("value", 1, wide()), field("extra", 2, wide())],
            )],
        );
        let report = crate::diff_refs_with_contexts(
            &[&local],
            &[&local],
            &[&old_remote],
            &[&new_remote],
            &["podbuf"],
        )
        .unwrap();
        let change = report
            .changes
            .iter()
            .find(|change| crate::category_word(change.category) == "podbuf_remote_inline_growth")
            .expect("remote inline growth must be reported without a local append");
        assert_eq!(change.path, "app.api/Sample/reading");
        assert_eq!(change.before.as_deref(), Some("dep.types.Reading: 8"));
        assert_eq!(change.after.as_deref(), Some("dep.types.Reading: 16"));
        assert_eq!(change.verdict, Verdict::Breaking);
    }

    #[test]
    fn partial_context_report_retains_known_verdicts_and_local_ownership() {
        let unknown = package(
            "unknown",
            vec![struct_decl("S", vec![field("x", 1, named("absent.S"))])],
        );
        let known = remote_holder(named("dep.types.Reading"));
        let local_dep = package(
            "local.dep",
            vec![struct_decl("S", vec![field("x", 1, wide())])],
        );
        let local_user = package(
            "local.user",
            vec![struct_decl("S", vec![field("x", 1, named("local.dep.S"))])],
        );
        let old_remote = remote_reading(false);
        let new_remote = remote_reading(true);
        let packages = [&unknown, &known, &local_dep, &local_user];
        let (report, issues) = crate::diff_refs_with_contexts_partial(
            &packages,
            &packages,
            &[&old_remote],
            &[&new_remote],
            &["podbuf"],
        );
        assert_eq!(
            issues.len(),
            2,
            "only the unknown remote has missing evidence on each side"
        );
        assert!(issues.iter().all(|issue| issue.path == "unknown/S/x"));
        let verdicts = crate::UnitVerdicts::from_refs(&report, &packages, &packages);
        assert_eq!(verdicts.verdict("app.api"), Verdict::Breaking);
        assert_eq!(verdicts.verdict("local.user"), Verdict::Identical);
        assert_eq!(verdicts.verdict("local.dep"), Verdict::Identical);
        assert!(
            crate::diff_refs_with_contexts(
                &packages,
                &packages,
                &[&old_remote],
                &[&new_remote],
                &["podbuf"]
            )
            .is_err()
        );
    }

    fn remote_reading(extra: bool) -> v2::Package {
        let mut members = vec![field("value", 1, wide())];
        if extra {
            members.push(field("extra", 2, wide()));
        }
        package("dep.types", vec![struct_decl("Reading", members)])
    }

    fn remote_holder(ty: v2::FieldType) -> v2::Package {
        package(
            "app.api",
            vec![struct_decl(
                "Sample",
                vec![field("reading", 1, ty), field("sequence", 2, wide())],
            )],
        )
    }

    fn checked_remote(
        local: &v2::Package,
        old: &v2::Package,
        new: &v2::Package,
        encodings: &[&str],
    ) -> crate::DiffReport {
        crate::diff_refs_with_contexts(&[local], &[local], &[old], &[new], encodings).unwrap()
    }

    fn remote_changes(report: &crate::DiffReport) -> Vec<&crate::Change> {
        report
            .changes
            .iter()
            .filter(|c| c.category == Category::PodbufRemoteInlineGrowth)
            .collect()
    }

    #[test]
    fn remote_dropped_or_retyped_holder_does_not_require_new_context() {
        let old = remote_holder(named("dep.types.Reading"));
        let remote = remote_reading(false);
        for (new, path, category) in [
            (
                package(
                    "app.api",
                    vec![struct_decl("Sample", vec![field("sequence", 2, wide())])],
                ),
                "app.api/Sample/reading",
                Category::DeclRemoved,
            ),
            (
                remote_holder(wide()),
                "app.api/Sample",
                Category::ConstraintChanged,
            ),
        ] {
            let (report, issues) = crate::diff_refs_with_contexts_partial(
                &[&old],
                &[&new],
                &[&remote],
                &[],
                &["podbuf"],
            );
            assert!(issues.is_empty(), "{issues:?}");
            assert_eq!(report.verdict, Verdict::Breaking);
            assert!(remote_changes(&report).is_empty(), "{report:?}");
            assert!(
                report
                    .changes
                    .iter()
                    .any(|c| c.path == path && c.category == category),
                "{report:?}"
            );
        }
    }

    fn assert_changed_holder_ignores_new_remote(new: v2::Package, remote: v2::Package) {
        let old = remote_holder(named("dep.types.Reading"));
        let old_remote = remote_reading(false);
        let (report, issues) = crate::diff_refs_with_contexts_partial(
            &[&old],
            &[&new],
            &[&old_remote],
            &[&remote],
            &["podbuf"],
        );
        assert!(issues.is_empty(), "{issues:?}");
        assert!(remote_changes(&report).is_empty(), "{report:?}");
        assert_eq!(report.verdict, Verdict::Breaking);
    }

    fn dropped_remote_holder() -> v2::Package {
        package(
            "app.api",
            vec![struct_decl("Sample", vec![field("sequence", 2, wide())])],
        )
    }

    #[test]
    fn remote_dropped_holder_ignores_grown_new_remote() {
        // Mutation: measure new heads even when require_new is false.
        assert_changed_holder_ignores_new_remote(dropped_remote_holder(), remote_reading(true));
    }

    #[test]
    fn remote_dropped_holder_ignores_new_remote_kind_change() {
        // Mutation: check new declaration kinds even when require_new is false.
        let remote = package(
            "dep.types",
            vec![typl_decl("Reading", super::enum_def(&[("OFF", 0)]))],
        );
        assert_changed_holder_ignores_new_remote(dropped_remote_holder(), remote);
    }

    #[test]
    fn remote_dropped_holder_ignores_unlayable_new_remote() {
        // Mutation: lay out new declarations even when require_new is false.
        let remote = package(
            "dep.types",
            vec![struct_decl(
                "Reading",
                vec![field("recursive", 1, named("Reading"))],
            )],
        );
        assert_changed_holder_ignores_new_remote(dropped_remote_holder(), remote);
    }

    #[test]
    fn remote_retyped_holder_ignores_grown_new_remote() {
        // Mutation: measure new heads even when require_new is false.
        assert_changed_holder_ignores_new_remote(remote_holder(wide()), remote_reading(true));
    }

    #[test]
    fn remote_moved_out_of_workspace_requires_new_evidence() {
        // Mutation: both passes use old_holders to populate locals.
        let local = remote_holder(named("dep.types.Reading"));
        let remote = remote_reading(false);
        let (_, issues) = crate::diff_refs_with_contexts_partial(
            &[&local, &remote],
            &[&local],
            &[],
            &[],
            &["podbuf"],
        );
        assert_eq!(
            issues,
            vec![crate::ContextIssue {
                path: "app.api/Sample/reading".into(),
                declaration: "dep.types.Reading".into(),
                side: crate::ContextSide::New,
                reason: crate::ContextIssueReason::Missing,
            }]
        );
    }

    #[test]
    fn remote_unresolved_payload_root_records_each_sides_issue() {
        // Mutation: record unresolved names only when fixed is true.
        let mut local = package("app.api", vec![]);
        local.interfaces = vec![super::interface(
            "Api",
            vec![fixed("reading", 1, named("dep.types.Reading"))],
        )];
        let remote = remote_reading(false);
        for side in [crate::ContextSide::Old, crate::ContextSide::New] {
            let context = [&remote];
            let (old, new) = match side {
                crate::ContextSide::Old => (&[][..], &context[..]),
                crate::ContextSide::New => (&context[..], &[][..]),
            };
            let (_, issues) =
                crate::diff_refs_with_contexts_partial(&[&local], &[&local], old, new, &["podbuf"]);
            assert_eq!(
                issues,
                vec![crate::ContextIssue {
                    path: "app.api/Api/reading".into(),
                    declaration: "dep.types.Reading".into(),
                    side,
                    reason: crate::ContextIssueReason::Missing,
                }]
            );
        }
    }

    fn remote_enums(values: &[(&str, i64)], open: bool) -> v2::Package {
        let mut mode = super::enum_def(values);
        let mut flags = super::enum_set_def(values);
        if let v2::decl::Kind::EnumDef(def) = &mut mode {
            def.open = open;
        }
        if let v2::decl::Kind::EnumSetDef(def) = &mut flags {
            def.width = v2::IntWidth::U8 as i32;
            def.open = open;
        }
        package(
            "dep.types",
            vec![
                typl_decl("Mode", mode),
                typl_decl("Flags", flags),
                struct_decl(
                    "Pair",
                    vec![
                        field("mode", 1, named("Mode")),
                        field("mode_again", 2, named("Mode")),
                        field("flags", 3, named("Flags")),
                        field("flags_again", 4, named("Flags")),
                    ],
                ),
            ],
        )
    }

    fn strict_appends(report: &crate::DiffReport) -> Vec<&crate::Change> {
        report
            .changes
            .iter()
            .filter(|c| c.category == Category::StrictEnumAppend)
            .collect()
    }

    #[test]
    fn remote_strict_enum_appends_break_every_encoding_once_per_path_and_declaration() {
        // Mutations: skip enum sets; report per use; deduplicate across paths
        // or declarations; make severity depend on the selected encoding.
        let local = package(
            "app.api",
            vec![struct_decl(
                "Sample",
                vec![
                    field("first", 1, named("dep.types.Pair")),
                    field("second", 2, named("dep.types.Pair")),
                ],
            )],
        );
        let old = remote_enums(&[("A", 0), ("B", 1)], false);
        let new = remote_enums(&[("A", 0), ("B", 1), ("C", 2), ("D", 3)], false);
        for encodings in [
            vec![],
            vec!["proto3"],
            vec!["flatbuffers"],
            vec!["podbuf"],
            vec!["proto3", "flatbuffers", "podbuf"],
        ] {
            let report = checked_remote(&local, &old, &new, &encodings);
            let changes = strict_appends(&report);
            assert_eq!(changes.len(), 4, "{report:?}");
            assert_eq!(report.verdict, Verdict::Breaking);
            for path in ["app.api/Sample/first", "app.api/Sample/second"] {
                for declaration in ["dep.types.Mode", "dep.types.Flags"] {
                    let matching: Vec<_> = changes
                        .iter()
                        .filter(|c| {
                            c.path == path
                                && c.before.as_deref() == Some(&format!("{declaration}: A, B"))
                        })
                        .collect();
                    assert_eq!(matching.len(), 1, "{report:?}");
                    assert_eq!(
                        matching[0].after.as_deref(),
                        Some(format!("{declaration}: A, B, C, D").as_str())
                    );
                    assert_eq!(matching[0].verdict, Verdict::Breaking);
                }
            }
        }
    }

    #[test]
    fn remote_strict_enum_set_append_at_bit_32_draws_no_width_line() {
        let local = remote_holder(array(named("dep.types.Flags"), 0, 4));
        assert_remote_strict_flags_only(&local, "app.api/Sample/reading");
    }

    #[test]
    fn remote_strict_enum_set_append_at_bit_32_in_a_stream_draws_no_width_line() {
        let mut local = package("app.api", vec![]);
        local.interfaces = vec![super::interface(
            "Api",
            vec![query("receive", 1, vec![], named_flags_stream())],
        )];
        assert_remote_strict_flags_only(&local, "app.api/Api/receive");
    }

    #[track_caller]
    fn assert_remote_strict_flags_only(local: &v2::Package, path: &str) {
        let strict_flags = |count, width| {
            let mut remote = remote_flags(count, width);
            if let Some(v2::decl::Kind::EnumSetDef(def)) = &mut remote.decls[0].kind {
                def.open = false;
            }
            remote
        };
        let old = strict_flags(32, v2::IntWidth::U32);
        let new = strict_flags(33, v2::IntWidth::U64);
        for encodings in [
            vec![],
            vec!["proto3"],
            vec!["flatbuffers"],
            vec!["podbuf"],
            vec!["proto3", "flatbuffers", "podbuf"],
        ] {
            let report = checked_remote(local, &old, &new, &encodings);
            assert_eq!(report.changes.len(), 1, "{report:?}");
            let change = &report.changes[0];
            assert_eq!(change.category, Category::StrictEnumAppend);
            assert_eq!(change.path, path);
            assert_eq!(change.verdict, Verdict::Breaking);
            assert_eq!(report.verdict, Verdict::Breaking);
        }
    }

    #[test]
    fn remote_strict_enum_append_beside_podbuf_remote_inline_growth() {
        // Mutations: suppress strict appends or inline growth at the same consumer path.
        let fixed_struct = |name, members| {
            typl_decl(
                name,
                v2::decl::Kind::StructDef(v2::StructDef {
                    members,
                    fixed_layout: true,
                }),
            )
        };
        let local = package(
            "app.api",
            vec![fixed_struct(
                "Sample",
                vec![
                    field("reading", 1, named("dep.types.Reading")),
                    field("sequence", 2, wide()),
                ],
            )],
        );
        let remote = |count, width| {
            let mut remote = remote_flags(count, width);
            if let Some(v2::decl::Kind::EnumSetDef(def)) = &mut remote.decls[0].kind {
                def.open = false;
            }
            remote.decls.push(fixed_struct(
                "Reading",
                vec![
                    field("first", 1, named("Flags")),
                    field("second", 2, named("Flags")),
                ],
            ));
            remote
        };
        let old = remote(32, v2::IntWidth::U32);
        let new = remote(33, v2::IntWidth::U64);
        let report = checked_remote(&local, &old, &new, &["podbuf"]);
        let changes: Vec<_> = report
            .changes
            .iter()
            .map(|change| {
                (
                    change.category,
                    change.path.as_str(),
                    change.before.as_deref(),
                    change.after.as_deref(),
                    change.verdict,
                )
            })
            .collect();
        assert_eq!(
            changes,
            vec![
                (
                    Category::PodbufRemoteInlineGrowth,
                    "app.api/Sample/reading",
                    Some("dep.types.Flags: 4"),
                    Some("dep.types.Flags: 8"),
                    Verdict::Breaking,
                ),
                (
                    Category::PodbufRemoteInlineGrowth,
                    "app.api/Sample/reading",
                    Some("dep.types.Reading: 8"),
                    Some("dep.types.Reading: 16"),
                    Verdict::Breaking,
                ),
                (
                    Category::StrictEnumAppend,
                    "app.api/Sample/reading",
                    Some(concat!(
                        "dep.types.Flags: F0, F1, F2, F3, F4, F5, F6, F7, ",
                        "F8, F9, F10, F11, F12, F13, F14, F15, F16, F17, ",
                        "F18, F19, F20, F21, F22, F23, F24, F25, F26, F27, ",
                        "F28, F29, F30, F31"
                    )),
                    Some(concat!(
                        "dep.types.Flags: F0, F1, F2, F3, F4, F5, F6, F7, ",
                        "F8, F9, F10, F11, F12, F13, F14, F15, F16, F17, ",
                        "F18, F19, F20, F21, F22, F23, F24, F25, F26, F27, ",
                        "F28, F29, F30, F31, F32"
                    )),
                    Verdict::Breaking,
                ),
            ],
            "{report:?}"
        );
        assert_eq!(report.verdict, Verdict::Breaking);
        assert!(report.system.is_empty(), "{report:?}");
    }

    #[test]
    fn remote_strict_enum_append_reaches_a_stream_parameter() {
        let mut local = package("app.api", vec![]);
        local.interfaces = vec![super::interface(
            "Api",
            vec![command(
                "send",
                1,
                vec![param(
                    "items",
                    v2::FieldType {
                        optional: false,
                        kind: Some(v2::field_type::Kind::Stream(v2::StreamType {
                            element: Some(v2::stream_type::Element::Named("dep.types.Mode".into())),
                        })),
                    },
                )],
            )],
        )];
        let report = checked_remote(
            &local,
            &remote_enums(&[("A", 0)], false),
            &remote_enums(&[("A", 0), ("B", 1)], false),
            &[],
        );
        assert_eq!(report.changes.len(), 1, "{report:?}");
        let change = &report.changes[0];
        assert_eq!(change.category, Category::StrictEnumAppend);
        assert_eq!(change.path, "app.api/Api/send");
        assert_eq!(change.before.as_deref(), Some("dep.types.Mode: A"));
        assert_eq!(change.after.as_deref(), Some("dep.types.Mode: A, B"));
        assert_eq!(change.verdict, Verdict::Breaking);
        assert_eq!(report.verdict, Verdict::Breaking);
    }

    #[test]
    fn remote_strict_enum_append_ignores_open_declarations() {
        // Mutation: drop the open gate.
        let local = remote_holder(named("dep.types.Pair"));
        let report = checked_remote(
            &local,
            &remote_enums(&[("A", 0)], true),
            &remote_enums(&[("A", 0), ("B", 1)], true),
            &[],
        );
        assert!(strict_appends(&report).is_empty(), "{report:?}");
    }

    #[test]
    fn remote_strict_enum_append_ignores_non_appends() {
        // Mutations: accept reorder, removal, renumber, insertion, or no addition.
        let local = remote_holder(named("dep.types.Pair"));
        let old = remote_enums(&[("A", 0), ("B", 2)], false);
        for values in [
            vec![("A", 0), ("B", 2)],
            vec![("B", 2), ("A", 0)],
            vec![("A", 0), ("C", 3)],
            vec![("A", 0), ("B", 1), ("C", 3)],
            vec![("A", 0), ("B", 2), ("C", 1)],
        ] {
            let report = checked_remote(&local, &old, &remote_enums(&values, false), &[]);
            assert!(strict_appends(&report).is_empty(), "{values:?}: {report:?}");
        }
    }

    #[test]
    fn remote_strict_enum_append_reports_a_reorder_with_an_append() {
        // Mutation: require the old values to keep their positions.
        let local = remote_holder(named("dep.types.Pair"));
        let old = remote_enums(&[("A", 0), ("B", 2)], false);
        let new = remote_enums(&[("B", 2), ("A", 0), ("C", 3)], false);
        let report = checked_remote(&local, &old, &new, &[]);
        let lines: Vec<_> = strict_appends(&report)
            .iter()
            .map(|c| (c.before.as_deref(), c.after.as_deref(), c.verdict))
            .collect();
        assert_eq!(
            lines,
            vec![
                (
                    Some("dep.types.Flags: A, B"),
                    Some("dep.types.Flags: B, A, C"),
                    Verdict::Breaking
                ),
                (
                    Some("dep.types.Mode: A, B"),
                    Some("dep.types.Mode: B, A, C"),
                    Verdict::Breaking
                ),
            ],
            "{report:?}"
        );
        assert_eq!(report.verdict, Verdict::Breaking);
    }

    #[test]
    fn remote_strict_enum_append_reads_open_on_both_sides() {
        // Mutations: read `open` on one side only.
        let local = remote_holder(named("dep.types.Pair"));
        // Closing also draws `enum_closed` for each of the two declarations.
        for (old_open, new_open, count) in [(false, true, 2), (true, false, 4)] {
            let report = checked_remote(
                &local,
                &remote_enums(&[("A", 0)], old_open),
                &remote_enums(&[("A", 0), ("B", 1)], new_open),
                &[],
            );
            let lines = strict_appends(&report);
            assert_eq!(lines.len(), 2, "{old_open} -> {new_open}: {report:?}");
            assert!(lines.iter().all(|c| c.verdict == Verdict::Breaking));
            assert_eq!(report.changes.len(), count, "{report:?}");
            assert_eq!(report.verdict, Verdict::Breaking);
        }
    }

    #[test]
    fn remote_strict_enum_append_is_reported_when_the_new_remote_struct_drops_the_member() {
        // Mutation: reach the old enum through the new struct's members. The
        // consumer's use of the struct survives, so the append is reported.
        let local = remote_holder(named("dep.types.Pair"));
        let old = remote_enums(&[("A", 0)], false);
        let mut new = remote_enums(&[("A", 0), ("B", 1)], false);
        new.decls[2] = struct_decl("Pair", vec![]);
        let report = checked_remote(&local, &old, &new, &[]);
        let lines: Vec<_> = strict_appends(&report)
            .iter()
            .map(|c| (c.path.as_str(), c.before.as_deref()))
            .collect();
        assert_eq!(
            lines,
            vec![
                ("app.api/Sample/reading", Some("dep.types.Flags: A")),
                ("app.api/Sample/reading", Some("dep.types.Mode: A")),
            ],
            "{report:?}"
        );
    }

    /// The consumers of the remote declaration `reference`, one per position,
    /// each with the path its line is reported at.
    fn remote_enum_consumers(reference: &str) -> Vec<(v2::Package, &'static str)> {
        let union = typl_decl(
            "Choice",
            v2::decl::Kind::UnionDef(v2::UnionDef {
                arms: vec![v2::UnionArm {
                    name: "picked".into(),
                    ordinal: 1,
                    type_ref: reference.into(),
                    ..Default::default()
                }],
                ..Default::default()
            }),
        );
        let mut interaction = package("app.api", vec![]);
        interaction.interfaces = vec![super::interface(
            "Api",
            vec![super::signal("current", 1, reference)],
        )];
        vec![
            (remote_holder(named(reference)), "app.api/Sample/reading"),
            (
                remote_holder(array(named(reference), 0, 4)),
                "app.api/Sample/reading",
            ),
            (package("app.api", vec![union]), "app.api/Choice/picked"),
            (interaction, "app.api/Api/current"),
        ]
    }

    #[test]
    fn remote_closing_an_enum_or_enum_set_is_breaking_at_each_consumer_path() {
        // Mutations: skip enum sets; skip a position; make the verdict depend
        // on the selected encoding.
        for declaration in ["dep.types.Mode", "dep.types.Flags"] {
            for (local, path) in remote_enum_consumers(declaration) {
                for encodings in [&[][..], &["flatbuffers"], &["proto3"], &["podbuf"]] {
                    let report = checked_remote(
                        &local,
                        &remote_enums(&[("A", 0)], true),
                        &remote_enums(&[("A", 0)], false),
                        encodings,
                    );
                    let lines: Vec<_> = report
                        .changes
                        .iter()
                        .map(|c| {
                            (
                                c.category,
                                c.path.as_str(),
                                c.before.clone(),
                                c.after.clone(),
                                c.verdict,
                            )
                        })
                        .collect();
                    assert_eq!(
                        lines,
                        vec![(
                            Category::EnumClosed,
                            path,
                            Some(format!("{declaration}: open")),
                            Some(format!("{declaration}: strict")),
                            Verdict::Breaking,
                        )],
                        "{declaration} {encodings:?}"
                    );
                    assert_eq!(report.verdict, Verdict::Breaking);
                }
            }
        }
    }

    #[test]
    fn remote_closing_reports_once_per_path_and_declaration() {
        // Mutations: report per use; deduplicate across paths or declarations.
        let local = package(
            "app.api",
            vec![struct_decl(
                "Sample",
                vec![
                    field("first", 1, named("dep.types.Pair")),
                    field("second", 2, named("dep.types.Pair")),
                ],
            )],
        );
        let report = checked_remote(
            &local,
            &remote_enums(&[("A", 0)], true),
            &remote_enums(&[("A", 0)], false),
            &[],
        );
        let lines: Vec<_> = report
            .changes
            .iter()
            .map(|c| (c.category, c.path.as_str(), c.before.as_deref()))
            .collect();
        let closed = |path, before| (Category::EnumClosed, path, Some(before));
        assert_eq!(
            lines,
            vec![
                closed("app.api/Sample/first", "dep.types.Flags: open"),
                closed("app.api/Sample/first", "dep.types.Mode: open"),
                closed("app.api/Sample/second", "dep.types.Flags: open"),
                closed("app.api/Sample/second", "dep.types.Mode: open"),
            ],
            "{report:?}"
        );
    }

    #[test]
    fn remote_closing_with_an_append_reports_both() {
        // Mutations: let the strict append replace the closing line, or the
        // closing line replace the strict append.
        for declaration in ["dep.types.Mode", "dep.types.Flags"] {
            let local = remote_holder(named(declaration));
            let report = checked_remote(
                &local,
                &remote_enums(&[("A", 0)], true),
                &remote_enums(&[("A", 0), ("B", 1)], false),
                &[],
            );
            let lines: Vec<_> = report
                .changes
                .iter()
                .map(|c| (c.category, c.verdict))
                .collect();
            assert_eq!(
                lines,
                vec![
                    (Category::EnumClosed, Verdict::Breaking),
                    (Category::StrictEnumAppend, Verdict::Breaking),
                ],
                "{declaration}: {report:?}"
            );
        }
    }

    #[test]
    fn remote_unchanged_or_opened_enums_draw_nothing() {
        // Mutations: report every openness change; read one side only.
        let local = remote_holder(named("dep.types.Pair"));
        for (old_open, new_open) in [(true, true), (false, false), (false, true)] {
            let report = checked_remote(
                &local,
                &remote_enums(&[("A", 0)], old_open),
                &remote_enums(&[("A", 0)], new_open),
                &[],
            );
            assert!(
                report.changes.is_empty(),
                "{old_open} -> {new_open}: {report:?}"
            );
        }
    }

    #[test]
    fn remote_strict_enum_append_does_not_duplicate_local_reporting() {
        // Mutation: visit local declarations in the remote pass.
        let local = remote_holder(named("dep.types.Pair"));
        let old = remote_enums(&[("A", 0)], false);
        let new = remote_enums(&[("A", 0), ("B", 1)], false);
        let report =
            crate::diff_refs_with_contexts(&[&local, &old], &[&local, &new], &[], &[], &[])
                .unwrap();
        let changes = strict_appends(&report);
        assert_eq!(changes.len(), 2, "{report:?}");
        assert!(
            changes
                .iter()
                .all(|c| c.path == "dep.types/Mode" || c.path == "dep.types/Flags"),
            "{report:?}"
        );
    }

    #[test]
    fn remote_strict_enum_append_requires_a_surviving_old_use() {
        // Mutations: visit new uses for appends; drop require_new.
        let local = remote_holder(named("dep.types.Pair"));
        let other = remote_holder(wide());
        let old = remote_enums(&[("A", 0)], false);
        let new = remote_enums(&[("A", 0), ("B", 1)], false);
        for (before, after) in [
            (&local, &other),
            (&other, &local),
            (&local, &dropped_remote_holder()),
        ] {
            let report =
                crate::diff_refs_with_contexts(&[before], &[after], &[&old], &[&new], &[]).unwrap();
            assert!(strict_appends(&report).is_empty(), "{report:?}");
        }
    }

    #[test]
    fn remote_strict_enum_append_requires_per_side_remote_context() {
        // Mutation: substitute one side's evidence, or report in shared context.
        let local = remote_holder(named("dep.types.Pair"));
        let old = remote_enums(&[("A", 0)], false);
        let new = remote_enums(&[("A", 0), ("B", 1)], false);
        for (before, after) in [(vec![&old], vec![]), (vec![], vec![&new])] {
            let (report, _) =
                crate::diff_refs_with_contexts_partial(&[&local], &[&local], &before, &after, &[]);
            assert!(strict_appends(&report).is_empty(), "{report:?}");
        }
        let report = crate::diff_refs_with(&[&local], &[&local], &[&old, &new], &[]);
        assert!(strict_appends(&report).is_empty(), "{report:?}");
    }

    /// Every line of a report: path, category, before and after.
    type Line<'a> = (&'a str, Category, Option<&'a str>, Option<&'a str>);

    fn lines(report: &crate::DiffReport) -> Vec<Line<'_>> {
        report
            .changes
            .iter()
            .map(|c| {
                (
                    c.path.as_str(),
                    c.category,
                    c.before.as_deref(),
                    c.after.as_deref(),
                )
            })
            .collect()
    }

    fn remote_struct(name: &str, fields: &[(&str, &str)]) -> v2::Package {
        let fields = (1..)
            .zip(fields)
            .map(|(ordinal, (field_name, ty))| field(field_name, ordinal, named(ty)))
            .collect();
        package("dep.types", vec![struct_decl(name, fields)])
    }

    /// The report for `old` and `new` behind one consumer struct field that
    /// holds `dep.types.<name>`.
    fn remote_pin(name: &str, old: &v2::Package, new: &v2::Package) -> crate::DiffReport {
        let local = remote_holder(named(&format!("dep.types.{name}")));
        checked_remote(&local, old, new, &[])
    }

    #[test]
    fn a_remote_member_line_names_the_member_at_the_consumer_path() {
        let path = "app.api/Sample/reading";
        let old = remote_struct("Reading", &[("a", "A"), ("b", "A")]);

        let removed = remote_struct("Reading", &[("a", "A")]);
        assert_eq!(
            lines(&remote_pin("Reading", &old, &removed)),
            vec![(
                path,
                Category::DeclRemoved,
                Some("dep.types.Reading/b"),
                None
            )]
        );

        // `Label` does not resolve, so an old payload without the field is
        // not legal.
        let added = remote_struct("Reading", &[("a", "A"), ("b", "A"), ("c", "Label")]);
        assert_eq!(
            lines(&remote_pin("Reading", &old, &added)),
            vec![(path, Category::DeclAdded, None, Some("dep.types.Reading/c"))]
        );

        let moved = remote_struct("Reading", &[("b", "A"), ("a", "A")]);
        assert_eq!(
            lines(&remote_pin("Reading", &old, &moved)),
            vec![
                (
                    path,
                    Category::MemberReordered,
                    Some("dep.types.Reading/a: ordinal 1"),
                    Some("dep.types.Reading/a: ordinal 2"),
                ),
                (
                    path,
                    Category::MemberReordered,
                    Some("dep.types.Reading/b: ordinal 2"),
                    Some("dep.types.Reading/b: ordinal 1"),
                ),
            ]
        );
    }

    #[test]
    fn a_remote_body_line_and_init_line_name_the_declaration() {
        let path = "app.api/Sample/reading";
        let old = remote_struct("Reading", &[("a", "A")]);
        let retyped = remote_struct("Reading", &[("a", "B")]);
        let report = remote_pin("Reading", &old, &retyped);
        assert_eq!(
            lines(&report),
            vec![(
                path,
                Category::ConstraintChanged,
                Some("dep.types.Reading: old body"),
                Some("dep.types.Reading: new body"),
            )]
        );
        assert_eq!(report.verdict, Verdict::Breaking);

        let scalar = |value: &str| {
            let v2::decl::Kind::TypeDef(mut def) = v2::decl::Kind::TypeDef(v2::TypeDef::default())
            else {
                unreachable!()
            };
            def.declared_init = Some(value.to_string());
            package(
                "dep.types",
                vec![typl_decl("Level", v2::decl::Kind::TypeDef(def))],
            )
        };
        let report = remote_pin("Level", &scalar("1"), &scalar("2"));
        let lines = lines(&report);
        assert_eq!(lines.len(), 1, "{report:?}");
        let (at, category, before, after) = lines[0];
        assert_eq!((at, category), (path, Category::InitChanged));
        assert_eq!(before, Some("dep.types.Level: 1"));
        assert_eq!(after, Some("dep.types.Level: 2"));
    }

    #[test]
    fn a_recursive_remote_type_is_compared_once() {
        let tree = |fields: &[&str]| {
            let mut members = vec![field("next", 1, named("Node"))];
            members.extend(
                (2..)
                    .zip(fields)
                    .map(|(ordinal, name)| field(name, ordinal, wide())),
            );
            package("dep.types", vec![struct_decl("Node", members)])
        };
        let report = remote_pin("Node", &tree(&["a", "b"]), &tree(&["a"]));
        assert_eq!(
            lines(&report),
            vec![(
                "app.api/Sample/reading",
                Category::DeclRemoved,
                Some("dep.types.Node/b"),
                None
            )]
        );
    }

    #[test]
    fn a_remote_type_reached_twice_from_one_path_draws_one_line_per_member() {
        let remote = |fields: &[(&str, &str)]| {
            let mut remote = remote_struct("Reading", fields);
            remote.decls.push(struct_decl(
                "Pair",
                vec![
                    field("first", 1, named("Reading")),
                    field("second", 2, named("Reading")),
                ],
            ));
            remote
        };
        let report = remote_pin(
            "Pair",
            &remote(&[("a", "A"), ("b", "A"), ("c", "A")]),
            &remote(&[("a", "A")]),
        );
        let removed: Vec<_> = lines(&report)
            .into_iter()
            .map(|(_, category, before, _)| (category, before))
            .collect();
        assert_eq!(
            removed,
            vec![
                (Category::DeclRemoved, Some("dep.types.Reading/b")),
                (Category::DeclRemoved, Some("dep.types.Reading/c")),
            ],
            "{report:?}"
        );
    }

    #[test]
    fn a_remote_name_shared_with_a_local_declaration_resolves_in_its_package() {
        // The local `Mode` has no value 0 and the remote one has. The field
        // appended to the remote struct is legal when absent only if `Mode`
        // is read as the remote declaration.
        let remote = |appended: bool| {
            let mut fields = vec![("a", "Mode")];
            if appended {
                fields.push(("b", "Mode"));
            }
            let mut remote = remote_struct("Reading", &fields);
            remote
                .decls
                .push(typl_decl("Mode", super::enum_def(&[("Z", 0)])));
            remote
        };
        let mut local = remote_holder(named("dep.types.Reading"));
        local
            .decls
            .push(typl_decl("Mode", super::enum_def(&[("Y", 1)])));
        local
            .decls
            .push(struct_decl("Reading", vec![field("x", 1, wide())]));
        let report = checked_remote(&local, &remote(false), &remote(true), &[]);
        assert!(report.changes.is_empty(), "{report:?}");
    }

    #[test]
    fn a_type_from_another_context_package_resolves_on_the_new_side() {
        // Only the new side holds `dep.other`, so the appended field reads as
        // legal when absent only if the new side's context resolves it.
        let other = package(
            "dep.other",
            vec![typl_decl("Mode", super::enum_def(&[("Z", 0)]))],
        );
        let old = remote_struct("Reading", &[("a", "A")]);
        let new = remote_struct("Reading", &[("a", "A"), ("c", "dep.other.Mode")]);
        let local = remote_holder(named("dep.types.Reading"));
        let report =
            crate::diff_refs_with_contexts(&[&local], &[&local], &[&old], &[&new, &other], &[])
                .unwrap();
        assert!(report.changes.is_empty(), "{report:?}");
    }

    #[test]
    fn a_remote_declaration_that_becomes_internal_draws_no_line() {
        let remote = |visibility: v2::Visibility| {
            let mut remote = remote_struct("Reading", &[("a", "A")]);
            remote.decls[0].visibility = visibility as i32;
            remote
        };
        let report = remote_pin(
            "Reading",
            &remote(v2::Visibility::Public),
            &remote(v2::Visibility::Internal),
        );
        assert!(report.changes.is_empty(), "{report:?}");
    }

    #[test]
    fn a_remote_field_moved_and_a_field_retyped_draw_both_lines() {
        let old = remote_struct("Reading", &[("a", "A"), ("b", "A")]);
        let new = remote_struct("Reading", &[("b", "B"), ("a", "A")]);
        let report = remote_pin("Reading", &old, &new);
        let categories: Vec<_> = lines(&report)
            .into_iter()
            .map(|(_, category, ..)| category)
            .collect();
        assert_eq!(
            categories,
            vec![
                Category::ConstraintChanged,
                Category::MemberReordered,
                Category::MemberReordered,
            ],
            "{report:?}"
        );
    }

    #[test]
    fn a_use_the_consumer_removed_or_retyped_draws_no_remote_line() {
        let old = remote_holder(named("dep.types.Reading"));
        for new in [remote_holder(wide()), dropped_remote_holder()] {
            let report = crate::diff_refs_with_contexts(
                &[&old],
                &[&new],
                &[&remote_struct("Reading", &[("a", "A"), ("b", "A")])],
                &[&remote_struct("Reading", &[("a", "A")])],
                &[],
            )
            .unwrap();
            assert!(
                report.changes.iter().all(|c| c
                    .before
                    .as_deref()
                    .is_none_or(|before| !before.starts_with("dep."))),
                "{report:?}"
            );
        }
    }

    #[test]
    fn a_moved_pin_without_a_change_of_a_used_type_draws_no_line() {
        let remote = |unused: &[(&str, &str)]| {
            let mut remote = remote_struct("Reading", &[("a", "A")]);
            remote.decls.extend(remote_struct("Unused", unused).decls);
            remote
        };
        let old = remote(&[("a", "A"), ("b", "A")]);
        for new in [old.clone(), remote(&[("a", "A")])] {
            let report = remote_pin("Reading", &old, &new);
            assert!(report.changes.is_empty(), "{report:?}");
        }
        let report = checked_remote_between(
            &renamed_consumer("Old", 1, false),
            &renamed_consumer("New", 1, false),
            &remote_struct("Pair", &[("a", "A")]),
            &remote_struct("Pair", &[("a", "A")]),
            &[],
        );
        assert!(remote_lines(&report).is_empty(), "{report:?}");
        assert_eq!(report.verdict, Verdict::Compatible, "{report:?}");
    }

    /// A consumer whose one interface holds the signal `current`, and the same
    /// shape as the inline body of a service.
    fn renamed_consumer(name: &str, number: u32, inline: bool) -> v2::Package {
        let signal = super::signal("current", 1, "dep.types.Pair");
        let mut consumer = package("app.api", vec![]);
        if inline {
            consumer.services = vec![super::inline_service(name, number, vec![signal])];
        } else {
            consumer.interfaces = vec![super::frozen(name, number, vec![signal])];
        }
        consumer
    }

    /// The remote lines of a report: category and path.
    fn remote_lines(report: &crate::DiffReport) -> Vec<(Category, &str)> {
        report
            .changes
            .iter()
            .filter(|c| {
                c.before
                    .as_deref()
                    .is_some_and(|b| b.starts_with("dep.") && b.contains(": "))
            })
            .map(|c| (c.category, c.path.as_str()))
            .collect()
    }

    #[test]
    fn remote_changes_follow_a_renamed_interface_or_inline_service() {
        // Mutations: key the surviving uses by the old name; report at the old
        // path; follow declared interfaces only.
        for inline in [false, true] {
            let report = crate::diff_refs_with_contexts(
                &[&renamed_consumer("Old", 1, inline)],
                &[&renamed_consumer("New", 1, inline)],
                &[&remote_enums(&[("A", 0)], true)],
                &[&remote_enums(&[("A", 0), ("B", 1)], false)],
                &[],
            )
            .unwrap();
            let path = "app.api/New/current";
            assert_eq!(
                remote_lines(&report),
                vec![
                    (Category::EnumClosed, path),
                    (Category::StrictEnumAppend, path),
                    (Category::EnumClosed, path),
                    (Category::StrictEnumAppend, path),
                ],
                "inline {inline}: {report:?}"
            );
        }
    }

    #[test]
    fn remote_growth_and_width_follow_a_renamed_interface() {
        // Mutation: translate the path for the enum rules only.
        let remote = |grown: bool| {
            let mut members = vec![field("value", 1, wide())];
            if grown {
                members.push(field("extra", 2, wide()));
            }
            let mut remote = remote_flags(
                if grown { 9 } else { 8 },
                if grown {
                    v2::IntWidth::U16
                } else {
                    v2::IntWidth::U8
                },
            );
            remote.decls.push(struct_decl("Reading", members));
            remote.decls.push(struct_decl(
                "Pair",
                vec![
                    field("reading", 1, named("Reading")),
                    field("flags", 2, named("Flags")),
                ],
            ));
            remote
        };
        let report = checked_remote_between(
            &renamed_consumer("Old", 1, false),
            &renamed_consumer("New", 1, false),
            &remote(false),
            &remote(true),
            &["podbuf", "flatbuffers"],
        );
        let lines = remote_lines(&report);
        for category in [
            Category::PodbufRemoteInlineGrowth,
            Category::FlatbuffersWidthChange,
        ] {
            assert!(
                lines.contains(&(category, "app.api/New/current")),
                "{category:?}: {report:?}"
            );
        }
        assert!(
            lines.iter().all(|(_, path)| *path == "app.api/New/current"),
            "{report:?}"
        );
    }

    fn checked_remote_between(
        old_local: &v2::Package,
        new_local: &v2::Package,
        old: &v2::Package,
        new: &v2::Package,
        encodings: &[&str],
    ) -> crate::DiffReport {
        crate::diff_refs_with_contexts(&[old_local], &[new_local], &[old], &[new], encodings)
            .unwrap()
    }

    #[test]
    fn a_rename_with_an_unchanged_or_compatible_remote_draws_no_remote_line() {
        // Mutation: report every use under a renamed interface.
        for (old_open, new_open) in [(true, true), (false, false), (false, true)] {
            let report = checked_remote_between(
                &renamed_consumer("Old", 1, false),
                &renamed_consumer("New", 1, false),
                &remote_enums(&[("A", 0)], old_open),
                &remote_enums(&[("A", 0)], new_open),
                &["podbuf", "flatbuffers", "proto3"],
            );
            assert!(remote_lines(&report).is_empty(), "{report:?}");
            assert_eq!(report.verdict, Verdict::Compatible, "{report:?}");
        }
    }

    #[test]
    fn a_rename_without_a_frozen_number_stays_a_removal_and_an_addition() {
        // Mutation: pair interfaces by their uses, not by number.
        let report = checked_remote_between(
            &renamed_consumer("Old", 0, false),
            &renamed_consumer("New", 0, false),
            &remote_enums(&[("A", 0)], true),
            &remote_enums(&[("A", 0)], false),
            &[],
        );
        assert!(remote_lines(&report).is_empty(), "{report:?}");
        assert_eq!(report.verdict, Verdict::Breaking, "{report:?}");
    }

    #[test]
    fn a_new_interface_with_the_old_name_is_not_the_renamed_one() {
        // Mutation: fall back to the old path when the number is paired.
        let old = renamed_consumer("Old", 1, false);
        let mut new = renamed_consumer("New", 1, false);
        new.interfaces
            .extend(renamed_consumer("Old", 2, false).interfaces);
        let report = checked_remote_between(
            &old,
            &new,
            &remote_enums(&[("A", 0)], true),
            &remote_enums(&[("A", 0)], false),
            &[],
        );
        assert_eq!(
            remote_lines(&report),
            vec![
                (Category::EnumClosed, "app.api/New/current"),
                (Category::EnumClosed, "app.api/New/current"),
            ],
            "{report:?}"
        );
    }

    #[test]
    fn a_retired_interface_has_no_surviving_use_under_its_name() {
        // Mutation: keep the old path for an unpaired shape.
        let old = renamed_consumer("Old", 1, false);
        let mut new = renamed_consumer("Old", 2, false);
        new.retired = vec![super::retired("Gone", 1)];
        let report = checked_remote_between(
            &old,
            &new,
            &remote_enums(&[("A", 0)], true),
            &remote_enums(&[("A", 0)], false),
            &[],
        );
        assert!(remote_lines(&report).is_empty(), "{report:?}");
    }

    #[test]
    fn a_retired_and_redeclared_name_draws_no_remote_line_and_is_compatible() {
        // The local rules treat the retirement as compatible and the new
        // declaration as a new interface. Mutation: keep the old path for an
        // unpaired shape.
        let old = renamed_consumer("Old", 1, false);
        let mut new = renamed_consumer("Old", 2, false);
        new.retired = vec![super::retired("Old", 1)];
        let report = checked_remote_between(
            &old,
            &new,
            &remote_enums(&[("A", 0)], true),
            &remote_enums(&[("A", 0)], false),
            &[],
        );
        assert!(remote_lines(&report).is_empty(), "{report:?}");
        assert_eq!(report.verdict, Verdict::Compatible, "{report:?}");
    }

    #[test]
    fn remote_changes_follow_a_move_to_another_package_of_the_unit() {
        // Mutation: keep the old package name in the path of a paired shape.
        let holding = |name: &str| {
            let mut package = renamed_consumer("Api", 1, false);
            package.name = name.to_string();
            package.unit = "app".to_string();
            package
        };
        let empty = |name: &str| v2::Package {
            name: name.to_string(),
            unit: "app".to_string(),
            ..Default::default()
        };
        for (from, to) in [("app", "app.sub"), ("app.sub", "app")] {
            let report = crate::diff_refs_with_contexts(
                &[&holding(from), &empty(to)],
                &[&holding(to), &empty(from)],
                &[&remote_enums(&[("A", 0)], true)],
                &[&remote_enums(&[("A", 0)], false)],
                &[],
            )
            .unwrap();
            let path = format!("{to}/Api/current");
            assert_eq!(
                remote_lines(&report),
                vec![
                    (Category::EnumClosed, path.as_str()),
                    (Category::EnumClosed, path.as_str()),
                ],
                "{from} -> {to}: {report:?}"
            );
        }
    }

    /// The remote declaration `dep.types.Changed` as each kind.
    fn remote_of_kind(kind: &str) -> v2::Package {
        let decl = match kind {
            "enum" => super::enum_def(&[("A", 0)]),
            "enum set" => super::enum_set_def(&[("A", 0)]),
            "type" => v2::decl::Kind::TypeDef(v2::TypeDef::default()),
            "struct" => v2::decl::Kind::StructDef(v2::StructDef::default()),
            "union" => v2::decl::Kind::UnionDef(v2::UnionDef::default()),
            other => panic!("no kind {other}"),
        };
        package("dep.types", vec![typl_decl("Changed", decl)])
    }

    const REMOTE_KINDS: [&str; 5] = ["enum", "enum set", "type", "struct", "union"];

    #[test]
    fn a_remote_kind_change_is_breaking_at_each_consumer_path() {
        // Mutations: compare within one kind only; skip a position; make the
        // verdict depend on the selected encoding.
        for before in REMOTE_KINDS {
            for after in REMOTE_KINDS {
                for (local, path) in remote_enum_consumers("dep.types.Changed") {
                    for encodings in [&[][..], &["flatbuffers"], &["proto3"]] {
                        let report = checked_remote(
                            &local,
                            &remote_of_kind(before),
                            &remote_of_kind(after),
                            encodings,
                        );
                        let lines: Vec<_> = report
                            .changes
                            .iter()
                            .filter(|c| c.category == Category::KindChanged)
                            .map(|c| {
                                (
                                    c.path.as_str(),
                                    c.before.clone(),
                                    c.after.clone(),
                                    c.verdict,
                                )
                            })
                            .collect();
                        let expected = if before == after {
                            vec![]
                        } else {
                            vec![(
                                path,
                                Some(format!("dep.types.Changed: {before}")),
                                Some(format!("dep.types.Changed: {after}")),
                                Verdict::Breaking,
                            )]
                        };
                        assert_eq!(lines, expected, "{before} -> {after} {encodings:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_remote_kind_change_reports_once_per_path_and_declaration() {
        // Mutations: report per use; deduplicate across paths.
        let pair = |name: &str| {
            struct_decl(
                name,
                vec![
                    field("first", 1, named("dep.types.Changed")),
                    field("second", 2, named("dep.types.Changed")),
                ],
            )
        };
        let mut local = package("app.api", vec![pair("Sample")]);
        local.interfaces = vec![super::interface(
            "Api",
            vec![super::signal("current", 1, "Sample")],
        )];
        let mut holder = remote_of_kind("enum");
        holder.decls.push(pair("Both"));
        let mut changed = remote_of_kind("type");
        changed.decls.push(pair("Both"));
        local.decls.push(struct_decl(
            "Outer",
            vec![field("both", 1, named("dep.types.Both"))],
        ));
        let report = checked_remote(&local, &holder, &changed, &[]);
        let paths: Vec<_> = report
            .changes
            .iter()
            .filter(|c| c.category == Category::KindChanged)
            .map(|c| c.path.as_str())
            .collect();
        assert_eq!(
            paths,
            vec![
                "app.api/Outer/both",
                "app.api/Sample/first",
                "app.api/Sample/second"
            ],
            "{report:?}"
        );
    }

    #[test]
    fn a_remote_kind_change_reports_each_declaration_reached_by_one_path() {
        // Mutation: key the line by the path and category only.
        let kinds = |kind: &str| {
            let mut remote = remote_of_kind(kind);
            let mut second = remote.decls[0].clone();
            second.name = "Second".to_string();
            remote.decls.push(second);
            remote.decls.push(struct_decl(
                "Both",
                vec![
                    field("changed", 1, named("Changed")),
                    field("second", 2, named("Second")),
                ],
            ));
            remote
        };
        let local = remote_holder(named("dep.types.Both"));
        let report = checked_remote(&local, &kinds("enum"), &kinds("type"), &[]);
        let lines: Vec<_> = report
            .changes
            .iter()
            .filter(|c| c.category == Category::KindChanged)
            .map(|c| (c.path.as_str(), c.before.as_deref()))
            .collect();
        assert_eq!(
            lines,
            vec![
                ("app.api/Sample/reading", Some("dep.types.Changed: enum")),
                ("app.api/Sample/reading", Some("dep.types.Second: enum")),
            ],
            "{report:?}"
        );
    }

    #[test]
    fn a_remote_kind_change_reaches_a_stream_element() {
        // Mutation: skip the kind rule for a stream element.
        let stream = v2::FieldType {
            optional: false,
            kind: Some(v2::field_type::Kind::Stream(v2::StreamType {
                element: Some(v2::stream_type::Element::Named("dep.types.Changed".into())),
            })),
        };
        for (interaction, path) in [
            (
                command("send", 1, vec![param("items", stream.clone())]),
                "app.api/Api/send",
            ),
            (
                query("receive", 1, vec![], stream.clone()),
                "app.api/Api/receive",
            ),
        ] {
            let mut local = package("app.api", vec![]);
            local.interfaces = vec![super::interface("Api", vec![interaction])];
            let report = checked_remote(
                &local,
                &remote_of_kind("struct"),
                &remote_of_kind("enum"),
                &[],
            );
            let lines: Vec<_> = report
                .changes
                .iter()
                .filter(|c| c.category == Category::KindChanged)
                .map(|c| c.path.as_str())
                .collect();
            assert_eq!(lines, vec![path], "{report:?}");
        }
    }

    #[test]
    fn a_remote_kind_change_follows_a_rename_and_needs_a_surviving_use() {
        // Mutations: report a retargeted use; report at the old name.
        let consumer = |name: &str, reference: &str| {
            let mut consumer = package("app.api", vec![]);
            consumer.interfaces = vec![super::frozen(
                name,
                1,
                vec![super::signal("current", 1, reference)],
            )];
            consumer
        };
        let renamed = checked_remote_between(
            &consumer("Old", "dep.types.Changed"),
            &consumer("New", "dep.types.Changed"),
            &remote_of_kind("enum"),
            &remote_of_kind("type"),
            &[],
        );
        assert_eq!(
            remote_lines(&renamed),
            vec![(Category::KindChanged, "app.api/New/current")],
            "{renamed:?}"
        );
        let retargeted = checked_remote_between(
            &consumer("Old", "dep.types.Changed"),
            &consumer("Old", "dep.types.Other"),
            &remote_of_kind("enum"),
            &remote_of_kind("type"),
            &[],
        );
        assert!(remote_lines(&retargeted).is_empty(), "{retargeted:?}");
    }

    fn remote_flags(count: u64, width: v2::IntWidth) -> v2::Package {
        package(
            "dep.types",
            vec![typl_decl(
                "Flags",
                v2::decl::Kind::EnumSetDef(v2::EnumSetDef {
                    bits: (0..count)
                        .map(|value| v2::EnumValue {
                            name: format!("F{value}"),
                            value: value.try_into().unwrap(),
                            ..Default::default()
                        })
                        .collect(),
                    width: width as i32,
                    open: true,
                    ..Default::default()
                }),
            )],
        )
    }

    #[test]
    fn remote_enum_set_width_growth_is_reported() {
        // Mutation: skip remote enum sets when measuring inline heads.
        let local = remote_holder(named("dep.types.Flags"));
        let report = checked_remote(
            &local,
            &remote_flags(8, v2::IntWidth::U8),
            &remote_flags(9, v2::IntWidth::U16),
            &["podbuf"],
        );
        let changes = remote_changes(&report);
        assert_eq!(changes.len(), 1, "{report:?}");
        assert_eq!(changes[0].path, "app.api/Sample/reading");
        assert_eq!(changes[0].before.as_deref(), Some("dep.types.Flags: 1"));
        assert_eq!(changes[0].after.as_deref(), Some("dep.types.Flags: 2"));
        assert_eq!(report.verdict, Verdict::Breaking);
    }

    #[test]
    fn remote_enum_set_flatbuffers_width_is_reported_at_the_consumer_path() {
        // Mutations: skip enum-set FlatBuffers facts; always report Compatible.
        let local = remote_holder(named("dep.types.Flags"));
        for (encodings, verdict) in [
            (vec!["flatbuffers"], Verdict::Breaking),
            (vec![], Verdict::Compatible),
        ] {
            let report = checked_remote(
                &local,
                &remote_flags(8, v2::IntWidth::U8),
                &remote_flags(9, v2::IntWidth::U16),
                &encodings,
            );
            let changes: Vec<_> = report
                .changes
                .iter()
                .filter(|c| c.category == Category::FlatbuffersWidthChange)
                .collect();
            assert_eq!(changes.len(), 1, "{report:?}");
            assert_eq!(changes[0].path, "app.api/Sample/reading");
            assert_eq!(changes[0].before.as_deref(), Some("dep.types.Flags: u8"));
            assert_eq!(changes[0].after.as_deref(), Some("dep.types.Flags: u16"));
            assert_eq!(changes[0].verdict, verdict);
        }
    }

    #[test]
    fn remote_enum_set_proto3_width_is_reported_only_at_bit_32() {
        // Mutation: emit a proto3 line even when the scalars are equal.
        let local = remote_holder(named("dep.types.Flags"));
        let report = checked_remote(
            &local,
            &remote_flags(32, v2::IntWidth::U32),
            &remote_flags(33, v2::IntWidth::U64),
            &["proto3"],
        );
        let changes: Vec<_> = report
            .changes
            .iter()
            .filter(|c| c.category == Category::Proto3WidthChange)
            .collect();
        assert_eq!(changes.len(), 1, "{report:?}");
        assert_eq!(changes[0].path, "app.api/Sample/reading");
        assert_eq!(
            changes[0].before.as_deref(),
            Some("dep.types.Flags: uint32")
        );
        assert_eq!(changes[0].after.as_deref(), Some("dep.types.Flags: uint64"));
        assert_eq!(changes[0].verdict, Verdict::Breaking);
        let report = checked_remote(
            &local,
            &remote_flags(8, v2::IntWidth::U8),
            &remote_flags(9, v2::IntWidth::U16),
            &["proto3"],
        );
        assert!(
            !report
                .changes
                .iter()
                .any(|c| c.category == Category::Proto3WidthChange),
            "{report:?}"
        );
    }

    #[test]
    fn remote_width_is_reported_at_producer_sized_positions() {
        // Mutation: gate the width comparison on fixed positions.
        let local = remote_holder(array(named("dep.types.Flags"), 0, 4));
        let report = checked_remote(
            &local,
            &remote_flags(8, v2::IntWidth::U8),
            &remote_flags(9, v2::IntWidth::U16),
            &["flatbuffers"],
        );
        assert_eq!(
            report
                .changes
                .iter()
                .filter(|c| c.category == Category::FlatbuffersWidthChange)
                .count(),
            1,
            "{report:?}"
        );
        assert!(remote_changes(&report).is_empty(), "{report:?}");
    }

    #[test]
    fn remote_width_reaches_a_stream_parameter() {
        // Mutation: omit stream parameters from the width traversal.
        let mut local = package("app.api", vec![]);
        local.interfaces = vec![super::interface(
            "Api",
            vec![command(
                "send",
                1,
                vec![param("items", named_flags_stream())],
            )],
        )];
        assert_stream_widths(&local, "app.api/Api/send");
    }

    #[test]
    fn remote_width_reaches_a_streamed_reply() {
        // Mutation: do not visit a streamed reply's element type.
        let mut local = package("app.api", vec![]);
        local.interfaces = vec![super::interface(
            "Api",
            vec![query("receive", 1, vec![], named_flags_stream())],
        )];
        assert_stream_widths(&local, "app.api/Api/receive");
    }

    fn named_flags_stream() -> v2::FieldType {
        v2::FieldType {
            optional: false,
            kind: Some(v2::field_type::Kind::Stream(v2::StreamType {
                element: Some(v2::stream_type::Element::Named("dep.types.Flags".into())),
            })),
        }
    }

    #[track_caller]
    fn assert_stream_widths(local: &v2::Package, path: &str) {
        for encoding in ["proto3", "flatbuffers", "podbuf"] {
            let report = checked_remote(
                local,
                &remote_flags(32, v2::IntWidth::U32),
                &remote_flags(33, v2::IntWidth::U64),
                &[encoding],
            );
            // Stream elements remain excluded from podbuf growth.
            assert!(remote_changes(&report).is_empty(), "{report:?}");
            for (category, before, after, selected) in [
                (Category::Proto3WidthChange, "uint32", "uint64", "proto3"),
                (
                    Category::FlatbuffersWidthChange,
                    "u32",
                    "u64",
                    "flatbuffers",
                ),
            ] {
                let changes: Vec<_> = report
                    .changes
                    .iter()
                    .filter(|c| c.category == category)
                    .collect();
                assert_eq!(changes.len(), 1, "{report:?}");
                assert_eq!(changes[0].path, path);
                assert_eq!(
                    changes[0].before,
                    Some(format!("dep.types.Flags: {before}"))
                );
                assert_eq!(changes[0].after, Some(format!("dep.types.Flags: {after}")));
                assert_eq!(
                    changes[0].verdict,
                    if encoding == selected {
                        Verdict::Breaking
                    } else {
                        Verdict::Compatible
                    }
                );
            }
        }
    }

    #[test]
    fn remote_width_reached_through_a_remote_struct_keeps_the_consumer_path() {
        // Mutations: compare widths only at the holder root; make each dedup key unique.
        let local = remote_holder(named("dep.types.Reading"));
        let mut old = remote_flags(32, v2::IntWidth::U32);
        let mut new = remote_flags(33, v2::IntWidth::U64);
        for package in [&mut old, &mut new] {
            package.decls.push(struct_decl(
                "Reading",
                vec![
                    field("flags", 1, named("Flags")),
                    field("other_flags", 2, named("Flags")),
                ],
            ));
        }
        let report = checked_remote(&local, &old, &new, &["flatbuffers", "proto3"]);
        for (category, before, after) in [
            (Category::FlatbuffersWidthChange, "u32", "u64"),
            (Category::Proto3WidthChange, "uint32", "uint64"),
        ] {
            let changes: Vec<_> = report
                .changes
                .iter()
                .filter(|c| c.category == category)
                .collect();
            assert_eq!(changes.len(), 1, "{report:?}");
            assert_eq!(changes[0].path, "app.api/Sample/reading");
            assert_eq!(
                changes[0].before,
                Some(format!("dep.types.Flags: {before}"))
            );
            assert_eq!(changes[0].after, Some(format!("dep.types.Flags: {after}")));
            assert_eq!(changes[0].verdict, Verdict::Breaking);
        }
    }

    #[test]
    fn remote_width_ignores_a_retyped_holder() {
        // Mutation: ignore require_new for width comparisons.
        let old = remote_holder(named("dep.types.Flags"));
        let new = remote_holder(wide());
        let report = crate::diff_refs_with_contexts(
            &[&old],
            &[&new],
            &[&remote_flags(8, v2::IntWidth::U8)],
            &[&remote_flags(9, v2::IntWidth::U16)],
            &["flatbuffers"],
        )
        .unwrap();
        assert!(
            !report
                .changes
                .iter()
                .any(|c| c.category == Category::FlatbuffersWidthChange),
            "{report:?}"
        );
    }

    #[test]
    fn remote_width_without_new_context_draws_no_line() {
        // Mutation: fall back to the old declaration without new context.
        let local = remote_holder(named("dep.types.Flags"));
        let old = remote_flags(8, v2::IntWidth::U8);
        let (report, issues) = crate::diff_refs_with_contexts_partial(
            &[&local],
            &[&local],
            &[&old],
            &[],
            &["flatbuffers"],
        );
        assert!(
            !report
                .changes
                .iter()
                .any(|c| c.category == Category::FlatbuffersWidthChange),
            "{report:?}"
        );
        assert_eq!(
            issues,
            vec![crate::ContextIssue {
                path: "app.api/Sample/reading".into(),
                declaration: "dep.types.Flags".into(),
                side: crate::ContextSide::New,
                reason: crate::ContextIssueReason::Missing,
            }]
        );
    }

    #[test]
    fn remote_new_holder_requires_its_own_new_context() {
        let old = package("app.api", vec![]);
        let new = remote_holder(named("dep.types.Reading"));
        let result = crate::diff_refs_with_contexts(&[&old], &[&new], &[], &[], &["podbuf"]);
        assert!(result.is_err(), "{result:?}");
        assert_eq!(
            result.unwrap_err().issues,
            vec![crate::ContextIssue {
                path: "app.api/Sample/reading".into(),
                declaration: "dep.types.Reading".into(),
                side: crate::ContextSide::New,
                reason: crate::ContextIssueReason::Missing,
            }]
        );
    }

    #[test]
    fn remote_moved_into_workspace_still_reports_old_inline_growth() {
        let local = remote_holder(named("dep.types.Reading"));
        let old_remote = remote_reading(false);
        let new_local = remote_reading(true);
        let report = crate::diff_refs_with_contexts(
            &[&local],
            &[&local, &new_local],
            &[&old_remote],
            &[],
            &["podbuf"],
        )
        .unwrap();
        let changes = remote_changes(&report);
        assert_eq!(changes.len(), 1, "{report:?}");
        assert_eq!(changes[0].path, "app.api/Sample/reading");
        assert_eq!(changes[0].before.as_deref(), Some("dep.types.Reading: 8"));
        assert_eq!(changes[0].after.as_deref(), Some("dep.types.Reading: 16"));
        assert_eq!(changes[0].verdict, Verdict::Breaking);
    }

    #[test]
    fn remote_moved_into_workspace_still_requires_old_evidence() {
        let local = remote_holder(named("dep.types.Reading"));
        let new_local = remote_reading(false);
        let result =
            crate::diff_refs_with_contexts(&[&local], &[&local, &new_local], &[], &[], &["podbuf"]);
        assert!(result.is_err(), "{result:?}");
        let error = result.unwrap_err();
        assert_eq!(
            error.to_string(),
            "app.api/Sample/reading: old context is missing dep.types.Reading"
        );
        assert_eq!(
            error.issues,
            vec![crate::ContextIssue {
                path: "app.api/Sample/reading".into(),
                declaration: "dep.types.Reading".into(),
                side: crate::ContextSide::Old,
                reason: crate::ContextIssueReason::Missing,
            }]
        );
    }

    fn remote_modes(count: u64) -> v2::Package {
        package(
            "dep.types",
            vec![typl_decl(
                "Mode",
                v2::decl::Kind::EnumDef(v2::EnumDef {
                    values: (0..count)
                        .map(|value| v2::EnumValue {
                            name: format!("V{value}"),
                            value: value.try_into().unwrap(),
                            ..Default::default()
                        })
                        .collect(),
                    open: true,
                    ..Default::default()
                }),
            )],
        )
    }

    #[test]
    fn remote_enum_width_growth_is_reported() {
        let local = remote_holder(named("dep.types.Mode"));
        let report = checked_remote(&local, &remote_modes(256), &remote_modes(257), &["podbuf"]);
        let changes = remote_changes(&report);
        assert_eq!(changes.len(), 1, "{report:?}");
        assert_eq!(changes[0].path, "app.api/Sample/reading");
        assert_eq!(changes[0].before.as_deref(), Some("dep.types.Mode: 1"));
        assert_eq!(changes[0].after.as_deref(), Some("dep.types.Mode: 2"));
        assert_eq!(report.verdict, Verdict::Breaking);
    }

    #[test]
    fn remote_enum_draws_no_flatbuffers_width_line() {
        // Mutation: use podbuf enum_width instead of the FlatBuffers integer.
        let report = checked_remote(
            &remote_holder(named("dep.types.Mode")),
            &remote_modes(256),
            &remote_modes(257),
            &["flatbuffers", "proto3"],
        );
        assert!(
            !report.changes.iter().any(|c| matches!(
                c.category,
                Category::FlatbuffersWidthChange | Category::Proto3WidthChange
            )),
            "{report:?}"
        );
    }

    #[test]
    fn remote_enum_value_append_draws_no_flatbuffers_width_change() {
        let enum_package = |values: &[(&str, i64)]| {
            let mut package = remote_enums(values, true);
            package.decls.retain(|decl| decl.name == "Mode");
            package
        };
        let report = checked_remote(
            &remote_holder(named("dep.types.Mode")),
            &enum_package(&[("A", 0)]),
            &enum_package(&[("A", 0), ("B", i64::from(i32::MAX))]),
            &["flatbuffers"],
        );
        assert_eq!(report.verdict, Verdict::Compatible, "{report:?}");
        assert!(
            !report
                .changes
                .iter()
                .any(|change| change.category == Category::FlatbuffersWidthChange),
            "{report:?}"
        );
    }

    #[test]
    fn remote_scalar_width_growth_is_reported() {
        let local = remote_holder(named("dep.types.Level"));
        let old = package("dep.types", vec![int_type("Level", "0", "255")]);
        let mut new = package("dep.types", vec![int_type("Level", "0", "65535")]);
        if let Some(v2::decl::Kind::TypeDef(def)) = &mut new.decls[0].kind {
            def.width = Some(v2::type_def::Width::IntWidth(v2::IntWidth::U16 as i32));
        }
        let report = checked_remote(&local, &old, &new, &["podbuf"]);
        let changes = remote_changes(&report);
        assert_eq!(changes.len(), 1, "{report:?}");
        assert_eq!(changes[0].path, "app.api/Sample/reading");
        assert_eq!(changes[0].before.as_deref(), Some("dep.types.Level: 1"));
        assert_eq!(changes[0].after.as_deref(), Some("dep.types.Level: 2"));
        assert_eq!(report.verdict, Verdict::Breaking);
    }

    #[test]
    fn remote_union_tag_growth_that_fits_padding_is_not_head_growth() {
        // Mutation: compare union_tag_width for unions.
        let union = |count| {
            package(
                "dep.types",
                vec![
                    int_type("Level", "0", "255"),
                    typl_decl(
                        "Choice",
                        v2::decl::Kind::UnionDef(v2::UnionDef {
                            arms: (1..=count)
                                .map(|ordinal| v2::UnionArm {
                                    name: format!("arm{ordinal}"),
                                    ordinal,
                                    type_ref: "Level".into(),
                                    ..Default::default()
                                })
                                .collect(),
                            ..Default::default()
                        }),
                    ),
                ],
            )
        };
        let report = checked_remote(
            &remote_holder(named("dep.types.Choice")),
            &union(255),
            &union(256),
            &["podbuf", "flatbuffers", "proto3"],
        );
        assert_eq!(report.verdict, Verdict::Identical, "{report:?}");
        assert!(remote_changes(&report).is_empty(), "{report:?}");
    }

    fn assert_remote_layout_error(side: crate::ContextSide) {
        let local = remote_holder(named("dep.types.Reading"));
        let valid = remote_reading(false);
        let invalid = package(
            "dep.types",
            vec![struct_decl(
                "Reading",
                vec![field("recursive", 1, named("Reading"))],
            )],
        );
        let (old, new) = match side {
            crate::ContextSide::Old => (&invalid, &valid),
            crate::ContextSide::New => (&valid, &invalid),
        };
        let result =
            crate::diff_refs_with_contexts(&[&local], &[&local], &[old], &[new], &["podbuf"]);
        assert!(result.is_err(), "{result:?}");
        let error = result.unwrap_err();
        assert_eq!(
            error.to_string(),
            format!("app.api/Sample/reading: {side} context cannot lay out dep.types.Reading")
        );
        assert_eq!(
            error.issues,
            vec![crate::ContextIssue {
                path: "app.api/Sample/reading".into(),
                declaration: "dep.types.Reading".into(),
                side,
                reason: crate::ContextIssueReason::Unlayable,
            }]
        );
    }

    #[test]
    fn remote_old_layout_error_requires_old_context() {
        assert_remote_layout_error(crate::ContextSide::Old);
    }

    #[test]
    fn remote_new_layout_error_requires_new_context() {
        assert_remote_layout_error(crate::ContextSide::New);
    }

    #[test]
    fn remote_struct_replaced_by_an_enum_requires_new_context() {
        let local = remote_holder(named("dep.types.Reading"));
        let old = remote_reading(false);
        let new = package(
            "dep.types",
            vec![typl_decl("Reading", super::enum_def(&[("OFF", 0)]))],
        );
        let result =
            crate::diff_refs_with_contexts(&[&local], &[&local], &[&old], &[&new], &["podbuf"]);
        assert!(result.is_err(), "{result:?}");
        let error = result.unwrap_err();
        assert_eq!(
            error.to_string(),
            "app.api/Sample/reading: new context changes dep.types.Reading from a struct to another declaration kind"
        );
        assert_eq!(
            error.issues,
            vec![crate::ContextIssue {
                path: "app.api/Sample/reading".into(),
                declaration: "dep.types.Reading".into(),
                side: crate::ContextSide::New,
                reason: crate::ContextIssueReason::KindChanged,
            }]
        );
    }

    #[test]
    fn remote_shrinkage_is_not_growth() {
        let local = remote_holder(named("dep.types.Reading"));
        let report = checked_remote(
            &local,
            &remote_reading(true),
            &remote_reading(false),
            &["podbuf"],
        );
        assert!(remote_changes(&report).is_empty(), "{report:?}");
        // The removed field is breaking, as it is for a local struct.
        assert_eq!(report.verdict, Verdict::Breaking);
    }

    #[test]
    fn remote_growth_stops_at_the_nearest_local_holder() {
        let mut local = remote_holder(named("dep.types.Reading"));
        local.decls.push(struct_decl(
            "Outer",
            vec![field("sample", 1, named("Sample"))],
        ));
        let report = checked_remote(
            &local,
            &remote_reading(false),
            &remote_reading(true),
            &["podbuf"],
        );
        let changes = remote_changes(&report);
        let paths: Vec<_> = changes.iter().map(|c| c.path.as_str()).collect();
        assert_eq!(paths, ["app.api/Sample/reading"]);
    }

    #[test]
    fn remote_growth_respects_producer_size_boundaries_and_inline_heads() {
        let old = remote_reading(false);
        let new = remote_reading(true);
        for (ty, expected) in [
            (named("dep.types.Reading"), 1),
            (array(named("dep.types.Reading"), 2, 2), 1),
            (array(named("dep.types.Reading"), 0, 2), 0),
            (map(wide(), named("dep.types.Reading")), 0),
            (
                array(
                    tuple(vec![
                        ("reading", named("dep.types.Reading")),
                        ("sequence", wide()),
                    ]),
                    0,
                    2,
                ),
                1,
            ),
            (
                map(wide(), tuple(vec![("reading", named("dep.types.Reading"))])),
                1,
            ),
        ] {
            let report = checked_remote(&remote_holder(ty), &old, &new, &["podbuf"]);
            let changes = remote_changes(&report);
            assert_eq!(changes.len(), expected, "{report:?}");
            for change in changes {
                assert_eq!(change.path, "app.api/Sample/reading");
                assert_eq!(change.before.as_deref(), Some("dep.types.Reading: 8"));
                assert_eq!(change.after.as_deref(), Some("dep.types.Reading: 16"));
            }
        }
    }

    #[test]
    fn remote_growth_in_fixed_array_inside_bounded_array_is_breaking() {
        let local = remote_holder(array(array(named("dep.types.Reading"), 2, 2), 0, 4));
        let report = checked_remote(
            &local,
            &remote_reading(false),
            &remote_reading(true),
            &["podbuf"],
        );
        let changes = remote_changes(&report);
        assert_eq!(changes.len(), 1, "{report:?}");
        assert_eq!(changes[0].path, "app.api/Sample/reading");
        assert_eq!(changes[0].verdict, Verdict::Breaking);
    }

    #[test]
    fn remote_growth_in_fixed_array_inside_map_value_is_breaking() {
        let local = remote_holder(map(wide(), array(named("dep.types.Reading"), 2, 2)));
        let report = checked_remote(
            &local,
            &remote_reading(false),
            &remote_reading(true),
            &["podbuf"],
        );
        let changes = remote_changes(&report);
        assert_eq!(changes.len(), 1, "{report:?}");
        assert_eq!(changes[0].path, "app.api/Sample/reading");
        assert_eq!(changes[0].verdict, Verdict::Breaking);
    }

    #[test]
    fn remote_growth_in_exact_array_root_has_no_inline_head() {
        let mut local = package("app.api", vec![]);
        local.interfaces = vec![super::interface(
            "Api",
            vec![fixed("reading", 1, array(named("dep.types.Reading"), 2, 2))],
        )];
        let report = checked_remote(
            &local,
            &remote_reading(false),
            &remote_reading(true),
            &["podbuf"],
        );
        assert!(remote_changes(&report).is_empty(), "{report:?}");
    }

    #[test]
    fn remote_roots_can_grow_but_their_nested_inline_members_cannot() {
        let old = remote_reading(false);
        let new = remote_reading(true);
        let root = |ty| {
            let mut p = package("app.api", vec![]);
            p.interfaces = vec![super::interface("Api", vec![fixed("reading", 1, ty)])];
            p
        };
        assert!(
            remote_changes(&checked_remote(
                &root(named("dep.types.Reading")),
                &old,
                &new,
                &["podbuf"]
            ))
            .is_empty()
        );
        let mut old_outer = old.clone();
        old_outer.decls.push(struct_decl(
            "Outer",
            vec![field("inner", 1, named("Reading"))],
        ));
        let mut new_outer = new.clone();
        new_outer.decls.push(struct_decl(
            "Outer",
            vec![field("inner", 1, named("Reading"))],
        ));
        for ty in [
            named("dep.types.Outer"),
            array(named("dep.types.Outer"), 0, 4),
        ] {
            let local = root(ty);
            let report = checked_remote(&local, &old_outer, &new_outer, &["podbuf"]);
            let changes = remote_changes(&report);
            assert_eq!(changes.len(), 1, "{report:?}");
            assert_eq!(changes[0].path, "app.api/Api/reading");
            assert_eq!(changes[0].before.as_deref(), Some("dep.types.Reading: 8"));
        }
    }

    #[test]
    fn remote_equal_size_and_unrelated_changes_are_not_growth() {
        let mut old = remote_reading(false);
        old.decls[0] = struct_decl("Reading", vec![field("small", 1, named("Small"))]);
        old.decls.push(int_type("Small", "0", "255"));
        let mut new = old.clone();
        new.decls[0] = struct_decl(
            "Reading",
            vec![
                field("small", 1, named("Small")),
                field("more", 2, named("Small")),
            ],
        );
        let local = remote_holder(named("dep.types.Reading"));
        assert!(remote_changes(&checked_remote(&local, &old, &new, &["podbuf"])).is_empty());
        new.decls
            .push(struct_decl("Unrelated", vec![field("value", 1, wide())]));
        assert!(remote_changes(&checked_remote(&local, &old, &new, &["podbuf"])).is_empty());
    }

    #[test]
    fn remote_growth_without_podbuf_is_compatible_under_the_podbuf_heading() {
        let report = checked_remote(
            &remote_holder(named("dep.types.Reading")),
            &remote_reading(false),
            &remote_reading(true),
            &[],
        );
        assert_eq!(report.verdict, Verdict::Compatible);
        assert!(render_text(&report).contains("breaking under podbuf:"));
        assert_eq!(
            crate::category_from_word("podbuf_remote_inline_growth"),
            Some(Category::PodbufRemoteInlineGrowth)
        );
        assert!(crate::explain(Category::PodbufRemoteInlineGrowth).contains("consumer"));
    }

    #[test]
    fn missing_remote_evidence_never_borrows_the_other_pin() {
        let local = remote_holder(named("dep.types.Reading"));
        let remote = remote_reading(false);
        let empty = package("dep.types", vec![]);
        for (old, new, side) in [
            (&[][..], &[&remote][..], crate::ContextSide::Old),
            (&[&remote][..], &[][..], crate::ContextSide::New),
            (&[&remote][..], &[&empty][..], crate::ContextSide::New),
        ] {
            let error = crate::diff_refs_with_contexts(&[&local], &[&local], old, new, &["podbuf"])
                .unwrap_err();
            assert_eq!(
                error.issues,
                vec![crate::ContextIssue {
                    path: "app.api/Sample/reading".into(),
                    declaration: "dep.types.Reading".into(),
                    side,
                    reason: crate::ContextIssueReason::Missing,
                }]
            );
            assert!(error.to_string().contains("dep.types.Reading"));
            assert!(crate::diff_refs_with_contexts(&[&local], &[&local], old, new, &[]).is_ok());
        }
    }

    #[test]
    fn remote_growth_counts_only_old_holders_and_deduplicates_consumers() {
        let old_local = package("app.api", vec![]);
        let new_local = remote_holder(named("dep.types.Reading"));
        let old = remote_reading(false);
        let new = remote_reading(true);
        let report = crate::diff_refs_with_contexts(
            &[&old_local],
            &[&new_local],
            &[&old],
            &[&new],
            &["podbuf"],
        )
        .unwrap();
        assert!(remote_changes(&report).is_empty());
        let mut local = remote_holder(tuple(vec![
            ("first", named("dep.types.Reading")),
            ("second", named("dep.types.Reading")),
        ]));
        local.decls.push(struct_decl(
            "Other",
            vec![field("value", 1, named("dep.types.Reading"))],
        ));
        let report = checked_remote(&local, &old, &new, &["podbuf"]);
        let paths: Vec<_> = remote_changes(&report)
            .iter()
            .map(|c| c.path.as_str())
            .collect();
        assert_eq!(paths, ["app.api/Other/value", "app.api/Sample/reading"]);
    }

    #[test]
    fn remote_growth_in_induced_request_and_reply_tuples_is_reported() {
        let mut local = package("app.api", vec![]);
        local.interfaces = vec![super::interface(
            "Api",
            vec![
                command(
                    "send",
                    1,
                    vec![
                        param("reading", named("dep.types.Reading")),
                        param("sequence", wide()),
                    ],
                ),
                query(
                    "get",
                    2,
                    vec![],
                    tuple(vec![
                        ("reading", named("dep.types.Reading")),
                        ("sequence", wide()),
                    ]),
                ),
            ],
        )];
        let report = checked_remote(
            &local,
            &remote_reading(false),
            &remote_reading(true),
            &["podbuf"],
        );
        let paths: Vec<_> = remote_changes(&report)
            .iter()
            .map(|c| c.path.as_str())
            .collect();
        assert_eq!(paths, ["app.api/Api/get", "app.api/Api/send"]);
    }

    #[test]
    fn remote_union_arms_allow_direct_growth_but_examine_nested_heads() {
        let union = |name| {
            typl_decl(
                "Choice",
                v2::decl::Kind::UnionDef(v2::UnionDef {
                    arms: vec![v2::UnionArm {
                        name: "value".into(),
                        ordinal: 1,
                        type_ref: name,
                        ..Default::default()
                    }],
                    ..Default::default()
                }),
            )
        };
        let mut old = remote_reading(false);
        let mut new = remote_reading(true);
        old.decls.push(union("Reading".into()));
        new.decls.push(union("Reading".into()));
        let local = remote_holder(named("dep.types.Choice"));
        assert!(remote_changes(&checked_remote(&local, &old, &new, &["podbuf"])).is_empty());
        old.decls.push(struct_decl(
            "Outer",
            vec![field("items", 1, array(named("Reading"), 2, 2))],
        ));
        new.decls.push(struct_decl(
            "Outer",
            vec![field("items", 1, array(named("Reading"), 2, 2))],
        ));
        old.decls.retain(|d| d.name != "Choice");
        new.decls.retain(|d| d.name != "Choice");
        old.decls.push(union("Outer".into()));
        new.decls.push(union("Outer".into()));
        let report = checked_remote(&local, &old, &new, &["podbuf"]);
        assert_eq!(remote_changes(&report).len(), 1, "{report:?}");
    }

    #[test]
    fn remote_nested_growth_keeps_consumer_ownership() {
        let mut old = remote_reading(false);
        let mut new = remote_reading(true);
        old.decls.push(struct_decl(
            "Outer",
            vec![field("inner", 1, named("Reading"))],
        ));
        new.decls.push(struct_decl(
            "Outer",
            vec![field("inner", 1, named("Reading"))],
        ));
        let report = checked_remote(
            &remote_holder(named("dep.types.Outer")),
            &old,
            &new,
            &["podbuf"],
        );
        let changes = remote_changes(&report);
        assert_eq!(changes.len(), 2);
        assert!(changes.iter().all(|c| c.path == "app.api/Sample/reading"));
    }

    #[test]
    fn remote_signal_and_event_roots_examine_inline_members() {
        let mut old = remote_reading(false);
        let mut new = remote_reading(true);
        old.decls.push(struct_decl(
            "Outer",
            vec![field("inner", 1, named("Reading"))],
        ));
        new.decls.push(struct_decl(
            "Outer",
            vec![field("inner", 1, named("Reading"))],
        ));
        let mut local = package("app.api", vec![]);
        local.interfaces = vec![super::interface(
            "Api",
            vec![
                super::signal("signal", 1, "dep.types.Outer"),
                super::event("event", 2, "dep.types.Outer"),
            ],
        )];
        let report = checked_remote(&local, &old, &new, &["podbuf"]);
        assert_eq!(remote_changes(&report).len(), 2, "{report:?}");
    }

    #[test]
    fn remote_members_inside_local_union_arms_are_consumer_owned() {
        let mut old = remote_reading(false);
        let mut new = remote_reading(true);
        old.decls.push(struct_decl(
            "Outer",
            vec![field("inner", 1, named("Reading"))],
        ));
        new.decls.push(struct_decl(
            "Outer",
            vec![field("inner", 1, named("Reading"))],
        ));
        let local = package(
            "app.api",
            vec![typl_decl(
                "Choice",
                v2::decl::Kind::UnionDef(v2::UnionDef {
                    arms: vec![v2::UnionArm {
                        name: "value".into(),
                        ordinal: 1,
                        type_ref: "dep.types.Outer".into(),
                        ..Default::default()
                    }],
                    ..Default::default()
                }),
            )],
        );
        let report = checked_remote(&local, &old, &new, &["podbuf"]);
        assert_eq!(remote_changes(&report).len(), 1, "{report:?}");
        assert_eq!(remote_changes(&report)[0].path, "app.api/Choice/value");
    }

    #[test]
    fn local_inline_append_uses_each_sources_remote_head() {
        let local = |append: Option<v2::FieldType>| {
            let mut members = vec![
                field("reading", 1, named("dep.types.Reading")),
                field("small", 2, named("Small")),
            ];
            if let Some(ty) = append {
                members.push(field("extra", 3, ty));
            }
            package(
                "app.api",
                vec![
                    int_type("Small", "0", "255"),
                    struct_decl("Held", members),
                    struct_decl("Holder", vec![field("held", 1, named("Held"))]),
                ],
            )
        };
        let old_local = local(None);
        for (old_remote, new_remote, append, checked_break, shared_break) in [
            (
                remote_reading(false),
                remote_reading(true),
                named("Small"),
                true,
                false,
            ),
            (
                remote_reading(true),
                remote_reading(false),
                wide(),
                false,
                true,
            ),
        ] {
            let new_local = local(Some(append));
            let checked = crate::diff_refs_with_contexts(
                &[&old_local],
                &[&new_local],
                &[&old_remote],
                &[&new_remote],
                &["podbuf"],
            )
            .unwrap();
            let shared = diff_refs_with(&[&old_local], &[&new_local], &[&new_remote], &["podbuf"]);
            assert_eq!(
                !inline_append_paths(&checked).is_empty(),
                checked_break,
                "{checked:?}"
            );
            assert_eq!(
                !inline_append_paths(&shared).is_empty(),
                shared_break,
                "{shared:?}"
            );
        }
    }

    #[test]
    fn removed_nested_remote_declaration_is_missing_new_evidence() {
        let mut old = remote_reading(false);
        old.decls.push(struct_decl(
            "Outer",
            vec![field("inner", 1, named("Reading"))],
        ));
        let new = package(
            "dep.types",
            vec![struct_decl("Outer", vec![field("replacement", 1, wide())])],
        );
        let local = remote_holder(named("dep.types.Outer"));
        let error =
            crate::diff_refs_with_contexts(&[&local], &[&local], &[&old], &[&new], &["podbuf"])
                .unwrap_err();
        assert_eq!(
            error.issues,
            vec![crate::ContextIssue {
                path: "app.api/Sample/reading".into(),
                declaration: "dep.types.Reading".into(),
                side: crate::ContextSide::New,
                reason: crate::ContextIssueReason::Missing,
            }]
        );
    }

    #[test]
    fn missing_remote_issues_have_stable_consumer_order() {
        let local = package(
            "app.api",
            vec![struct_decl(
                "Sample",
                vec![
                    field("second", 1, named("dep.types.Reading")),
                    field(
                        "first",
                        2,
                        tuple(vec![
                            ("one", named("dep.types.Reading")),
                            ("two", named("dep.types.Reading")),
                        ]),
                    ),
                ],
            )],
        );
        let error = crate::diff_refs_with_contexts(&[&local], &[&local], &[], &[], &["podbuf"])
            .unwrap_err();
        let order: Vec<_> = error
            .issues
            .iter()
            .map(|i| (i.path.as_str(), i.side))
            .collect();
        assert_eq!(
            order,
            [
                ("app.api/Sample/first", crate::ContextSide::Old),
                ("app.api/Sample/first", crate::ContextSide::New),
                ("app.api/Sample/second", crate::ContextSide::Old),
                ("app.api/Sample/second", crate::ContextSide::New),
            ]
        );
    }

    fn typl_decl(name: &str, kind: v2::decl::Kind) -> v2::Decl {
        v2::Decl {
            limit: None,
            name: name.to_string(),
            visibility: v2::Visibility::Public as i32,
            is_error: false,
            doc: String::new(),
            labels: Vec::new(),
            deprecated: None,
            ordinal: 0,
            kind: Some(kind),
            links: Vec::new(),
            see: Vec::new(),
            since: Vec::new(),
        }
    }

    /// An `integer [min..max]` at `u8` width, so that it has a podbuf form.
    fn int_type(name: &str, min: &str, max: &str) -> v2::Decl {
        typl_decl(
            name,
            v2::decl::Kind::TypeDef(v2::TypeDef {
                backing: Some(v2::Backing {
                    kind: Some(v2::backing::Kind::Primitive(
                        v2::PrimitiveType::Integer as i32,
                    )),
                }),
                constraint: Some(v2::Constraint {
                    min: Some(min.to_string()),
                    max: Some(max.to_string()),
                    ..Default::default()
                }),
                declared_init: None,
                init: None,
                width: Some(v2::type_def::Width::IntWidth(v2::IntWidth::U8 as i32)),
            }),
        )
    }

    /// A `string [0..16]`, the key type of a map.
    fn string_type(name: &str) -> v2::Decl {
        typl_decl(
            name,
            v2::decl::Kind::TypeDef(v2::TypeDef {
                backing: Some(v2::Backing {
                    kind: Some(v2::backing::Kind::Primitive(
                        v2::PrimitiveType::String as i32,
                    )),
                }),
                constraint: Some(v2::Constraint {
                    len_min: Some(0),
                    len_max: Some(16),
                    ..Default::default()
                }),
                declared_init: None,
                init: None,
                width: None,
            }),
        )
    }

    fn named(reference: &str) -> v2::FieldType {
        v2::FieldType {
            optional: false,
            kind: Some(v2::field_type::Kind::Named(reference.to_string())),
        }
    }

    fn array(element: v2::FieldType, min: u64, max: u64) -> v2::FieldType {
        v2::FieldType {
            optional: false,
            kind: Some(v2::field_type::Kind::Array(Box::new(v2::ArrayType {
                element: Some(Box::new(element)),
                min,
                max,
            }))),
        }
    }

    fn map(key: v2::FieldType, value: v2::FieldType) -> v2::FieldType {
        v2::FieldType {
            optional: false,
            kind: Some(v2::field_type::Kind::Map(Box::new(v2::MapType {
                key: Some(Box::new(key)),
                value: Some(Box::new(value)),
                min: 0,
                max: 8,
            }))),
        }
    }

    fn tuple(fields: Vec<(&str, v2::FieldType)>) -> v2::FieldType {
        v2::FieldType {
            optional: false,
            kind: Some(v2::field_type::Kind::Tuple(v2::TupleType {
                fields: fields
                    .into_iter()
                    .map(|(name, ty)| v2::TupleField {
                        name: name.to_string(),
                        r#type: Some(ty),
                    })
                    .collect(),
            })),
        }
    }

    fn field(name: &str, ordinal: u32, ty: v2::FieldType) -> v2::StructMember {
        v2::StructMember {
            member: Some(v2::struct_member::Member::Field(Box::new(v2::Field {
                name: name.to_string(),
                ordinal,
                r#type: Some(ty),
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
        typl_decl(
            name,
            v2::decl::Kind::StructDef(v2::StructDef {
                members,
                fixed_layout: false,
            }),
        )
    }

    fn package(name: &str, decls: Vec<v2::Decl>) -> v2::Package {
        v2::Package {
            name: name.to_string(),
            decls,
            interfaces: Vec::new(),
            services: Vec::new(),
            retired: Vec::new(),
            unit: String::new(),
        }
    }

    /// `SensorReading { value: Level }`, the struct every fixture appends to.
    fn reading_v1() -> v2::Decl {
        struct_decl("SensorReading", vec![field("value", 1, named("Level"))])
    }

    /// An inline `integer [0..9223372036854775807]` at `u64` width: eight
    /// bytes at alignment 8, which no pad of a one-byte head can hold.
    fn wide() -> v2::FieldType {
        v2::FieldType {
            optional: false,
            kind: Some(v2::field_type::Kind::InlineScalar(Box::new(v2::TypeDef {
                backing: Some(v2::Backing {
                    kind: Some(v2::backing::Kind::Primitive(
                        v2::PrimitiveType::Integer as i32,
                    )),
                }),
                constraint: Some(v2::Constraint {
                    min: Some("0".to_string()),
                    max: Some("9223372036854775807".to_string()),
                    ..Default::default()
                }),
                declared_init: None,
                init: None,
                width: Some(v2::type_def::Width::IntWidth(v2::IntWidth::U64 as i32)),
            }))),
        }
    }

    /// `SensorReading { value: Level, quality: u64 }`: an append whose type
    /// holds 0, so the generic rule says compatible, and whose eight bytes
    /// grow the head from 8 to 16.
    fn reading_v2() -> v2::Decl {
        struct_decl(
            "SensorReading",
            vec![
                field("value", 1, named("Level")),
                field("quality", 2, wide()),
            ],
        )
    }

    /// `SensorReading { value: Level, quality: Level }`: an append the
    /// first-fit law places at offset 1, in the pad of the 8-byte head, so
    /// the head keeps its size.
    fn reading_v2_in_pads() -> v2::Decl {
        struct_decl(
            "SensorReading",
            vec![
                field("value", 1, named("Level")),
                field("quality", 2, named("Level")),
            ],
        )
    }

    /// `veh.common` with `SensorReading` as given and the inline uses: a
    /// struct field, a tuple member and an element of an exact-length array.
    fn inline_package(reading: v2::Decl) -> v2::Package {
        package(
            "veh.common",
            vec![
                int_type("Level", "0", "100"),
                reading,
                struct_decl(
                    "SensorBounds",
                    vec![
                        field("range", 1, named("SensorReading")),
                        field("limit", 2, named("Level")),
                        field(
                            "pair",
                            3,
                            tuple(vec![
                                ("low", named("Level")),
                                ("high", named("SensorReading")),
                            ]),
                        ),
                        field("window", 4, array(named("SensorReading"), 2, 2)),
                    ],
                ),
            ],
        )
    }

    /// `veh.common` with `SensorReading` as given and only tail uses: a
    /// bounded array element and a map value, each a tail block with a stride.
    fn tail_package(reading: v2::Decl) -> v2::Package {
        package(
            "veh.common",
            vec![
                int_type("Level", "0", "100"),
                string_type("Label"),
                reading,
                struct_decl(
                    "Log",
                    vec![
                        field("entries", 1, array(named("SensorReading"), 0, 8)),
                        field("by_label", 2, map(named("Label"), named("SensorReading"))),
                    ],
                ),
            ],
        )
    }

    fn diff(old: &v2::Package, new: &v2::Package, encodings: &[&str]) -> crate::DiffReport {
        diff_refs_with(&[old], &[new], &[], encodings)
    }

    /// The append grows the head of a struct that three heads of the old
    /// side hold inline, so each inline copy would have to move the fields
    /// after it: a podbuf break naming the three uses.
    #[test]
    fn appending_to_a_struct_nested_inline_is_a_podbuf_break_naming_the_uses() {
        let report = diff(
            &inline_package(reading_v1()),
            &inline_package(reading_v2()),
            &["podbuf"],
        );
        let change = report
            .changes
            .iter()
            .find(|change| change.category == Category::PodbufInlineAppend)
            .expect("the append is reported as a podbuf inline append");
        assert_eq!(change.verdict, Verdict::Breaking);
        assert_eq!(change.path, "veh.common/SensorReading/quality");
        assert_eq!(change.before, None);
        assert_eq!(
            change.after.as_deref(),
            Some(
                "nested inline in veh.common/SensorBounds/pair, \
                 veh.common/SensorBounds/range, veh.common/SensorBounds/window"
            )
        );
        assert_eq!(report.verdict, Verdict::Breaking);
    }

    /// An append that first-fit places in the pad bytes of the old head keeps
    /// the head size, and `verify` does not check pads (ADR-0031 decision 8),
    /// so no inline copy has to move: the ordinary compatible `decl_added`
    /// stands alone, with no `podbuf_inline_append` line, under podbuf too.
    #[test]
    fn an_append_that_fits_in_the_pad_bytes_of_an_inline_struct_is_not_a_podbuf_break() {
        let report = diff(
            &inline_package(reading_v1()),
            &inline_package(reading_v2_in_pads()),
            &["podbuf"],
        );
        assert_eq!(report.verdict, Verdict::Compatible, "{:?}", report.changes);
        let appended = report
            .changes
            .iter()
            .find(|change| change.path == "veh.common/SensorReading/quality")
            .expect("the append is reported");
        assert_eq!(appended.category, Category::DeclAdded);
        assert!(
            report
                .changes
                .iter()
                .all(|change| change.category != Category::PodbufInlineAppend),
            "{:?}",
            report.changes
        );
    }

    /// A `u8` type declared in the package `name`, for a field whose type
    /// lives in another package or in the context.
    fn level_package(name: &str) -> v2::Package {
        package(name, vec![int_type("Level", "0", "100")])
    }

    /// `veh.common` holding `SensorReading` with the given members, and the
    /// holder `SensorBounds { range: SensorReading }`.
    fn held(members: Vec<v2::StructMember>) -> v2::Package {
        package(
            "veh.common",
            vec![
                int_type("Level", "0", "100"),
                struct_decl("SensorReading", members),
                struct_decl(
                    "SensorBounds",
                    vec![field("range", 1, named("SensorReading"))],
                ),
            ],
        )
    }

    #[track_caller]
    fn inline_append_paths(report: &crate::DiffReport) -> Vec<&str> {
        report
            .changes
            .iter()
            .filter(|change| change.category == Category::PodbufInlineAppend)
            .map(|change| change.path.as_str())
            .collect()
    }

    /// Two fields appended at once: `flag: Level`, which first-fit places at
    /// offset 1 in the old pad, and `quality: u64`, which goes to offset 8
    /// and grows the head. The line is drawn for a field that does not fit
    /// entirely inside the old head only; the verdict is breaking either way.
    #[test]
    fn a_multi_field_append_draws_a_line_for_the_fields_past_the_old_head_only() {
        let new = struct_decl(
            "SensorReading",
            vec![
                field("value", 1, named("Level")),
                field("flag", 2, named("Level")),
                field("quality", 3, wide()),
            ],
        );
        let report = diff(
            &inline_package(reading_v1()),
            &inline_package(new),
            &["podbuf"],
        );
        assert_eq!(report.verdict, Verdict::Breaking, "{:?}", report.changes);
        assert_eq!(
            inline_append_paths(&report),
            ["veh.common/SensorReading/quality"],
            "{:?}",
            report.changes
        );
    }

    /// `ty`, optional: its bytes are those of `ty`, its presence a flag bit.
    fn optional(mut ty: v2::FieldType) -> v2::FieldType {
        ty.optional = true;
        ty
    }

    /// The diff of `SensorReading { value: Level }` against the same struct
    /// with `(name, ty)` appended, `Label` (`string [0..16]`) declared beside.
    fn appended(name: &str, ty: v2::FieldType) -> crate::DiffReport {
        let with_label = |reading: v2::Decl| {
            let mut package = inline_package(reading);
            package.decls.push(string_type("Label"));
            package
        };
        let new = struct_decl(
            "SensorReading",
            vec![field("value", 1, named("Level")), field(name, 2, ty)],
        );
        diff(&with_label(reading_v1()), &with_label(new), &["podbuf"])
    }

    #[track_caller]
    fn assert_one_line(report: &crate::DiffReport, field: &str) {
        assert_eq!(report.verdict, Verdict::Breaking, "{:?}", report.changes);
        assert_eq!(
            inline_append_paths(report),
            [format!("veh.common/SensorReading/{field}")],
            "{:?}",
            report.changes
        );
    }

    /// An appended field that starts inside the old head and ends past it
    /// does not fit inside the old head, so it grows the head and draws the
    /// line: an optional `[Level; 8]`, eight bytes at alignment 1, which
    /// first-fit places at 2..10 against an old head of 8 (the flags byte
    /// takes offset 1).
    #[test]
    fn an_appended_inline_array_that_straddles_the_old_head_end_is_a_break() {
        let report = appended("block", optional(array(named("Level"), 8, 8)));
        assert_one_line(&report, "block");
    }

    /// The boundary of "does not fit": an optional `[Level; 6]` at 2..8 ends
    /// exactly at the old head's size of 8, fits, and draws no line; an
    /// optional `[Level; 7]` at 2..9 ends one byte past it and draws the line.
    #[test]
    fn a_field_that_ends_exactly_at_the_old_head_size_fits() {
        let report = appended("block", optional(array(named("Level"), 6, 6)));
        assert_eq!(report.verdict, Verdict::Compatible, "{:?}", report.changes);
        assert!(
            inline_append_paths(&report).is_empty(),
            "{:?}",
            report.changes
        );
    }

    #[test]
    fn a_field_that_ends_one_byte_past_the_old_head_size_does_not_fit() {
        let report = appended("block", optional(array(named("Level"), 7, 7)));
        assert_one_line(&report, "block");
    }

    /// The same for a descriptor: an optional `string [0..16]` is eight bytes
    /// at alignment 4, placed at 4..12 against an old head of 8.
    #[test]
    fn an_appended_descriptor_that_straddles_the_old_head_end_is_a_break() {
        let report = appended("label", optional(named("Label")));
        assert_one_line(&report, "label");
    }

    /// A package passed in both `old` and `context` (as a caller that passes
    /// its whole workspace as context does) is read once on the old side:
    /// the detail names each inline use once.
    #[test]
    fn a_package_in_both_old_and_context_names_each_use_once() {
        let old = inline_package(reading_v1());
        let new = inline_package(reading_v2());
        let report = diff_refs_with(&[&old], &[&new], &[&old], &["podbuf"]);
        let change = report
            .changes
            .iter()
            .find(|change| change.category == Category::PodbufInlineAppend)
            .expect("the append is reported");
        assert_eq!(
            change.after.as_deref(),
            Some(
                "nested inline in veh.common/SensorBounds/pair, \
                 veh.common/SensorBounds/range, veh.common/SensorBounds/window"
            )
        );
    }

    /// A package passed in both `new` and `context` is read at its first
    /// occurrence, the new side: the new head holds the appended field, so
    /// the growing append is a break. Read at the context's copy, the old
    /// declaration, the field would not be found.
    #[test]
    fn a_package_in_both_new_and_context_is_read_from_the_new_side() {
        let old = inline_package(reading_v1());
        let new = inline_package(reading_v2());
        let report = diff_refs_with(&[&old], &[&new], &[&old], &["podbuf"]);
        assert_eq!(report.verdict, Verdict::Breaking, "{:?}", report.changes);
        assert_eq!(
            inline_append_paths(&report),
            ["veh.common/SensorReading/quality"],
            "{:?}",
            report.changes
        );
    }

    /// The appended field's type is declared in another package of the
    /// workspace: the new head is laid out over the whole new side, and the
    /// one-byte field fits in the old pad.
    #[test]
    fn a_pad_fit_append_whose_type_is_in_another_package_is_not_a_break() {
        let other = level_package("veh.other");
        let old = [held(vec![field("value", 1, named("Level"))]), other.clone()];
        let new = [
            held(vec![
                field("value", 1, named("Level")),
                field("quality", 2, named("veh.other.Level")),
            ]),
            other,
        ];
        let old: Vec<&v2::Package> = old.iter().collect();
        let new: Vec<&v2::Package> = new.iter().collect();
        let report = diff_refs_with(&old, &new, &[], &["podbuf"]);
        assert_eq!(report.verdict, Verdict::Compatible, "{:?}", report.changes);
        assert!(
            inline_append_paths(&report).is_empty(),
            "{:?}",
            report.changes
        );
    }

    /// The struct's fields are typed from a context package, as `ridl.std`
    /// is passed: both heads are laid out over the context too, and the
    /// one-byte appended field fits in the old pad.
    #[test]
    fn a_pad_fit_append_whose_type_is_in_the_context_is_not_a_break() {
        let context = level_package("ridl.std");
        let old = held(vec![field("value", 1, named("ridl.std.Level"))]);
        let new = held(vec![
            field("value", 1, named("ridl.std.Level")),
            field("quality", 2, named("ridl.std.Level")),
        ]);
        let report = diff_refs_with(&[&old], &[&new], &[&context], &["podbuf"]);
        assert_eq!(report.verdict, Verdict::Compatible, "{:?}", report.changes);
        assert!(
            inline_append_paths(&report).is_empty(),
            "{:?}",
            report.changes
        );
    }

    /// The old struct's field is typed from the context: the old side is
    /// laid out with the context packages, so the old head has a size and
    /// the growing append is a break.
    #[test]
    fn a_growing_append_to_a_struct_with_a_context_typed_field_is_a_break() {
        let context = level_package("ridl.std");
        let old = held(vec![field("value", 1, named("ridl.std.Level"))]);
        let new = held(vec![
            field("value", 1, named("ridl.std.Level")),
            field("quality", 2, wide()),
        ]);
        let report = diff_refs_with(&[&old], &[&new], &[&context], &["podbuf"]);
        assert_eq!(report.verdict, Verdict::Breaking, "{:?}", report.changes);
        assert_eq!(
            inline_append_paths(&report),
            ["veh.common/SensorReading/quality"],
            "{:?}",
            report.changes
        );
    }

    /// `veh.common` holding `SensorReading { value: veh.remote.Level }`, a
    /// struct whose head reaches a package that neither side nor the context
    /// holds, with the appended `members` and the holder's field `range`.
    fn held_unresolved(members: Vec<v2::StructMember>, range: v2::FieldType) -> v2::Package {
        let mut fields = vec![field("value", 1, named("veh.remote.Level"))];
        fields.extend(members);
        package(
            "veh.common",
            vec![
                int_type("Level", "0", "100"),
                struct_decl("SensorReading", fields),
                struct_decl("SensorBounds", vec![field("range", 1, range)]),
            ],
        )
    }

    /// The held struct's head reaches a package neither side nor the context
    /// holds, so the law lays out neither head. The holder names the struct
    /// directly, so the use is still found, and the old head is read as
    /// grown: the growing append draws the line.
    #[test]
    fn a_growing_append_to_a_struct_whose_old_head_cannot_be_laid_out_is_a_break() {
        let old = held_unresolved(vec![], named("SensorReading"));
        let new = held_unresolved(vec![field("quality", 2, wide())], named("SensorReading"));
        let report = diff(&old, &new, &["podbuf"]);
        assert_eq!(report.verdict, Verdict::Breaking, "{:?}", report.changes);
        assert_eq!(
            inline_append_paths(&report),
            ["veh.common/SensorReading/quality"],
            "{:?}",
            report.changes
        );
        let change = report
            .changes
            .iter()
            .find(|change| change.category == Category::PodbufInlineAppend)
            .unwrap();
        assert_eq!(
            change.after.as_deref(),
            Some("nested inline in veh.common/SensorBounds/range")
        );
    }

    /// With no old head to measure against, a one-byte append draws the line
    /// too: the rule cannot tell a pad-fit append from a growing one, and
    /// keeps the conservative verdict.
    #[test]
    fn a_one_byte_append_to_a_struct_whose_old_head_cannot_be_laid_out_is_a_break() {
        let old = held_unresolved(vec![], named("SensorReading"));
        let new = held_unresolved(
            vec![field("quality", 2, named("Level"))],
            named("SensorReading"),
        );
        let report = diff(&old, &new, &["podbuf"]);
        assert_eq!(report.verdict, Verdict::Breaking, "{:?}", report.changes);
        assert_eq!(
            inline_append_paths(&report),
            ["veh.common/SensorReading/quality"],
            "{:?}",
            report.changes
        );
    }

    /// The holder is an exact-length array of the struct whose head cannot
    /// be laid out: the array's elements sit at fixed offsets of the holder's
    /// head, so the use is found by the type's shape and the line is drawn.
    #[test]
    fn a_growing_append_to_a_struct_held_in_a_fixed_array_whose_old_head_cannot_be_laid_out_is_a_break()
     {
        let window = array(named("SensorReading"), 2, 2);
        let old = held_unresolved(vec![], window.clone());
        let new = held_unresolved(vec![field("quality", 2, wide())], window);
        let report = diff(&old, &new, &["podbuf"]);
        assert_eq!(report.verdict, Verdict::Breaking, "{:?}", report.changes);
        assert_eq!(
            inline_append_paths(&report),
            ["veh.common/SensorReading/quality"],
            "{:?}",
            report.changes
        );
    }

    /// The holder is a bounded array of the struct whose head cannot be laid
    /// out: a tail block with a stride, not a fixed offset of a head, so the
    /// shape draws no use and the append is compatible, as it is when the
    /// law lays the struct out.
    #[test]
    fn a_growing_append_to_a_struct_held_in_a_bounded_array_whose_old_head_cannot_be_laid_out_is_not_a_break()
     {
        let entries = array(named("SensorReading"), 0, 8);
        let old = held_unresolved(vec![], entries.clone());
        let new = held_unresolved(vec![field("quality", 2, wide())], entries);
        let report = diff(&old, &new, &["podbuf"]);
        assert_eq!(report.verdict, Verdict::Compatible, "{:?}", report.changes);
        assert!(
            inline_append_paths(&report).is_empty(),
            "{:?}",
            report.changes
        );
    }

    /// The holder is a tuple one of whose members is the struct whose head
    /// cannot be laid out: the member sits at a fixed offset of the tuple's
    /// head, so the use is found by shape.
    #[test]
    fn a_growing_append_to_a_struct_held_in_a_tuple_whose_old_head_cannot_be_laid_out_is_a_break() {
        let pair = tuple(vec![
            ("low", named("Level")),
            ("high", named("SensorReading")),
        ]);
        let old = held_unresolved(vec![], pair.clone());
        let new = held_unresolved(vec![field("quality", 2, wide())], pair);
        let report = diff(&old, &new, &["podbuf"]);
        assert_eq!(report.verdict, Verdict::Breaking, "{:?}", report.changes);
        assert_eq!(
            inline_append_paths(&report),
            ["veh.common/SensorReading/quality"],
            "{:?}",
            report.changes
        );
    }

    /// Two packages declare a `SensorReading` whose head cannot be laid out,
    /// and the holder names the other package's: the shape walk reads the
    /// declaring package as well as the name, so the append to `veh.common`'s
    /// struct has no use and draws no line.
    #[test]
    fn a_holder_naming_another_packages_struct_of_the_same_name_is_not_a_use() {
        let other = package(
            "veh.other",
            vec![struct_decl(
                "SensorReading",
                vec![field("value", 1, named("veh.remote.Level"))],
            )],
        );
        let old = [
            held_unresolved(vec![], named("veh.other.SensorReading")),
            other.clone(),
        ];
        let new = [
            held_unresolved(
                vec![field("quality", 2, wide())],
                named("veh.other.SensorReading"),
            ),
            other,
        ];
        let old: Vec<&v2::Package> = old.iter().collect();
        let new: Vec<&v2::Package> = new.iter().collect();
        let report = diff_refs_with(&old, &new, &[], &["podbuf"]);
        assert_eq!(report.verdict, Verdict::Compatible, "{:?}", report.changes);
        assert!(
            inline_append_paths(&report).is_empty(),
            "{:?}",
            report.changes
        );
    }

    /// The holder is a bounded array of a tuple holding the struct whose head
    /// cannot be laid out: the tuple's head cannot grow, so the member sits at
    /// a fixed offset inside each element, and the use is found by shape as
    /// the law finds it when the struct resolves.
    #[test]
    fn a_growing_append_to_a_struct_held_in_a_tuple_of_a_bounded_array_whose_old_head_cannot_be_laid_out_is_a_break()
     {
        let entries = array(
            tuple(vec![
                ("reading", named("SensorReading")),
                ("at", named("Level")),
            ]),
            0,
            4,
        );
        let old = held_unresolved(vec![], entries.clone());
        let new = held_unresolved(vec![field("quality", 2, wide())], entries);
        let report = diff(&old, &new, &["podbuf"]);
        assert_eq!(report.verdict, Verdict::Breaking, "{:?}", report.changes);
        assert_eq!(
            inline_append_paths(&report),
            ["veh.common/SensorReading/quality"],
            "{:?}",
            report.changes
        );
    }

    /// The holder is a stream of the struct whose head cannot be laid out: a
    /// stream has no form and holds nothing in a head, so no use by shape
    /// either, and the append is compatible.
    #[test]
    fn a_growing_append_to_a_struct_streamed_whose_old_head_cannot_be_laid_out_is_not_a_break() {
        let streamed = v2::FieldType {
            optional: false,
            kind: Some(v2::field_type::Kind::Stream(v2::StreamType {
                element: Some(v2::stream_type::Element::Named("SensorReading".to_string())),
            })),
        };
        let old = held_unresolved(vec![], streamed.clone());
        let new = held_unresolved(vec![field("quality", 2, wide())], streamed);
        let report = diff(&old, &new, &["podbuf"]);
        assert_eq!(report.verdict, Verdict::Compatible, "{:?}", report.changes);
        assert!(
            inline_append_paths(&report).is_empty(),
            "{:?}",
            report.changes
        );
    }

    /// The holder is a bounded array with a non-zero minimum: still a tail
    /// block with a stride, not an exact-length array, so no use by shape.
    #[test]
    fn a_growing_append_to_a_struct_held_in_a_bounded_array_with_a_minimum_whose_old_head_cannot_be_laid_out_is_not_a_break()
     {
        let entries = array(named("SensorReading"), 2, 8);
        let old = held_unresolved(vec![], entries.clone());
        let new = held_unresolved(vec![field("quality", 2, wide())], entries);
        let report = diff(&old, &new, &["podbuf"]);
        assert_eq!(report.verdict, Verdict::Compatible, "{:?}", report.changes);
        assert!(
            inline_append_paths(&report).is_empty(),
            "{:?}",
            report.changes
        );
    }

    /// The old head cannot be laid out and the new head can, because the
    /// package the struct reaches is new on the new side: with no old size to
    /// measure against, a one-byte append the new head places in its pads is
    /// still read as grown.
    #[test]
    fn a_pad_fit_append_whose_old_head_cannot_be_laid_out_but_new_head_can_is_a_break() {
        let old = held_unresolved(vec![], named("SensorReading"));
        let new = [
            held_unresolved(
                vec![field("quality", 2, named("Level"))],
                named("SensorReading"),
            ),
            level_package("veh.remote"),
        ];
        let new: Vec<&v2::Package> = new.iter().collect();
        let report = diff_refs_with(&[&old], &new, &[], &["podbuf"]);
        assert_eq!(report.verdict, Verdict::Breaking, "{:?}", report.changes);
        assert_eq!(
            inline_append_paths(&report),
            ["veh.common/SensorReading/quality"],
            "{:?}",
            report.changes
        );
    }

    /// `held_unresolved` with no holder field (`range` is a `Level`) and the
    /// interface `Ctl` holding `interactions`.
    fn interface_unresolved(
        members: Vec<v2::StructMember>,
        interactions: Vec<v2::Decl>,
    ) -> v2::Package {
        let mut package = held_unresolved(members, named("Level"));
        package.interfaces = vec![super::interface("Ctl", interactions)];
        package
    }

    /// A two-parameter call whose induced argument struct holds the struct
    /// whose head cannot be laid out: the root is read by shape, and the use
    /// is the interaction. A call with the struct as its one named parameter
    /// sends the struct as its own root, which is no use, by shape as by the
    /// law.
    #[test]
    fn a_call_whose_argument_struct_holds_a_struct_whose_old_head_cannot_be_laid_out_is_a_break() {
        let two = || {
            vec![command(
                "set",
                1,
                vec![
                    param("a", named("SensorReading")),
                    param("b", named("Level")),
                ],
            )]
        };
        let report = diff(
            &interface_unresolved(vec![], two()),
            &interface_unresolved(vec![field("quality", 2, wide())], two()),
            &["podbuf"],
        );
        assert_eq!(report.verdict, Verdict::Breaking, "{:?}", report.changes);
        let change = report
            .changes
            .iter()
            .find(|change| change.category == Category::PodbufInlineAppend)
            .unwrap_or_else(|| panic!("the use is found: {:?}", report.changes));
        assert_eq!(
            change.after.as_deref(),
            Some("nested inline in veh.common/Ctl/set")
        );

        let one = || vec![command("set", 1, vec![param("a", named("SensorReading"))])];
        let report = diff(
            &interface_unresolved(vec![], one()),
            &interface_unresolved(vec![field("quality", 2, wide())], one()),
            &["podbuf"],
        );
        assert_eq!(report.verdict, Verdict::Compatible, "{:?}", report.changes);
    }

    /// A fixed payload that is an exact-length array of the struct whose head
    /// cannot be laid out has no head, so the struct inside it is not held;
    /// an exact-length array of a tuple holding the struct is, through the
    /// tuple's head. The root is read by shape as the law reads it.
    #[test]
    fn an_exact_array_root_of_a_struct_whose_old_head_cannot_be_laid_out_is_not_a_use_but_of_a_tuple_is()
     {
        let of_struct = || vec![fixed("window", 1, array(named("SensorReading"), 2, 2))];
        let report = diff(
            &interface_unresolved(vec![], of_struct()),
            &interface_unresolved(vec![field("quality", 2, wide())], of_struct()),
            &["podbuf"],
        );
        assert_eq!(report.verdict, Verdict::Compatible, "{:?}", report.changes);

        let of_tuple = || {
            vec![fixed(
                "window",
                1,
                array(
                    tuple(vec![
                        ("reading", named("SensorReading")),
                        ("at", named("Level")),
                    ]),
                    2,
                    2,
                ),
            )]
        };
        let report = diff(
            &interface_unresolved(vec![], of_tuple()),
            &interface_unresolved(vec![field("quality", 2, wide())], of_tuple()),
            &["podbuf"],
        );
        assert_eq!(report.verdict, Verdict::Breaking, "{:?}", report.changes);
        assert_eq!(
            inline_append_paths(&report),
            ["veh.common/SensorReading/quality"],
            "{:?}",
            report.changes
        );
    }

    /// The shape walk and the form-based reading find the same holders: for
    /// every shape in the table, built over a struct the law lays out, the
    /// shape walk answers as `field_form` followed by `holds_inline` does, and
    /// the root variant as `root_holds_inline` does; each row also states the
    /// expected answer, so the two cannot agree by both being wrong.
    #[test]
    fn the_shape_walk_finds_the_holders_the_law_finds() {
        use ridl_ir::projection::flatbuffers::Packages;
        use ridl_ir::projection::podbuf::{
            Inlined, field_form, root_shape_holds_inline, shape_holds_inline,
        };

        let home = package(
            "veh.common",
            vec![
                int_type("Level", "0", "100"),
                string_type("Label"),
                reading_v1(),
            ],
        );
        let packages = Packages {
            package: &home,
            others: &[],
        };
        let target = Inlined::Declaration {
            package: "veh.common".to_string(),
            name: "SensorReading".to_string(),
        };
        let reading = || named("SensorReading");
        let optional = || v2::FieldType {
            optional: true,
            ..named("SensorReading")
        };
        let pair = || tuple(vec![("reading", reading()), ("at", named("Level"))]);
        // (label, type, held in a struct field, held at a root)
        let table: Vec<(&str, v2::FieldType, bool, bool)> = vec![
            ("direct", reading(), true, false),
            ("optional", optional(), true, false),
            ("exact array", array(reading(), 2, 2), true, false),
            ("bounded array 0..8", array(reading(), 0, 8), false, false),
            ("bounded array 2..8", array(reading(), 2, 8), false, false),
            ("bounded array of a tuple", array(pair(), 0, 4), true, true),
            (
                "map with the struct in the value tuple",
                map(named("Label"), pair()),
                true,
                true,
            ),
            (
                "map with the struct as the value",
                map(named("Label"), reading()),
                false,
                false,
            ),
            ("tuple", pair(), true, true),
            (
                "nested tuple",
                tuple(vec![("inner", pair()), ("at", named("Level"))]),
                true,
                true,
            ),
            ("exact array of a tuple", array(pair(), 2, 2), true, true),
            (
                "exact array of an exact array",
                array(array(reading(), 2, 2), 2, 2),
                true,
                false,
            ),
            ("another type", named("Level"), false, false),
            ("a scalar", wide(), false, false),
        ];
        for (label, ty, in_field, at_root) in table {
            let form = field_form(packages, &ty).unwrap_or_else(|err| panic!("{label}: {err:?}"));
            let law = crate::walk::holds_inline(&form, &target, true);
            let shape = shape_holds_inline(packages, &ty, "veh.common", "SensorReading");
            assert_eq!(law, in_field, "{label}: the law reads a field");
            assert_eq!(shape, in_field, "{label}: the shape reads a field");
            let law = crate::walk::root_holds_inline(&form, &target);
            let shape = root_shape_holds_inline(packages, &ty, "veh.common", "SensorReading");
            assert_eq!(law, at_root, "{label}: the law reads a root");
            assert_eq!(shape, at_root, "{label}: the shape reads a root");
        }
    }

    /// The appended field's type is itself new on the new side: the new head
    /// is laid out over the new side, where the type resolves, and the
    /// one-byte field fits in the old pad.
    #[test]
    fn a_pad_fit_append_whose_type_is_new_on_the_new_side_is_not_a_break() {
        let old = held(vec![field("value", 1, named("Level"))]);
        let mut new = held(vec![
            field("value", 1, named("Level")),
            field("quality", 2, named("Fresh")),
        ]);
        new.decls.push(int_type("Fresh", "0", "10"));
        let report = diff(&old, &new, &["podbuf"]);
        assert_eq!(report.verdict, Verdict::Compatible, "{:?}", report.changes);
        assert!(
            inline_append_paths(&report).is_empty(),
            "{:?}",
            report.changes
        );
    }

    /// An appended field the layout law refuses — an optional bare `string`
    /// with no length bound, which the generic rule accepts because an
    /// optional reads as absent — leaves the new head without a size, and
    /// the rule reads such a struct as grown: the earlier, conservative
    /// verdict.
    #[test]
    fn an_append_whose_form_the_law_refuses_is_read_as_grown() {
        let refused = struct_decl(
            "SensorReading",
            vec![
                field("value", 1, named("Level")),
                field(
                    "note",
                    2,
                    v2::FieldType {
                        optional: true,
                        kind: Some(v2::field_type::Kind::Primitive(
                            v2::PrimitiveType::String as i32,
                        )),
                    },
                ),
            ],
        );
        let report = diff(
            &inline_package(reading_v1()),
            &inline_package(refused),
            &["podbuf"],
        );
        let change = report
            .changes
            .iter()
            .find(|change| change.category == Category::PodbufInlineAppend)
            .unwrap_or_else(|| panic!("the append is reported: {:?}", report.changes));
        assert_eq!(change.verdict, Verdict::Breaking);
        assert_eq!(change.path, "veh.common/SensorReading/note");
    }

    /// A holder that is new on the new side has no published copy of the
    /// struct, so it does not make the append a break: the struct is held
    /// inline nowhere on the old side.
    #[test]
    fn a_holder_new_on_the_new_side_does_not_make_the_append_a_break() {
        let old = package(
            "veh.common",
            vec![int_type("Level", "0", "100"), reading_v1()],
        );
        let report = diff(&old, &inline_package(reading_v2()), &["podbuf"]);
        assert_eq!(report.verdict, Verdict::Compatible, "{:?}", report.changes);
        assert!(
            report
                .changes
                .iter()
                .all(|change| change.category != Category::PodbufInlineAppend),
            "{:?}",
            report.changes
        );
    }

    /// When an old holder exists beside a holder new on the new side, the
    /// append is a break and the detail names the old holders only.
    #[test]
    fn the_detail_names_the_holders_of_the_old_side_only() {
        let mut new = inline_package(reading_v2());
        new.decls.push(struct_decl(
            "Frame",
            vec![field("reading", 1, named("SensorReading"))],
        ));
        let report = diff(&inline_package(reading_v1()), &new, &["podbuf"]);
        let change = report
            .changes
            .iter()
            .find(|change| change.category == Category::PodbufInlineAppend)
            .expect("the append is reported");
        assert_eq!(change.verdict, Verdict::Breaking);
        assert_eq!(
            change.after.as_deref(),
            Some(
                "nested inline in veh.common/SensorBounds/pair, \
                 veh.common/SensorBounds/range, veh.common/SensorBounds/window"
            )
        );
    }

    #[test]
    fn the_same_append_is_compatible_without_podbuf_and_listed_under_its_heading() {
        let report = diff(
            &inline_package(reading_v1()),
            &inline_package(reading_v2()),
            &[],
        );
        assert_eq!(report.verdict, Verdict::Compatible);
        let change = report
            .changes
            .iter()
            .find(|change| change.category == Category::PodbufInlineAppend)
            .expect("the append is still reported, as compatible");
        assert_eq!(change.verdict, Verdict::Compatible);
        let text = render_text(&report);
        assert!(
            text.contains(
                "breaking under podbuf:\n  [compatible] podbuf_inline_append \
                 veh.common/SensorReading/quality: (absent) -> nested inline in"
            ),
            "{text}"
        );
    }

    #[test]
    fn an_encoding_without_podbuf_rules_leaves_the_verdict_compatible() {
        let report = diff(
            &inline_package(reading_v1()),
            &inline_package(reading_v2()),
            &["flatbuffers", "proto3"],
        );
        assert_eq!(report.verdict, Verdict::Compatible);
    }

    /// An inline use in another package of the old side is found and named:
    /// the search covers the whole workspace, not the package of the struct.
    #[test]
    fn an_inline_use_in_another_package_is_named() {
        let old = [
            package(
                "veh.common",
                vec![int_type("Level", "0", "100"), reading_v1()],
            ),
            package(
                "veh.other",
                vec![struct_decl(
                    "Frame",
                    vec![field("reading", 1, named("veh.common.SensorReading"))],
                )],
            ),
        ];
        let new = [
            package(
                "veh.common",
                vec![int_type("Level", "0", "100"), reading_v2()],
            ),
            old[1].clone(),
        ];
        let old: Vec<&v2::Package> = old.iter().collect();
        let new: Vec<&v2::Package> = new.iter().collect();
        let report = diff_refs_with(&old, &new, &[], &["podbuf"]);
        let change = report
            .changes
            .iter()
            .find(|change| change.category == Category::PodbufInlineAppend)
            .expect("the cross-package use is found");
        assert_eq!(change.verdict, Verdict::Breaking);
        assert_eq!(
            change.after.as_deref(),
            Some("nested inline in veh.other/Frame/reading")
        );
    }

    /// A struct used only behind a descriptor, as the element of a bounded
    /// array or the value of a map entry, can grow: the descriptor's stride
    /// gives the producer's size, and the fields past it read as 0.
    #[test]
    fn an_appended_field_to_an_array_element_type_is_compatible_under_podbuf() {
        let report = diff(
            &tail_package(reading_v1()),
            &tail_package(reading_v2()),
            &["podbuf"],
        );
        assert_eq!(report.verdict, Verdict::Compatible, "{:?}", report.changes);
        assert!(
            report
                .changes
                .iter()
                .all(|change| change.category != Category::PodbufInlineAppend),
            "{:?}",
            report.changes
        );
    }

    /// An appended non-optional field whose type excludes 0 is breaking under
    /// the generic rule (driftsys/ridl#598); podbuf adds no second line to it.
    #[test]
    fn an_appended_field_whose_type_excludes_zero_is_breaking_under_every_encoding() {
        let with_nonzero = |reading: v2::Decl| {
            let mut package = inline_package(reading);
            package.decls.push(int_type("Positive", "1", "100"));
            package
        };
        let new = struct_decl(
            "SensorReading",
            vec![
                field("value", 1, named("Level")),
                field("nonzero", 2, named("Positive")),
            ],
        );
        for encodings in [&[][..], &["podbuf"][..]] {
            let report = diff(
                &with_nonzero(reading_v1()),
                &with_nonzero(new.clone()),
                encodings,
            );
            assert_eq!(report.verdict, Verdict::Breaking, "{encodings:?}");
            let appended = report
                .changes
                .iter()
                .find(|change| change.path == "veh.common/SensorReading/nonzero")
                .expect("the append is reported");
            assert_eq!(appended.category, Category::DeclAdded);
            assert_eq!(appended.verdict, Verdict::Breaking);
            assert!(
                report
                    .changes
                    .iter()
                    .all(|change| change.category != Category::PodbufInlineAppend),
                "{encodings:?}: {:?}",
                report.changes
            );
        }
    }

    /// A field removed from a struct, its slot held by a tombstone, is
    /// `decl_removed`, breaking, whatever the encodings: the type is gone from
    /// the source, so its bytes cannot be kept. podbuf adds no second line.
    #[test]
    fn a_retired_field_is_breaking_under_every_encoding() {
        let retired = struct_decl(
            "SensorReading",
            vec![field("value", 1, named("Level")), reserved_field(2)],
        );
        for encodings in [&[][..], &["podbuf"][..]] {
            let report = diff(
                &inline_package(reading_v2()),
                &inline_package(retired.clone()),
                encodings,
            );
            assert_eq!(report.verdict, Verdict::Breaking, "{encodings:?}");
            let removed = report
                .changes
                .iter()
                .find(|change| change.path == "veh.common/SensorReading/quality")
                .expect("the removal is reported");
            assert_eq!(removed.category, Category::DeclRemoved);
            assert_eq!(removed.verdict, Verdict::Breaking);
            assert_eq!(
                report
                    .changes
                    .iter()
                    .filter(|change| change.path == "veh.common/SensorReading/quality")
                    .count(),
                1,
                "{encodings:?}: {:?}",
                report.changes
            );
        }
    }

    /// A struct inside a tuple that is the element of a bounded array sits at
    /// a fixed offset of the tuple's head: the element may grow, the struct
    /// inside it may not.
    #[test]
    fn a_struct_inside_a_tuple_element_of_a_bounded_array_is_an_inline_use() {
        let with_log = |reading: v2::Decl| {
            package(
                "veh.common",
                vec![
                    int_type("Level", "0", "100"),
                    reading,
                    struct_decl(
                        "Log",
                        vec![field(
                            "entries",
                            1,
                            array(
                                tuple(vec![
                                    ("at", named("Level")),
                                    ("reading", named("SensorReading")),
                                ]),
                                0,
                                8,
                            ),
                        )],
                    ),
                ],
            )
        };
        let report = diff(
            &with_log(reading_v1()),
            &with_log(reading_v2()),
            &["podbuf"],
        );
        assert_eq!(report.verdict, Verdict::Breaking, "{:?}", report.changes);
        let change = report
            .changes
            .iter()
            .find(|change| change.category == Category::PodbufInlineAppend)
            .expect("the use inside the tuple is found");
        assert_eq!(
            change.after.as_deref(),
            Some("nested inline in veh.common/Log/entries")
        );
    }

    /// A struct reached only through another declaration held inline is
    /// reported once, at the field that names it; the outer declaration's
    /// own fields are not entered.
    #[test]
    fn a_use_through_another_inline_declaration_is_named_once() {
        let with_frame = |reading: v2::Decl| {
            let mut package = inline_package(reading);
            package.decls.push(struct_decl(
                "Frame",
                vec![field("bounds", 1, named("SensorBounds"))],
            ));
            package
        };
        let report = diff(
            &with_frame(reading_v1()),
            &with_frame(reading_v2()),
            &["podbuf"],
        );
        let change = report
            .changes
            .iter()
            .find(|change| change.category == Category::PodbufInlineAppend)
            .expect("the append is reported");
        assert_eq!(
            change.after.as_deref(),
            Some(
                "nested inline in veh.common/SensorBounds/pair, \
                 veh.common/SensorBounds/range, veh.common/SensorBounds/window"
            )
        );
    }

    /// An arm appended to a union that a struct holds inline is not a podbuf
    /// break: the union's head is its tag and an arm descriptor, and the arms
    /// are tail blocks, so the head does not grow.
    #[test]
    fn an_arm_appended_to_an_inline_union_is_not_a_podbuf_break() {
        let arm = |name: &str, ordinal: u32| v2::UnionArm {
            name: name.to_string(),
            ordinal,
            type_ref: "Level".to_string(),
            doc: String::new(),
            links: Vec::new(),
            see: Vec::new(),
            since: Vec::new(),
        };
        let with_union = |arms: Vec<v2::UnionArm>| {
            package(
                "veh.common",
                vec![
                    int_type("Level", "0", "100"),
                    typl_decl(
                        "Choice",
                        v2::decl::Kind::UnionDef(v2::UnionDef {
                            arms,
                            reserved: Vec::new(),
                            is_result: false,
                        }),
                    ),
                    struct_decl("Holder", vec![field("choice", 1, named("Choice"))]),
                ],
            )
        };
        let report = diff(
            &with_union(vec![arm("low", 1)]),
            &with_union(vec![arm("low", 1), arm("high", 2)]),
            &["podbuf"],
        );
        assert_eq!(report.verdict, Verdict::Compatible, "{:?}", report.changes);
        assert!(
            report
                .changes
                .iter()
                .all(|change| change.category != Category::PodbufInlineAppend),
            "{:?}",
            report.changes
        );
    }

    /// A struct nested in the value of a map entry — inside a tuple there —
    /// sits at a fixed offset of the entry's head.
    #[test]
    fn a_struct_inside_a_tuple_map_value_is_an_inline_use() {
        let with_index = |reading: v2::Decl| {
            package(
                "veh.common",
                vec![
                    int_type("Level", "0", "100"),
                    string_type("Label"),
                    reading,
                    struct_decl(
                        "Index",
                        vec![field(
                            "by_label",
                            1,
                            map(
                                named("Label"),
                                tuple(vec![
                                    ("at", named("Level")),
                                    ("reading", named("SensorReading")),
                                ]),
                            ),
                        )],
                    ),
                ],
            )
        };
        let report = diff(
            &with_index(reading_v1()),
            &with_index(reading_v2()),
            &["podbuf"],
        );
        let change = report
            .changes
            .iter()
            .find(|change| change.category == Category::PodbufInlineAppend)
            .expect("the use inside the map value is found");
        assert_eq!(change.verdict, Verdict::Breaking);
        assert_eq!(
            change.after.as_deref(),
            Some("nested inline in veh.common/Index/by_label")
        );
    }

    /// An exact-length array of the struct as the element of a bounded array:
    /// the element may grow, the struct inside the inline array may not.
    #[test]
    fn a_struct_in_an_exact_array_element_of_a_bounded_array_is_an_inline_use() {
        let with_log = |reading: v2::Decl| {
            package(
                "veh.common",
                vec![
                    int_type("Level", "0", "100"),
                    reading,
                    struct_decl(
                        "Log",
                        vec![field(
                            "windows",
                            1,
                            array(array(named("SensorReading"), 2, 2), 0, 8),
                        )],
                    ),
                ],
            )
        };
        let report = diff(
            &with_log(reading_v1()),
            &with_log(reading_v2()),
            &["podbuf"],
        );
        let change = report
            .changes
            .iter()
            .find(|change| change.category == Category::PodbufInlineAppend)
            .expect("the use inside the inline array is found");
        assert_eq!(change.verdict, Verdict::Breaking);
        assert_eq!(
            change.after.as_deref(),
            Some("nested inline in veh.common/Log/windows")
        );
    }

    // ----------------------------------------------------------------------
    // Interaction-level heads: the induced argument struct, a reply, a fixed
    // payload.
    // ----------------------------------------------------------------------

    fn param(name: &str, ty: v2::FieldType) -> v2::Param {
        v2::Param {
            name: name.to_string(),
            r#type: Some(ty),
            doc: String::new(),
            links: Vec::new(),
            see: Vec::new(),
            since: Vec::new(),
        }
    }

    fn command(name: &str, ordinal: u32, params: Vec<v2::Param>) -> v2::Decl {
        super::interaction(
            name,
            ordinal,
            v2::decl::Kind::CommandDef(v2::CommandDef {
                params,
                contracts: Vec::new(),
                timing: None,
                family: v2::Family::Dispatch as i32,
                shape: v2::Shape::None as i32,
            }),
        )
    }

    fn query(name: &str, ordinal: u32, params: Vec<v2::Param>, reply: v2::FieldType) -> v2::Decl {
        super::interaction(
            name,
            ordinal,
            v2::decl::Kind::QueryDef(v2::QueryDef {
                params,
                return_type: Some(v2::ReturnType {
                    kind: Some(v2::return_type::Kind::Value(reply)),
                }),
                contracts: Vec::new(),
                timing: None,
                family: v2::Family::Dispatch as i32,
            }),
        )
    }

    fn fixed(name: &str, ordinal: u32, payload: v2::FieldType) -> v2::Decl {
        super::interaction(
            name,
            ordinal,
            v2::decl::Kind::FixedDef(v2::FixedDef {
                payload: Some(payload),
            }),
        )
    }

    /// `veh.common` with `SensorReading` as given, no struct use, and the
    /// interface `Ctl` holding `interactions`.
    fn interface_package(reading: v2::Decl, interactions: Vec<v2::Decl>) -> v2::Package {
        let mut package = package("veh.common", vec![int_type("Level", "0", "100"), reading]);
        package.interfaces = vec![super::interface("Ctl", interactions)];
        package
    }

    #[track_caller]
    fn assert_interaction_use(interactions: impl Fn() -> Vec<v2::Decl>, expected: &str) {
        let report = diff(
            &interface_package(reading_v1(), interactions()),
            &interface_package(reading_v2(), interactions()),
            &["podbuf"],
        );
        let change = report
            .changes
            .iter()
            .find(|change| change.category == Category::PodbufInlineAppend)
            .unwrap_or_else(|| panic!("the use is found: {:?}", report.changes));
        assert_eq!(change.verdict, Verdict::Breaking);
        assert_eq!(change.after.as_deref(), Some(expected));
    }

    #[track_caller]
    fn assert_no_interaction_use(interactions: impl Fn() -> Vec<v2::Decl>) {
        let report = diff(
            &interface_package(reading_v1(), interactions()),
            &interface_package(reading_v2(), interactions()),
            &["podbuf"],
        );
        assert_eq!(report.verdict, Verdict::Compatible, "{:?}", report.changes);
    }

    /// A call with several parameters sends the argument struct the lowering
    /// induces: each parameter is a member of that head, at a fixed offset.
    #[test]
    fn a_two_parameter_call_holds_the_struct_in_its_argument_struct() {
        assert_interaction_use(
            || {
                vec![command(
                    "set",
                    1,
                    vec![
                        param("a", named("SensorReading")),
                        param("b", named("Level")),
                    ],
                )]
            },
            "nested inline in veh.common/Ctl/set",
        );
    }

    /// A stream parameter is not part of the request, so a call with one
    /// named parameter beside it sends that named type as it is: the struct
    /// is the root, not a member of an induced head. A walk that read the
    /// request as the induced argument struct, which holds the named
    /// parameter alone, would find the struct inline in that one-member head.
    #[test]
    fn a_named_parameter_beside_a_stream_parameter_is_not_an_inline_use() {
        assert_no_interaction_use(|| {
            vec![command(
                "put",
                1,
                vec![
                    param("info", named("SensorReading")),
                    byte_stream_param("data"),
                ],
            )]
        });
    }

    /// The named request root beside a stream parameter is a declaration,
    /// and a declaration root is not entered: a struct that holds
    /// `SensorReading` inline is a use through its own field, and the call
    /// that sends it adds none. The named parameter is not the appended
    /// struct, so the request is read as a root of its own.
    #[test]
    fn a_named_parameter_beside_a_stream_parameter_is_a_root_that_is_not_entered() {
        let holder_package = |reading: v2::Decl| {
            let mut package = interface_package(
                reading,
                vec![command(
                    "put",
                    1,
                    vec![
                        param("info", named("SensorBounds")),
                        byte_stream_param("data"),
                    ],
                )],
            );
            package.decls.push(struct_decl(
                "SensorBounds",
                vec![field("range", 1, named("SensorReading"))],
            ));
            package
        };
        let report = diff(
            &holder_package(reading_v1()),
            &holder_package(reading_v2()),
            &["podbuf"],
        );
        let change = report
            .changes
            .iter()
            .find(|change| change.category == Category::PodbufInlineAppend)
            .unwrap_or_else(|| panic!("the use is found: {:?}", report.changes));
        assert_eq!(change.verdict, Verdict::Breaking);
        assert_eq!(
            change.after.as_deref(),
            Some("nested inline in veh.common/SensorBounds/range")
        );
    }

    /// A `<bytes>` stream parameter.
    fn byte_stream_param(name: &str) -> v2::Param {
        param(
            name,
            v2::FieldType {
                optional: false,
                kind: Some(v2::field_type::Kind::Stream(v2::StreamType {
                    element: Some(v2::stream_type::Element::Primitive(
                        v2::PrimitiveType::Bytes as i32,
                    )),
                })),
            },
        )
    }

    /// A stream parameter beside two named parameters leaves the two in the
    /// induced argument struct, so the struct is still held inline in it.
    #[test]
    fn a_stream_parameter_beside_two_named_parameters_keeps_the_argument_struct() {
        assert_interaction_use(
            || {
                vec![command(
                    "set",
                    1,
                    vec![
                        param(
                            "data",
                            v2::FieldType {
                                optional: false,
                                kind: Some(v2::field_type::Kind::Stream(v2::StreamType {
                                    element: Some(v2::stream_type::Element::Primitive(
                                        v2::PrimitiveType::Bytes as i32,
                                    )),
                                })),
                            },
                        ),
                        param("a", named("SensorReading")),
                        param("b", named("Level")),
                    ],
                )]
            },
            "nested inline in veh.common/Ctl/set",
        );
    }

    /// A tuple parameter is a tuple head inside the argument struct.
    #[test]
    fn a_tuple_parameter_holds_the_struct_inline() {
        assert_interaction_use(
            || {
                vec![command(
                    "set",
                    1,
                    vec![param(
                        "p",
                        tuple(vec![
                            ("reading", named("SensorReading")),
                            ("at", named("Level")),
                        ]),
                    )],
                )]
            },
            "nested inline in veh.common/Ctl/set",
        );
    }

    /// A fixed payload that is an exact-length array of the struct has no
    /// head: the encoder lays out a head for a declaration and for a named
    /// induced tuple only, so the struct inside such a root is not a use. The
    /// same holds for a reply of that shape.
    #[test]
    fn an_exact_array_root_has_no_head_and_is_not_a_use() {
        assert_no_interaction_use(|| {
            vec![
                fixed("window", 1, array(named("SensorReading"), 2, 2)),
                query(
                    "read",
                    2,
                    vec![param("at", named("Level"))],
                    array(named("SensorReading"), 2, 2),
                ),
            ]
        });
    }

    /// A tuple inside an exact-length array root is a named head, and the
    /// struct inside that tuple sits at a fixed offset of it.
    #[test]
    fn a_tuple_inside_an_exact_array_fixed_payload_holds_the_struct_inline() {
        assert_interaction_use(
            || {
                vec![fixed(
                    "window",
                    1,
                    array(
                        tuple(vec![
                            ("reading", named("SensorReading")),
                            ("at", named("Level")),
                        ]),
                        2,
                        2,
                    ),
                )]
            },
            "nested inline in veh.common/Ctl/window",
        );
    }

    /// A tuple reply is a head of its own with the struct at a fixed offset.
    #[test]
    fn a_tuple_reply_holds_the_struct_inline() {
        assert_interaction_use(
            || {
                vec![query(
                    "read",
                    1,
                    vec![param("at", named("Level"))],
                    tuple(vec![
                        ("reading", named("SensorReading")),
                        ("at", named("Level")),
                    ]),
                )]
            },
            "nested inline in veh.common/Ctl/read",
        );
    }

    /// A single named parameter is sent as it is, and a named reply is a root
    /// of its own: each may grow, so neither is a use.
    #[test]
    fn a_single_named_parameter_and_a_named_reply_are_roots_not_uses() {
        assert_no_interaction_use(|| {
            vec![
                command("set", 1, vec![param("reading", named("SensorReading"))]),
                query(
                    "read",
                    2,
                    vec![param("at", named("Level"))],
                    named("SensorReading"),
                ),
                fixed("last", 3, named("SensorReading")),
            ]
        });
    }

    /// `diff_refs_in` is `diff_refs_with` under no encoding.
    #[test]
    fn diff_refs_in_judges_under_no_encoding() {
        let old = inline_package(reading_v1());
        let new = inline_package(reading_v2());
        assert_eq!(
            crate::diff_refs_in(&[&old], &[&new], &[]),
            diff_refs_with(&[&old], &[&new], &[], &[])
        );
    }
}

mod podbuf_width {
    use ridl_ir::v2;

    use crate::{Category, Verdict, diff_refs_with, render_text};

    /// An open enum whose values are `0..count`, named `V<n>`. The width rule
    /// is tested over open declarations because an append to a strict one is
    /// `strict_enum_append`, which the rule does not read.
    fn enum_package(count: i64) -> v2::Package {
        let values = (0..count)
            .map(|value| v2::EnumValue {
                name: format!("V{value}"),
                value,
                ..Default::default()
            })
            .collect();
        with_decl(
            "Mode",
            v2::decl::Kind::EnumDef(v2::EnumDef {
                values,
                open: true,
                ..Default::default()
            }),
        )
    }

    /// A union with arms at ordinals `1..=count`, named `a<n>`, each a `Level`.
    fn union_package(count: u32) -> v2::Package {
        let arms = (1..=count)
            .map(|ordinal| v2::UnionArm {
                name: format!("a{ordinal}"),
                ordinal,
                type_ref: "Level".to_string(),
                ..Default::default()
            })
            .collect();
        let mut package = with_decl(
            "Outcome",
            v2::decl::Kind::UnionDef(v2::UnionDef {
                arms,
                ..Default::default()
            }),
        );
        package.decls.push(v2::Decl {
            name: "Level".to_string(),
            kind: Some(v2::decl::Kind::TypeDef(v2::TypeDef {
                backing: Some(v2::Backing {
                    kind: Some(v2::backing::Kind::Primitive(
                        v2::PrimitiveType::Integer as i32,
                    )),
                }),
                constraint: Some(v2::Constraint {
                    min: Some("0".to_string()),
                    max: Some("100".to_string()),
                    ..Default::default()
                }),
                declared_init: None,
                init: None,
                width: Some(v2::type_def::Width::IntWidth(v2::IntWidth::U8 as i32)),
            })),
            ..Default::default()
        });
        package
    }

    fn with_decl(name: &str, kind: v2::decl::Kind) -> v2::Package {
        v2::Package {
            name: "veh.cluster".to_string(),
            decls: vec![v2::Decl {
                name: name.to_string(),
                kind: Some(kind),
                ..Default::default()
            }],
            ..Default::default()
        }
    }

    fn width_change(report: &crate::DiffReport) -> Option<&crate::Change> {
        report
            .changes
            .iter()
            .find(|change| change.category == Category::PodbufWidthChange)
    }

    /// Value 256 appended to an enum of `0..=255` widens its podbuf integer
    /// from `u8` to `u16`: breaking under podbuf, compatible otherwise, and
    /// listed under the podbuf heading either way.
    #[test]
    fn an_appended_enum_value_that_widens_the_integer_is_a_podbuf_break() {
        let (old, new) = (enum_package(256), enum_package(257));
        let report = diff_refs_with(&[&old], &[&new], &[], &["podbuf"]);
        let change = width_change(&report).expect("the width change is reported");
        assert_eq!(change.verdict, Verdict::Breaking);
        assert_eq!(change.path, "veh.cluster/Mode");
        assert_eq!(change.before.as_deref(), Some("u8"));
        assert_eq!(change.after.as_deref(), Some("u16"));
        assert_eq!(report.verdict, Verdict::Breaking);

        let report = diff_refs_with(&[&old], &[&new], &[], &[]);
        assert_eq!(report.verdict, Verdict::Compatible);
        assert_eq!(
            width_change(&report).map(|change| change.verdict),
            Some(Verdict::Compatible)
        );
        assert!(
            render_text(&report).contains(
                "breaking under podbuf:\n  [compatible] podbuf_width_change veh.cluster/Mode: u8 -> u16"
            ),
            "{}",
            render_text(&report)
        );
    }

    /// Value 255 appended to an open enum of `0..=254` keeps the `u8`: no
    /// width line, and the append is compatible.
    #[test]
    fn an_appended_enum_value_that_keeps_the_width_draws_no_width_line() {
        let (old, new) = (enum_package(255), enum_package(256));
        let report = diff_refs_with(&[&old], &[&new], &[], &["podbuf"]);
        assert_eq!(width_change(&report), None);
        assert_eq!(report.verdict, Verdict::Compatible);
    }

    /// Arm 256 appended to a union of 255 arms widens the tag from `u8` to
    /// `u16`; arm 255 appended to 254 arms keeps it.
    #[test]
    fn an_appended_union_arm_past_ordinal_255_widens_the_tag() {
        let (old, new) = (union_package(255), union_package(256));
        let report = diff_refs_with(&[&old], &[&new], &[], &["podbuf"]);
        let change = width_change(&report).expect("the width change is reported");
        assert_eq!(change.verdict, Verdict::Breaking);
        assert_eq!(change.path, "veh.cluster/Outcome");
        assert_eq!(change.before.as_deref(), Some("u8"));
        assert_eq!(change.after.as_deref(), Some("u16"));
        assert_eq!(report.verdict, Verdict::Breaking);
        assert_eq!(
            diff_refs_with(&[&old], &[&new], &[], &[]).verdict,
            Verdict::Compatible
        );

        let (old, new) = (union_package(254), union_package(255));
        let report = diff_refs_with(&[&old], &[&new], &[], &["podbuf"]);
        assert_eq!(width_change(&report), None);
        assert_eq!(report.verdict, Verdict::Compatible);
    }

    /// Two values appended at once draw one line for the enum.
    #[test]
    fn several_appended_values_draw_one_line() {
        let (old, new) = (enum_package(255), enum_package(258));
        let report = diff_refs_with(&[&old], &[&new], &[], &["podbuf"]);
        assert_eq!(
            report
                .changes
                .iter()
                .filter(|change| change.category == Category::PodbufWidthChange)
                .count(),
            1
        );
    }

    fn strict_append(report: &crate::DiffReport) -> Vec<&crate::Change> {
        report
            .changes
            .iter()
            .filter(|change| change.category == Category::StrictEnumAppend)
            .collect()
    }

    /// The same package with every enum and enum set made strict.
    fn strict(mut package: v2::Package) -> v2::Package {
        for decl in &mut package.decls {
            match &mut decl.kind {
                Some(v2::decl::Kind::EnumDef(def)) => def.open = false,
                Some(v2::decl::Kind::EnumSetDef(def)) => def.open = false,
                _ => {}
            }
        }
        package
    }

    /// A value appended to a strict enum, with the integer kept, is breaking
    /// whatever the encodings, and listed plainly, not under the podbuf
    /// heading.
    #[test]
    fn an_appended_enum_value_is_a_strict_enum_break_for_every_encoding() {
        let (old, new) = (strict(enum_package(3)), strict(enum_package(4)));
        for encodings in [&[][..], &["podbuf"], &["flatbuffers", "proto3"]] {
            let report = diff_refs_with(&[&old], &[&new], &[], encodings);
            let changes = strict_append(&report);
            assert_eq!(changes.len(), 1);
            assert_eq!(changes[0].verdict, Verdict::Breaking);
            assert_eq!(changes[0].path, "veh.cluster/Mode");
            assert_eq!(changes[0].after.as_deref(), Some("V3"));
            assert_eq!(report.verdict, Verdict::Breaking);
            assert!(
                render_text(&report).contains("[breaking] strict_enum_append veh.cluster/Mode"),
                "{}",
                render_text(&report)
            );
            assert!(!render_text(&report).contains("breaking under podbuf"));
        }
    }

    /// An append that widens a strict enum's integer draws the strict line
    /// alone: the width rule reads only the appends that are compatible.
    #[test]
    fn a_strict_append_that_widens_the_integer_draws_no_width_line() {
        let (old, new) = (strict(enum_package(256)), strict(enum_package(257)));
        let report = diff_refs_with(&[&old], &[&new], &[], &["podbuf"]);
        assert_eq!(width_change(&report), None);
        assert_eq!(strict_append(&report).len(), 1);
        assert_eq!(report.verdict, Verdict::Breaking);
    }

    /// A value inserted at a free number is breaking under the generic rule
    /// (`decl_added`), so it draws no strict-enum line of its own.
    #[test]
    fn a_value_inserted_at_a_free_number_draws_no_strict_enum_line() {
        let package = |numbers: &[i64]| {
            let values = numbers
                .iter()
                .map(|&value| v2::EnumValue {
                    name: format!("V{value}"),
                    value,
                    ..Default::default()
                })
                .collect();
            with_decl(
                "Mode",
                v2::decl::Kind::EnumDef(v2::EnumDef {
                    values,
                    ..Default::default()
                }),
            )
        };
        let (old, new) = (package(&[0, 2]), package(&[0, 1, 2]));
        let report = diff_refs_with(&[&old], &[&new], &[], &["podbuf"]);
        assert_eq!(report.verdict, Verdict::Breaking);
        assert_eq!(strict_append(&report), Vec::<&crate::Change>::new());
    }

    /// An appended union arm is not an enum append.
    #[test]
    fn an_appended_union_arm_draws_no_strict_enum_line() {
        let (old, new) = (union_package(2), union_package(3));
        let report = diff_refs_with(&[&old], &[&new], &[], &["podbuf"]);
        assert_eq!(strict_append(&report), Vec::<&crate::Change>::new());
    }

    /// An enum set `Flags` with a flag `F<bit>` at each of `bits`, of the
    /// declared `width` (the checker infers it from the highest bit, typl
    /// §9.3; the podbuf layout reads the declared width).
    fn enum_set_with(bits: &[i64], width: v2::IntWidth) -> v2::Package {
        let bits = bits
            .iter()
            .map(|&bit| v2::EnumValue {
                name: format!("F{bit}"),
                value: bit,
                ..Default::default()
            })
            .collect();
        with_decl(
            "Flags",
            v2::decl::Kind::EnumSetDef(v2::EnumSetDef {
                bits,
                width: width as i32,
                open: true,
                ..Default::default()
            }),
        )
    }

    /// Bit 8 appended to `enumset {F0 = 0, F7 = 7}` widens the podbuf integer
    /// from `u8` to `u16`: the width line, breaking under podbuf, and no
    /// strict-enum line beside it.
    #[test]
    fn an_appended_enum_set_flag_that_widens_the_integer_is_a_podbuf_width_change() {
        let old = enum_set_with(&[0, 7], v2::IntWidth::U8);
        let new = enum_set_with(&[0, 7, 8], v2::IntWidth::U16);
        let report = diff_refs_with(&[&old], &[&new], &[], &["podbuf"]);
        assert_eq!(
            width_change(&report).map(|change| (
                change.path.as_str(),
                change.verdict,
                change.before.as_deref(),
                change.after.as_deref()
            )),
            Some((
                "veh.cluster/Flags",
                Verdict::Breaking,
                Some("u8"),
                Some("u16")
            )),
            "{}",
            render_text(&report)
        );
        assert_eq!(strict_append(&report), Vec::<&crate::Change>::new());
        assert_eq!(report.verdict, Verdict::Breaking);
        assert_eq!(
            width_change(&diff_refs_with(&[&old], &[&new], &[], &[])).map(|change| change.verdict),
            Some(Verdict::Compatible)
        );
    }

    /// Bit 7 appended to an open `enumset {F0 = 0, F3 = 3}` keeps the `u8`:
    /// no width line, and the append is compatible.
    #[test]
    fn an_appended_enum_set_flag_that_keeps_the_width_draws_no_width_line() {
        let old = enum_set_with(&[0, 3], v2::IntWidth::U8);
        let new = enum_set_with(&[0, 3, 7], v2::IntWidth::U8);
        let report = diff_refs_with(&[&old], &[&new], &[], &["podbuf"]);
        assert_eq!(width_change(&report), None);
        assert_eq!(strict_append(&report), Vec::<&crate::Change>::new());
        assert_eq!(report.verdict, Verdict::Compatible);
    }

    /// Bit 3 inserted into `enumset {F0 = 0, F7 = 7}` is breaking under the
    /// generic rule, as `decl_added`, so it draws no strict-enum line: that
    /// rule reads only compatible appends.
    #[test]
    fn a_flag_inserted_below_the_highest_bit_is_a_generic_break_with_no_strict_enum_line() {
        let old = enum_set_with(&[0, 7], v2::IntWidth::U8);
        let new = enum_set_with(&[0, 7, 3], v2::IntWidth::U8);
        let report = diff_refs_with(&[&old], &[&new], &[], &["podbuf"]);
        assert!(
            report
                .changes
                .iter()
                .any(|change| change.category == Category::DeclAdded
                    && change.verdict == Verdict::Breaking
                    && change.path == "veh.cluster/Flags/F3"),
            "{}",
            render_text(&report)
        );
        assert_eq!(strict_append(&report), Vec::<&crate::Change>::new());
        assert_eq!(report.verdict, Verdict::Breaking);
    }

    /// Value 65,536 appended to an enum of `0, 65535` widens its integer from
    /// `u16` to `u32`.
    #[test]
    fn an_appended_enum_value_past_65535_widens_u16_to_u32() {
        let (old, new) = (enum_of(&[0, 65_535]), enum_of(&[0, 65_535, 65_536]));
        let report = diff_refs_with(&[&old], &[&new], &[], &["podbuf"]);
        assert_eq!(
            width_change(&report).map(|change| (
                change.verdict,
                change.before.as_deref(),
                change.after.as_deref()
            )),
            Some((Verdict::Breaking, Some("u16"), Some("u32"))),
            "{}",
            render_text(&report)
        );
    }

    /// An enum of the values `numbers`, named `V<n>` (`Vm<n>` for a negative
    /// one).
    fn enum_of(numbers: &[i64]) -> v2::Package {
        let values = numbers
            .iter()
            .map(|&value| v2::EnumValue {
                name: if value < 0 {
                    format!("Vm{}", -value)
                } else {
                    format!("V{value}")
                },
                value,
                ..Default::default()
            })
            .collect();
        with_decl(
            "Mode",
            v2::decl::Kind::EnumDef(v2::EnumDef {
                values,
                open: true,
                ..Default::default()
            }),
        )
    }

    /// Value 128 appended to an enum of `-1, 0, 127` widens its signed integer
    /// from `i8` to `i16`.
    #[test]
    fn an_appended_enum_value_past_127_widens_a_signed_i8_to_i16() {
        let (old, new) = (enum_of(&[-1, 0, 127]), enum_of(&[-1, 0, 127, 128]));
        let report = diff_refs_with(&[&old], &[&new], &[], &["podbuf"]);
        assert_eq!(
            width_change(&report).map(|change| (
                change.verdict,
                change.before.as_deref(),
                change.after.as_deref()
            )),
            Some((Verdict::Breaking, Some("i8"), Some("i16"))),
            "{}",
            render_text(&report)
        );
    }

    /// The width line of `old` to `new` as `(verdict, before, after)`.
    fn width_of(
        old: &v2::Package,
        new: &v2::Package,
    ) -> Option<(Verdict, Option<String>, Option<String>)> {
        width_change(&diff_refs_with(&[old], &[new], &[], &["podbuf"]))
            .map(|change| (change.verdict, change.before.clone(), change.after.clone()))
    }

    fn width(before: &str, after: &str) -> Option<(Verdict, Option<String>, Option<String>)> {
        Some((
            Verdict::Breaking,
            Some(before.to_string()),
            Some(after.to_string()),
        ))
    }

    /// A negative value can be appended only to an enum with no value: in a
    /// non-empty enum it is below the highest value, an insert. `-1` gives
    /// an `i8`, and `-1` with `200` the narrowest signed integer that holds
    /// both, an `i16`.
    #[test]
    fn values_appended_to_an_empty_enum_give_the_narrowest_signed_integer() {
        assert_eq!(width_of(&enum_of(&[]), &enum_of(&[-1])), width("u8", "i8"));
        assert_eq!(
            width_of(&enum_of(&[]), &enum_of(&[-1, 200])),
            width("u8", "i16")
        );
    }

    /// Bit 32 appended to an enum set whose highest bit is 31 widens its
    /// integer from `u32` to `u64`.
    #[test]
    fn an_appended_enum_set_flag_at_bit_32_widens_u32_to_u64() {
        assert_eq!(
            width_of(
                &enum_set_with(&[0, 31], v2::IntWidth::U32),
                &enum_set_with(&[0, 31, 32], v2::IntWidth::U64)
            ),
            width("u32", "u64")
        );
    }

    /// A value inserted at a free number below the largest is breaking under
    /// the generic rule, so it draws no width line even when it changes the
    /// integer: -1 inserted into `0, 2` turns `u8` into `i8`, and the generic
    /// `decl_added` line is the only report of the value.
    #[test]
    fn a_breaking_insert_that_changes_the_integer_draws_no_width_line() {
        let (old, new) = (enum_of(&[0, 2]), enum_of(&[-1, 0, 2]));
        let report = diff_refs_with(&[&old], &[&new], &[], &["podbuf"]);
        assert!(
            report
                .changes
                .iter()
                .any(|change| change.category == Category::DeclAdded
                    && change.verdict == Verdict::Breaking),
            "{}",
            render_text(&report)
        );
        assert_eq!(width_change(&report), None, "{}", render_text(&report));
    }
}

mod flatbuffers_width {
    use ridl_ir::v2;

    use crate::{Category, Change, DiffReport, Verdict, diff_refs_with, render_text};

    fn package(name: &str, kind: v2::decl::Kind) -> v2::Package {
        v2::Package {
            name: "veh.cluster".to_string(),
            decls: vec![v2::Decl {
                name: name.to_string(),
                kind: Some(kind),
                ..Default::default()
            }],
            ..Default::default()
        }
    }

    fn values(count: i64) -> Vec<v2::EnumValue> {
        (0..count)
            .map(|value| v2::EnumValue {
                name: format!("V{value}"),
                value,
                ..Default::default()
            })
            .collect()
    }

    fn enum_set_of(highest_bit: i64, open: bool) -> v2::Package {
        let width = match highest_bit {
            0..=7 => v2::IntWidth::U8,
            8..=15 => v2::IntWidth::U16,
            16..=31 => v2::IntWidth::U32,
            _ => v2::IntWidth::U64,
        };
        package(
            "Flags",
            v2::decl::Kind::EnumSetDef(v2::EnumSetDef {
                bits: values(highest_bit + 1),
                width: width as i32,
                open,
                ..Default::default()
            }),
        )
    }

    fn enum_of(count: i64, open: bool) -> v2::Package {
        package(
            "Mode",
            v2::decl::Kind::EnumDef(v2::EnumDef {
                values: values(count),
                open,
                ..Default::default()
            }),
        )
    }

    fn of_category(report: &DiffReport, category: Category) -> Vec<&Change> {
        report
            .changes
            .iter()
            .filter(|change| change.category == category)
            .collect()
    }

    #[test]
    fn an_open_enum_set_flag_that_widens_the_scalar_is_a_flatbuffers_width_change() {
        for (highest_bit, before, after) in
            [(7, "u8", "u16"), (15, "u16", "u32"), (31, "u32", "u64")]
        {
            let (old, new) = (
                enum_set_of(highest_bit, true),
                enum_set_of(highest_bit + 1, true),
            );
            let report = diff_refs_with(&[&old], &[&new], &[], &["flatbuffers"]);
            let lines = of_category(&report, Category::FlatbuffersWidthChange);
            assert_eq!(lines.len(), 1, "{}", render_text(&report));
            assert_eq!(lines[0].path, "veh.cluster/Flags");
            assert_eq!(lines[0].verdict, Verdict::Breaking);
            assert_eq!(lines[0].before.as_deref(), Some(before));
            assert_eq!(lines[0].after.as_deref(), Some(after));
            assert_eq!(report.verdict, Verdict::Breaking);

            let report = diff_refs_with(&[&old], &[&new], &[], &[]);
            let lines = of_category(&report, Category::FlatbuffersWidthChange);
            assert_eq!(lines.len(), 1);
            assert_eq!(lines[0].verdict, Verdict::Compatible);
            assert_eq!(report.verdict, Verdict::Compatible);
            if highest_bit == 7 {
                assert!(render_text(&report).contains("breaking under flatbuffers:\n  [compatible] flatbuffers_width_change veh.cluster/Flags: u8 -> u16"), "{}", render_text(&report));
            }
            let report = diff_refs_with(&[&old], &[&new], &[], &["podbuf"]);
            let lines = of_category(&report, Category::FlatbuffersWidthChange);
            assert_eq!(lines.len(), 1);
            assert_eq!(lines[0].verdict, Verdict::Compatible);
        }
    }

    #[test]
    fn an_open_enum_set_flag_that_keeps_the_scalar_draws_no_flatbuffers_line() {
        for highest_bit in [6, 14, 30] {
            let (old, new) = (
                enum_set_of(highest_bit, true),
                enum_set_of(highest_bit + 1, true),
            );
            let report = diff_refs_with(&[&old], &[&new], &[], &["flatbuffers"]);
            assert!(
                of_category(&report, Category::FlatbuffersWidthChange).is_empty(),
                "{}",
                render_text(&report)
            );
            assert_eq!(report.verdict, Verdict::Compatible);
        }
    }

    #[test]
    fn an_open_enum_value_past_255_keeps_the_flatbuffers_int() {
        let (old, new) = (enum_of(256, true), enum_of(257, true));
        let report = diff_refs_with(&[&old], &[&new], &[], &["flatbuffers"]);
        assert!(
            of_category(&report, Category::FlatbuffersWidthChange).is_empty(),
            "{}",
            render_text(&report)
        );
        assert_eq!(report.verdict, Verdict::Compatible);
        let report = diff_refs_with(&[&old], &[&new], &[], &["flatbuffers", "podbuf"]);
        assert_eq!(of_category(&report, Category::PodbufWidthChange).len(), 1);
        assert!(of_category(&report, Category::FlatbuffersWidthChange).is_empty());
    }

    #[test]
    fn a_strict_enum_set_append_that_widens_is_a_strict_enum_append_only() {
        let (old, new) = (enum_set_of(7, false), enum_set_of(8, false));
        let report = diff_refs_with(&[&old], &[&new], &[], &["flatbuffers"]);
        assert_eq!(of_category(&report, Category::StrictEnumAppend).len(), 1);
        assert!(
            of_category(&report, Category::FlatbuffersWidthChange).is_empty(),
            "{}",
            render_text(&report)
        );
        assert_eq!(report.changes.len(), 1);
        assert_eq!(report.verdict, Verdict::Breaking);
    }

    #[test]
    fn the_flatbuffers_width_rule_reads_only_compatible_appends() {
        let (old, new) = (enum_set_of(7, false), enum_set_of(8, false));
        let mut pair = vec![Change {
            old_ordinal: None,
            old_was_tombstone: false,
            pattern_sides: (false, false),
            path: "veh.cluster/Flags/V8".to_string(),
            category: Category::DeclAdded,
            verdict: Verdict::Breaking,
            before: None,
            after: Some("8".to_string()),
        }];
        let changes = crate::walk::flatbuffers_width_changes(&pair, &old, &new);
        assert!(changes.is_empty(), "{changes:?}");

        pair[0].verdict = Verdict::Compatible;
        let changes = crate::walk::flatbuffers_width_changes(&pair, &old, &new);
        assert_eq!(changes.len(), 1, "{changes:?}");
        assert_eq!(changes[0].category, Category::FlatbuffersWidthChange);
    }

    #[test]
    fn both_width_rules_report_under_their_own_headings() {
        let (old, new) = (enum_set_of(7, true), enum_set_of(8, true));
        let report = diff_refs_with(&[&old], &[&new], &[], &["podbuf", "flatbuffers"]);
        for category in [
            Category::PodbufWidthChange,
            Category::FlatbuffersWidthChange,
        ] {
            let lines = of_category(&report, category);
            assert_eq!(lines.len(), 1);
            assert_eq!(lines[0].verdict, Verdict::Breaking);
        }
        assert_eq!(
            crate::heading(Category::FlatbuffersWidthChange),
            Some("breaking under flatbuffers")
        );
        let text = render_text(&report);
        assert!(
            text.find("breaking under podbuf:").unwrap()
                < text.find("breaking under flatbuffers:").unwrap(),
            "{text}"
        );
        assert_eq!(
            crate::heading(Category::PodbufWidthChange),
            Some("breaking under podbuf")
        );
    }
}

mod proto3_width {
    use ridl_ir::v2;

    use crate::{Category, Change, DiffReport, Verdict, diff_refs_with, render_text};

    fn package(name: &str, kind: v2::decl::Kind) -> v2::Package {
        v2::Package {
            name: "veh.cluster".to_string(),
            decls: vec![v2::Decl {
                name: name.to_string(),
                kind: Some(kind),
                ..Default::default()
            }],
            ..Default::default()
        }
    }

    fn values(count: i64) -> Vec<v2::EnumValue> {
        (0..count)
            .map(|value| v2::EnumValue {
                name: format!("V{value}"),
                value,
                ..Default::default()
            })
            .collect()
    }

    fn enum_set_of(highest_bit: i64, open: bool) -> v2::Package {
        let width = match highest_bit {
            0..=7 => v2::IntWidth::U8,
            8..=15 => v2::IntWidth::U16,
            16..=31 => v2::IntWidth::U32,
            _ => v2::IntWidth::U64,
        };
        package(
            "Flags",
            v2::decl::Kind::EnumSetDef(v2::EnumSetDef {
                bits: values(highest_bit + 1),
                width: width as i32,
                open,
                ..Default::default()
            }),
        )
    }

    fn enum_of(count: i64, open: bool) -> v2::Package {
        package(
            "Mode",
            v2::decl::Kind::EnumDef(v2::EnumDef {
                values: values(count),
                open,
                ..Default::default()
            }),
        )
    }

    fn of_category(report: &DiffReport, category: Category) -> Vec<&Change> {
        report
            .changes
            .iter()
            .filter(|change| change.category == category)
            .collect()
    }

    #[test]
    fn an_open_enum_set_flag_at_bit_32_is_a_proto3_width_change() {
        let (old, new) = (enum_set_of(31, true), enum_set_of(32, true));
        let report = diff_refs_with(&[&old], &[&new], &[], &["proto3"]);
        let lines = of_category(&report, Category::Proto3WidthChange);
        assert_eq!(lines.len(), 1, "{}", render_text(&report));
        assert_eq!(lines[0].path, "veh.cluster/Flags");
        assert_eq!(lines[0].verdict, Verdict::Breaking);
        assert_eq!(lines[0].before.as_deref(), Some("uint32"));
        assert_eq!(lines[0].after.as_deref(), Some("uint64"));
        assert_eq!(report.verdict, Verdict::Breaking);

        let report = diff_refs_with(&[&old], &[&new], &[], &[]);
        let lines = of_category(&report, Category::Proto3WidthChange);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].verdict, Verdict::Compatible);
        assert_eq!(report.verdict, Verdict::Compatible);
        assert!(render_text(&report).contains("breaking under proto3:\n  [compatible] proto3_width_change veh.cluster/Flags: uint32 -> uint64"), "{}", render_text(&report));
        let report = diff_refs_with(&[&old], &[&new], &[], &["flatbuffers"]);
        let lines = of_category(&report, Category::Proto3WidthChange);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].verdict, Verdict::Compatible);

        let (old, new) = (enum_set_of(7, true), enum_set_of(40, true));
        let report = diff_refs_with(&[&old], &[&new], &[], &["proto3"]);
        let lines = of_category(&report, Category::Proto3WidthChange);
        assert_eq!(lines.len(), 1, "{}", render_text(&report));
        assert_eq!(lines[0].before.as_deref(), Some("uint32"));
        assert_eq!(lines[0].after.as_deref(), Some("uint64"));
    }

    #[test]
    fn an_open_enum_set_flag_below_bit_32_draws_no_proto3_line() {
        for highest_bit in [7, 15, 30] {
            let (old, new) = (
                enum_set_of(highest_bit, true),
                enum_set_of(highest_bit + 1, true),
            );
            let report = diff_refs_with(&[&old], &[&new], &[], &["proto3"]);
            assert!(
                of_category(&report, Category::Proto3WidthChange).is_empty(),
                "{}",
                render_text(&report)
            );
            assert_eq!(report.verdict, Verdict::Compatible);
        }
    }

    #[test]
    fn an_open_enum_value_never_draws_a_proto3_line() {
        let (old, new) = (enum_of(256, true), enum_of(257, true));
        let report = diff_refs_with(&[&old], &[&new], &[], &["proto3"]);
        assert!(
            of_category(&report, Category::Proto3WidthChange).is_empty(),
            "{}",
            render_text(&report)
        );
        assert_eq!(report.verdict, Verdict::Compatible);
        let report = diff_refs_with(&[&old], &[&new], &[], &["proto3", "podbuf"]);
        assert_eq!(of_category(&report, Category::PodbufWidthChange).len(), 1);
        assert!(of_category(&report, Category::Proto3WidthChange).is_empty());
    }

    #[test]
    fn a_strict_enum_set_append_at_bit_32_is_a_strict_enum_append_only() {
        let (old, new) = (enum_set_of(31, false), enum_set_of(32, false));
        let report = diff_refs_with(&[&old], &[&new], &[], &["proto3"]);
        assert_eq!(of_category(&report, Category::StrictEnumAppend).len(), 1);
        assert!(
            of_category(&report, Category::Proto3WidthChange).is_empty(),
            "{}",
            render_text(&report)
        );
        assert_eq!(report.changes.len(), 1);
        assert_eq!(report.verdict, Verdict::Breaking);
    }

    #[test]
    fn the_proto3_width_rule_reads_only_compatible_appends() {
        let (old, new) = (enum_set_of(31, false), enum_set_of(32, false));
        let mut pair = vec![Change {
            old_ordinal: None,
            old_was_tombstone: false,
            pattern_sides: (false, false),
            path: "veh.cluster/Flags/V32".to_string(),
            category: Category::DeclAdded,
            verdict: Verdict::Breaking,
            before: None,
            after: Some("32".to_string()),
        }];
        let changes = crate::walk::proto3_width_changes(&pair, &old, &new);
        assert!(changes.is_empty(), "{changes:?}");
        pair[0].verdict = Verdict::Compatible;
        let changes = crate::walk::proto3_width_changes(&pair, &old, &new);
        assert_eq!(changes.len(), 1, "{changes:?}");
        assert_eq!(changes[0].category, Category::Proto3WidthChange);
    }

    #[test]
    fn all_three_width_rules_report_under_their_own_headings() {
        let (old, new) = (enum_set_of(31, true), enum_set_of(32, true));
        let report = diff_refs_with(&[&old], &[&new], &[], &["podbuf", "flatbuffers", "proto3"]);
        for category in [
            Category::PodbufWidthChange,
            Category::FlatbuffersWidthChange,
            Category::Proto3WidthChange,
        ] {
            let lines = of_category(&report, category);
            assert_eq!(lines.len(), 1);
            assert_eq!(lines[0].verdict, Verdict::Breaking);
        }
        assert_eq!(
            crate::heading(Category::Proto3WidthChange),
            Some("breaking under proto3")
        );
        let text = render_text(&report);
        assert!(
            text.find("breaking under flatbuffers:").unwrap()
                < text.find("breaking under proto3:").unwrap(),
            "{text}"
        );
    }
}

mod enum_open {
    use ridl_ir::v2;

    use crate::{
        Category, Change, DiffReport, Verdict, diff_packages, diff_refs_with, explain, render_text,
    };

    fn values(count: i64) -> Vec<v2::EnumValue> {
        (0..count)
            .map(|value| v2::EnumValue {
                name: format!("V{value}"),
                value,
                ..Default::default()
            })
            .collect()
    }

    fn package(kind: v2::decl::Kind) -> v2::Package {
        v2::Package {
            name: "veh.cluster".to_string(),
            decls: vec![v2::Decl {
                name: "Mode".to_string(),
                kind: Some(kind),
                ..Default::default()
            }],
            ..Default::default()
        }
    }

    fn enum_of(count: i64, open: bool) -> v2::Package {
        package(v2::decl::Kind::EnumDef(v2::EnumDef {
            values: values(count),
            open,
            ..Default::default()
        }))
    }

    /// An enum set of the flags `0..count`, of the narrowest declared width
    /// that holds the highest one, as the checker infers it.
    fn enum_set_of(count: i64, open: bool) -> v2::Package {
        let width = match count {
            0..=8 => v2::IntWidth::U8,
            9..=16 => v2::IntWidth::U16,
            17..=32 => v2::IntWidth::U32,
            _ => v2::IntWidth::U64,
        };
        package(v2::decl::Kind::EnumSetDef(v2::EnumSetDef {
            bits: values(count),
            width: width as i32,
            open,
            ..Default::default()
        }))
    }

    /// A builder of a package holding `Mode`, from a member count and `open`.
    type Build = fn(i64, bool) -> v2::Package;

    /// Both shapes of declaration, as `(label, builder)`.
    fn shapes() -> [(&'static str, Build); 2] {
        [("enum", enum_of), ("enum set", enum_set_of)]
    }

    fn of_category(report: &DiffReport, category: Category) -> Vec<&Change> {
        report
            .changes
            .iter()
            .filter(|change| change.category == category)
            .collect()
    }

    #[test]
    fn an_append_to_a_strict_declaration_is_breaking_without_an_encoding() {
        for (label, build) in shapes() {
            let (old, new) = (build(3, false), build(4, false));
            for encodings in [&[][..], &["flatbuffers"], &["proto3"], &["podbuf"]] {
                let report = diff_refs_with(&[&old], &[&new], &[], encodings);
                let lines = of_category(&report, Category::StrictEnumAppend);
                assert_eq!(
                    lines.len(),
                    1,
                    "{label} {encodings:?}: {}",
                    render_text(&report)
                );
                assert_eq!(lines[0].verdict, Verdict::Breaking);
                assert_eq!(lines[0].path, "veh.cluster/Mode");
                assert_eq!(lines[0].after.as_deref(), Some("V3"));
                assert_eq!(report.verdict, Verdict::Breaking, "{label} {encodings:?}");
                assert!(
                    of_category(&report, Category::DeclAdded).is_empty(),
                    "{label}: the append draws no decl_added line: {}",
                    render_text(&report)
                );
            }
        }
    }

    /// The pair-only entry point folds a strict append as the set entry
    /// points do: one `strict_enum_append` line, breaking, and no
    /// `decl_added` line per member.
    #[test]
    fn diff_packages_folds_a_strict_append_into_one_breaking_line() {
        for (label, build) in shapes() {
            let report = diff_packages(&build(3, false), &build(5, false));
            let lines = of_category(&report, Category::StrictEnumAppend);
            assert_eq!(lines.len(), 1, "{label}: {}", render_text(&report));
            assert_eq!(lines[0].verdict, Verdict::Breaking, "{label}");
            assert_eq!(lines[0].after.as_deref(), Some("V3, V4"), "{label}");
            assert_eq!(report.verdict, Verdict::Breaking, "{label}");
            assert!(
                of_category(&report, Category::DeclAdded).is_empty(),
                "{label}: {}",
                render_text(&report)
            );
        }
    }

    #[test]
    fn diff_packages_judges_an_open_append_compatible() {
        for (label, build) in shapes() {
            let report = diff_packages(&build(3, true), &build(5, true));
            assert_eq!(
                report.verdict,
                Verdict::Compatible,
                "{label}: {}",
                render_text(&report)
            );
            assert!(of_category(&report, Category::StrictEnumAppend).is_empty());
        }
    }

    /// The rule applies to an `internal` declaration as to a public one.
    #[test]
    fn an_append_to_an_internal_strict_enum_is_a_breaking_strict_append() {
        for (label, build) in shapes() {
            let internal = |mut package: v2::Package| {
                package.decls[0].visibility = v2::Visibility::Internal as i32;
                package
            };
            let (old, new) = (internal(build(3, false)), internal(build(4, false)));
            let report = diff_refs_with(&[&old], &[&new], &[], &[]);
            let lines = of_category(&report, Category::StrictEnumAppend);
            assert_eq!(lines.len(), 1, "{label}: {}", render_text(&report));
            assert_eq!(lines[0].verdict, Verdict::Breaking, "{label}");
            assert_eq!(report.verdict, Verdict::Breaking, "{label}");
        }
    }

    #[test]
    fn several_appended_members_draw_one_line_naming_them() {
        for (label, build) in shapes() {
            let (old, new) = (build(3, false), build(5, false));
            let report = diff_refs_with(&[&old], &[&new], &[], &[]);
            let lines = of_category(&report, Category::StrictEnumAppend);
            assert_eq!(lines.len(), 1, "{label}");
            assert_eq!(lines[0].after.as_deref(), Some("V3, V4"), "{label}");
        }
    }

    #[test]
    fn an_append_to_an_open_declaration_is_compatible() {
        for (label, build) in shapes() {
            let (old, new) = (build(3, true), build(4, true));
            for encodings in [&[][..], &["flatbuffers"], &["proto3"], &["podbuf"]] {
                let report = diff_refs_with(&[&old], &[&new], &[], encodings);
                assert_eq!(
                    report.verdict,
                    Verdict::Compatible,
                    "{label} {encodings:?}: {}",
                    render_text(&report)
                );
                assert!(of_category(&report, Category::StrictEnumAppend).is_empty());
            }
        }
    }

    #[test]
    fn a_strict_append_is_no_longer_reported_as_the_podbuf_category() {
        for (_, build) in shapes() {
            let (old, new) = (build(3, false), build(4, false));
            let report = diff_refs_with(&[&old], &[&new], &[], &["podbuf"]);
            assert!(of_category(&report, Category::PodbufStrictEnumAppend).is_empty());
        }
    }

    #[test]
    fn opening_is_compatible_and_closing_is_breaking() {
        for (label, build) in shapes() {
            let report = diff_refs_with(&[&build(3, false)], &[&build(3, true)], &[], &[]);
            let lines = of_category(&report, Category::EnumOpened);
            assert_eq!(lines.len(), 1, "{label}: {}", render_text(&report));
            assert_eq!(lines[0].path, "veh.cluster/Mode");
            assert_eq!(lines[0].verdict, Verdict::Compatible);
            assert_eq!(report.verdict, Verdict::Compatible, "{label}");
            assert_eq!(report.changes.len(), 1, "{label}: {}", render_text(&report));

            let report = diff_refs_with(&[&build(3, true)], &[&build(3, false)], &[], &[]);
            let lines = of_category(&report, Category::EnumClosed);
            assert_eq!(lines.len(), 1, "{label}: {}", render_text(&report));
            assert_eq!(lines[0].verdict, Verdict::Breaking);
            assert_eq!(report.verdict, Verdict::Breaking, "{label}");
            assert_eq!(report.changes.len(), 1, "{label}: {}", render_text(&report));
        }
    }

    /// The counts widen the integer of the declaration, so that a width line
    /// beside the strict append would show.
    #[test]
    fn opening_with_an_append_is_a_breaking_strict_append() {
        for ((label, build), count) in shapes().into_iter().zip([256, 8]) {
            for encodings in [&[][..], &["flatbuffers"], &["proto3"], &["podbuf"]] {
                let (old, new) = (build(count, false), build(count + 1, true));
                let report = diff_refs_with(&[&old], &[&new], &[], encodings);
                let lines: Vec<_> = report
                    .changes
                    .iter()
                    .map(|change| (change.category, change.path.as_str(), change.verdict))
                    .collect();
                assert_eq!(
                    lines,
                    vec![
                        (
                            Category::EnumOpened,
                            "veh.cluster/Mode",
                            Verdict::Compatible
                        ),
                        (
                            Category::StrictEnumAppend,
                            "veh.cluster/Mode",
                            Verdict::Breaking
                        ),
                    ],
                    "{label} {encodings:?}"
                );
                assert_eq!(report.verdict, Verdict::Breaking);
            }
        }
    }

    #[test]
    fn closing_with_an_append_is_breaking() {
        for (label, build) in shapes() {
            let report = diff_refs_with(&[&build(3, true)], &[&build(4, false)], &[], &[]);
            assert_eq!(
                of_category(&report, Category::EnumClosed).len(),
                1,
                "{label}"
            );
            assert_eq!(
                of_category(&report, Category::StrictEnumAppend).len(),
                1,
                "{label}"
            );
            assert_eq!(report.verdict, Verdict::Breaking);
        }
    }

    #[test]
    fn an_unchanged_declaration_reports_nothing() {
        for (_, build) in shapes() {
            for open in [false, true] {
                let report = diff_refs_with(&[&build(3, open)], &[&build(3, open)], &[], &[]);
                assert_eq!(report.verdict, Verdict::Identical);
            }
        }
    }

    #[test]
    fn the_strict_append_explanation_names_the_open_keyword() {
        assert!(explain(Category::StrictEnumAppend).contains("open enum"));
        assert!(explain(Category::StrictEnumAppend).contains("breaking"));
    }

    /// A package holding `Mode` as an enum of the given `(name, number)`
    /// values.
    fn enum_with(open: bool, numbered: &[(&str, i64)]) -> v2::Package {
        package(v2::decl::Kind::EnumDef(v2::EnumDef {
            values: numbered
                .iter()
                .map(|(name, value)| v2::EnumValue {
                    name: (*name).to_string(),
                    value: *value,
                    ..Default::default()
                })
                .collect(),
            open,
            ..Default::default()
        }))
    }

    fn added(path: &str) -> Change {
        Change {
            old_ordinal: None,
            old_was_tombstone: false,
            pattern_sides: (false, false),
            path: path.to_string(),
            category: Category::DeclAdded,
            verdict: Verdict::Compatible,
            before: None,
            after: None,
        }
    }

    /// The folded line takes the place of the first replaced line, so the
    /// lines around it keep their order.
    #[test]
    fn the_folded_line_sits_at_the_position_of_the_first_replaced_line() {
        let (old, new) = (enum_of(3, false), enum_of(5, false));
        let pair = vec![
            added("veh.cluster/Before"),
            added("veh.cluster/Mode/V3"),
            added("veh.cluster/Between"),
            added("veh.cluster/Mode/V4"),
            added("veh.cluster/After"),
        ];
        let folded = crate::walk::fold_strict_enum_appends(pair, &old, &new);
        let shape: Vec<(&str, Category)> = folded
            .iter()
            .map(|change| (change.path.as_str(), change.category))
            .collect();
        assert_eq!(
            shape,
            vec![
                ("veh.cluster/Before", Category::DeclAdded),
                ("veh.cluster/Mode", Category::StrictEnumAppend),
                ("veh.cluster/Between", Category::DeclAdded),
                ("veh.cluster/After", Category::DeclAdded),
            ]
        );
        assert_eq!(folded[1].after.as_deref(), Some("V3, V4"));
    }

    /// A value inserted below the highest number is not an append, so the
    /// strict rule does not fold it and it stays a breaking `decl_added`.
    #[test]
    fn a_strict_insert_below_the_highest_number_stays_decl_added() {
        let old = enum_with(false, &[("A", 0), ("C", 2)]);
        let new = enum_with(false, &[("A", 0), ("B", 1), ("C", 2)]);
        let report = diff_refs_with(&[&old], &[&new], &[], &[]);
        assert!(
            of_category(&report, Category::StrictEnumAppend).is_empty(),
            "{}",
            render_text(&report)
        );
        let lines = of_category(&report, Category::DeclAdded);
        assert_eq!(lines.len(), 1, "{}", render_text(&report));
        assert_eq!(lines[0].verdict, Verdict::Breaking);
    }

    /// An append of a negative value to an open enum that held none changes
    /// the signedness of the podbuf integer, so it draws a width change under
    /// podbuf even though the width of the integer stays the same.
    #[test]
    fn an_open_append_of_a_negative_value_is_a_podbuf_width_change() {
        let old = enum_with(true, &[]);
        let new = enum_with(true, &[("Below", -1)]);
        let report = diff_refs_with(&[&old], &[&new], &[], &["podbuf"]);
        let lines = of_category(&report, Category::PodbufWidthChange);
        assert_eq!(lines.len(), 1, "{}", render_text(&report));
        assert_eq!(lines[0].verdict, Verdict::Breaking);
        let report = diff_refs_with(&[&old], &[&new], &[], &[]);
        assert_eq!(report.verdict, Verdict::Compatible);
    }

    /// An append to an open enum or enum set that still fits the podbuf
    /// integer is compatible under podbuf, up to the last value of the width:
    /// the enum goes from 255 to 256 values (0..=255, still `u8`) and the
    /// enum set from 7 to 8 bits (0..=7, still `u8`). The report holds no
    /// `podbuf_width_change` line and no `strict_enum_append` line.
    #[test]
    fn an_open_append_that_fits_the_podbuf_width_is_compatible() {
        for (label, build) in shapes() {
            let (old, new) = if label == "enum" {
                (build(255, true), build(256, true))
            } else {
                (build(7, true), build(8, true))
            };
            let report = diff_refs_with(&[&old], &[&new], &[], &["podbuf"]);
            assert_eq!(
                report.verdict,
                Verdict::Compatible,
                "{label}: {}",
                render_text(&report)
            );
            assert!(
                of_category(&report, Category::PodbufWidthChange).is_empty(),
                "{label}: {}",
                render_text(&report)
            );
            assert!(
                of_category(&report, Category::StrictEnumAppend).is_empty(),
                "{label}: {}",
                render_text(&report)
            );
        }
    }

    /// An append to an open enum or enum set that widens the podbuf integer
    /// is a width change under podbuf, and breaking there: a reader built
    /// from the old declaration reads the field at the old width. Without
    /// podbuf the same append is compatible.
    #[test]
    fn an_append_to_an_open_enum_that_widens_the_integer_is_a_podbuf_width_change() {
        for (label, build) in shapes() {
            let (old, new) = if label == "enum" {
                (build(256, true), build(257, true))
            } else {
                (build(8, true), build(9, true))
            };
            let report = diff_refs_with(&[&old], &[&new], &[], &["podbuf"]);
            let lines = of_category(&report, Category::PodbufWidthChange);
            assert_eq!(lines.len(), 1, "{label}: {}", render_text(&report));
            assert_eq!(lines[0].verdict, Verdict::Breaking);
            assert_eq!(report.verdict, Verdict::Breaking);
            let report = diff_refs_with(&[&old], &[&new], &[], &[]);
            assert_eq!(report.verdict, Verdict::Compatible, "{label}");
        }
    }
}

/// Pins what `ridl diff` reports today for a reply that changes from a type
/// to a stream of that type. It records the current behaviour and does not
/// state a rule, so a later change to the classification shows up here.
#[test]
fn a_reply_changed_from_a_type_to_a_stream_of_it_keeps_its_current_category() {
    let query = |reply: v2::FieldType| {
        interaction(
            "latest",
            1,
            v2::decl::Kind::QueryDef(v2::QueryDef {
                return_type: Some(v2::ReturnType {
                    kind: Some(v2::return_type::Kind::Value(reply)),
                }),
                ..Default::default()
            }),
        )
    };
    let plain = v2::FieldType {
        optional: false,
        kind: Some(v2::field_type::Kind::Named("FaultEvent".to_string())),
    };
    let streamed = v2::FieldType {
        optional: false,
        kind: Some(v2::field_type::Kind::Stream(v2::StreamType {
            element: Some(v2::stream_type::Element::Named("FaultEvent".to_string())),
        })),
    };
    let old = pkg("veh.cluster", interface("Faults", vec![query(plain)]));
    let new = pkg("veh.cluster", interface("Faults", vec![query(streamed)]));

    let report = diff_packages(&old, &new);
    assert_eq!(report.changes.len(), 1, "{:?}", report.changes);
    assert_eq!(report.changes[0].category, Category::ReturnChanged);
    assert_eq!(report.changes[0].verdict, Verdict::Breaking);
}

#[test]
fn decl_removed_explains_the_gone_unit_publication_override() {
    let explanation = crate::explain(crate::Category::DeclRemoved);
    assert!(explanation.contains("removed unit"), "{explanation}");
    assert!(
        explanation.contains("packages are gone from the new set"),
        "{explanation}"
    );
    assert!(
        explanation.contains("ridl baseline CURRENT_SOURCE --reset-history --out BASELINE"),
        "{explanation}"
    );
    assert!(explanation.contains("RIDL-412"), "{explanation}");
}

/// The old ordinal and the tombstone flag are filled for each change the
/// interaction walk emits about a slot the old snapshot had.
#[test]
fn old_slot_changes_carry_the_old_ordinal_and_tombstone_flag() {
    let old = pkg(
        "veh.cluster",
        interface(
            "I",
            vec![
                signal("gone", 3, "T"),
                reserved("dropped", 5),
                reserved("again", 7),
            ],
        ),
    );
    let new = pkg("veh.cluster", interface("I", vec![signal("again", 8, "T")]));
    let report = diff_sets(&[old], &[new]);
    let slot = |path: &str, category: Category| {
        let change = report
            .changes
            .iter()
            .find(|change| change.path == path && change.category == category)
            .unwrap_or_else(|| panic!("no {category:?} at {path}: {:?}", report.changes));
        (change.old_ordinal, change.old_was_tombstone)
    };

    assert_eq!(
        slot("veh.cluster/I/gone", Category::InteractionRemoved),
        (Some(3), false)
    );
    assert_eq!(
        slot("veh.cluster/I/dropped", Category::InteractionRemoved),
        (Some(5), true)
    );
    assert_eq!(
        slot("veh.cluster/I/again", Category::ReservedNameRedeclared),
        (Some(7), true)
    );
}

// --------------------------------------------------------------------------
// Nested interface members: instance numbers (ADR-0037).
// --------------------------------------------------------------------------

/// A nested member of `interface_ref` holding one instance per `(number,
/// provisional)` pair: the named form when `count` is `None`.
fn nested_member(
    name: &str,
    ordinal: u32,
    count: Option<u32>,
    instances: &[(u32, bool)],
) -> v2::Decl {
    interaction(
        name,
        ordinal,
        v2::decl::Kind::NestedMember(v2::NestedMember {
            interface_ref: "app.Widget".to_string(),
            count,
            instances: instances
                .iter()
                .map(|&(number, provisional)| v2::NestedInstance {
                    number,
                    provisional,
                })
                .collect(),
        }),
    )
}

/// A package `app` holding a frozen `Widget` and a frozen `Screen` whose
/// body is `members`.
fn screen_package(members: Vec<v2::Decl>) -> v2::Package {
    v2::Package {
        name: "app".to_string(),
        decls: Vec::new(),
        interfaces: vec![
            frozen("Screen", 2, members),
            frozen("Widget", 1, door_opened("DoorState")),
        ],
        services: Vec::new(),
        retired: Vec::new(),
        unit: String::new(),
    }
}

fn change_categories(report: &crate::DiffReport) -> Vec<Category> {
    report
        .changes
        .iter()
        .map(|change| change.category)
        .collect()
}

/// An instance number that `ridl lock` froze in place is compatible, as a
/// frozen interface number is.
#[test]
fn an_instance_number_frozen_in_place_is_interface_frozen() {
    let old = screen_package(vec![nested_member("slot0", 1, None, &[(7, true)])]);
    let new = screen_package(vec![nested_member("slot0", 1, None, &[(7, false)])]);
    let report = diff_packages(&old, &new);
    assert_eq!(change_categories(&report), vec![Category::InterfaceFrozen]);
    assert_eq!(report.changes[0].path, "app/Screen/slot0");
    assert_eq!(report.changes[0].before.as_deref(), Some("7 (provisional)"));
    assert_eq!(report.changes[0].after.as_deref(), Some("7"));
    assert_eq!(report.verdict, Verdict::Compatible);
}

/// A frozen number that differs at one path moves the routing key.
#[test]
fn an_instance_number_changed_at_one_path_is_breaking() {
    let old = screen_package(vec![nested_member(
        "slots",
        1,
        Some(2),
        &[(7, false), (8, false)],
    )]);
    let new = screen_package(vec![nested_member(
        "slots",
        1,
        Some(2),
        &[(7, false), (12, false)],
    )]);
    let report = diff_packages(&old, &new);
    assert_eq!(
        change_categories(&report),
        vec![Category::InterfaceNumberChanged]
    );
    assert_eq!(report.verdict, Verdict::Breaking);
}

/// The path of an instance change names the package, the shape, the member
/// and, for the indexed form, the index.
#[test]
fn an_instance_change_path_names_the_member_and_index() {
    let old = screen_package(vec![nested_member(
        "slots",
        1,
        Some(2),
        &[(7, false), (8, false)],
    )]);
    let new = screen_package(vec![nested_member(
        "slots",
        1,
        Some(2),
        &[(7, false), (12, false)],
    )]);
    let report = diff_packages(&old, &new);
    assert_eq!(report.changes[0].path, "app/Screen/slots.1");
    assert_eq!(report.changes[0].before.as_deref(), Some("8"));
    assert_eq!(report.changes[0].after.as_deref(), Some("12"));
}

/// Equal instances report nothing.
#[test]
fn an_unchanged_nested_member_reports_nothing() {
    let old = screen_package(vec![nested_member("slot0", 1, None, &[(7, false)])]);
    let new = screen_package(vec![nested_member("slot0", 1, None, &[(7, false)])]);
    let report = diff_packages(&old, &new);
    assert!(report.changes.is_empty(), "{:?}", report.changes);
}

/// A number 0 on either side was never allocated and is not compared.
#[test]
fn an_instance_number_zero_is_not_compared() {
    let old = screen_package(vec![nested_member("slot0", 1, None, &[(0, false)])]);
    let new = screen_package(vec![nested_member("slot0", 1, None, &[(7, false)])]);
    let report = diff_packages(&old, &new);
    assert!(report.changes.is_empty(), "{:?}", report.changes);
}

/// Instances pair by path first and then by frozen number, so a member
/// renamed with its numbers kept pairs its instances at the new path.
#[test]
fn instance_matching_pairs_by_path_then_by_frozen_number() {
    use crate::walk::InstanceMatching;

    let old = screen_package(vec![
        nested_member("keep", 1, None, &[(7, false)]),
        nested_member("before", 2, None, &[(8, false)]),
    ]);
    let new = screen_package(vec![
        nested_member("keep", 1, None, &[(9, false)]),
        nested_member("after", 2, None, &[(8, false)]),
    ]);
    let matching = InstanceMatching::new(&[&old], &[&new]);
    // Same path, different number: the path wins.
    let (_, kept) = matching.pair("app", "Screen.keep").expect("paired by path");
    assert_eq!(kept.instance.number, 9);
    // New path, same frozen number: the number pairs it.
    let (_, moved) = matching
        .pair("app", "Screen.before")
        .expect("paired by number");
    assert_eq!(moved.member.name, "after");
    assert!(matching.pair("app", "Screen.absent").is_none());
}

/// A number the new side retires in the unit is a sanctioned removal.
#[test]
fn instance_matching_reports_the_retired_numbers_of_a_unit() {
    use crate::walk::InstanceMatching;

    let old = screen_package(vec![nested_member("slot0", 1, None, &[(7, false)])]);
    let mut new = screen_package(vec![]);
    new.retired.push(v2::RetiredInterface {
        number: 7,
        ..Default::default()
    });
    let matching = InstanceMatching::new(&[&old], &[&new]);
    assert!(matching.retires("app", 7));
    assert!(!matching.retires("app", 8));
    assert!(!matching.retires("other", 7));
}

// --------------------------------------------------------------------------
// Nested interface members: the verdicts of ADR-0037.
// --------------------------------------------------------------------------

/// A nested member of `target`, as [`nested_member`] builds one of
/// `app.Widget`.
fn nested_to(
    name: &str,
    ordinal: u32,
    count: Option<u32>,
    target: &str,
    instances: &[(u32, bool)],
) -> v2::Decl {
    let mut decl = nested_member(name, ordinal, count, instances);
    if let Some(v2::decl::Kind::NestedMember(nested)) = decl.kind.as_mut() {
        nested.interface_ref = target.to_string();
    }
    decl
}

/// `count` frozen instances numbered from `first`.
fn frozen_run(first: u32, count: u32) -> Vec<(u32, bool)> {
    (first..first + count)
        .map(|number| (number, false))
        .collect()
}

/// The package `app` holding `interfaces`.
fn app_package(interfaces: Vec<v2::Interface>) -> v2::Package {
    v2::Package {
        name: "app".to_string(),
        decls: Vec::new(),
        interfaces,
        services: Vec::new(),
        retired: Vec::new(),
        unit: String::new(),
    }
}

/// The category and verdict of every change, in report order.
fn rows(report: &crate::DiffReport) -> Vec<(Category, Verdict)> {
    report
        .changes
        .iter()
        .map(|change| (change.category, change.verdict))
        .collect()
}

fn retire(package: &mut v2::Package, numbers: &[u32]) {
    for &number in numbers {
        package.retired.push(v2::RetiredInterface {
            number,
            ..Default::default()
        });
    }
}

#[test]
fn count_raised_is_compatible() {
    let old = screen_package(vec![nested_member("slots", 1, Some(5), &frozen_run(10, 5))]);
    let new = screen_package(vec![nested_member("slots", 1, Some(6), &frozen_run(10, 6))]);
    let report = diff_packages(&old, &new);
    assert_eq!(
        rows(&report),
        vec![(Category::NestedCountRaised, Verdict::Compatible)]
    );
    assert_eq!(report.changes[0].path, "app/Screen/slots");
    assert_eq!(report.changes[0].before.as_deref(), Some("5"));
    assert_eq!(report.changes[0].after.as_deref(), Some("6"));
}

#[test]
fn count_lowered_with_indexes_retired_is_compatible() {
    let old = screen_package(vec![nested_member("slots", 1, Some(5), &frozen_run(10, 5))]);
    let mut new = screen_package(vec![nested_member("slots", 1, Some(3), &frozen_run(10, 3))]);
    retire(&mut new, &[13, 14]);
    let report = diff_packages(&old, &new);
    assert_eq!(
        rows(&report),
        vec![(Category::NestedCountLowered, Verdict::Compatible)]
    );
    assert_eq!(report.changes[0].before.as_deref(), Some("5"));
    assert_eq!(report.changes[0].after.as_deref(), Some("3"));
}

#[test]
fn count_lowered_without_retirement_is_breaking() {
    let old = screen_package(vec![nested_member("slots", 1, Some(5), &frozen_run(10, 5))]);
    let mut new = screen_package(vec![nested_member("slots", 1, Some(3), &frozen_run(10, 3))]);
    // Only index 3 is retired; index 4 is not.
    retire(&mut new, &[13]);
    let report = diff_packages(&old, &new);
    assert_eq!(
        rows(&report),
        vec![(Category::DeclRemoved, Verdict::Breaking)]
    );
    assert_eq!(report.changes[0].path, "app/Screen/slots.4");
    assert_eq!(report.verdict, Verdict::Breaking);
}

#[test]
fn named_member_removed_with_tombstone_and_retired_keys_is_compatible() {
    let old = screen_package(vec![nested_member("slot0", 1, None, &[(7, false)])]);
    let mut new = screen_package(vec![reserved("slot0", 1)]);
    retire(&mut new, &[7]);
    let report = diff_packages(&old, &new);
    assert_eq!(
        rows(&report),
        vec![(Category::InteractionRetired, Verdict::Compatible)]
    );
}

#[test]
fn named_member_removed_with_tombstone_and_live_keys_is_breaking() {
    let old = screen_package(vec![nested_member("slot0", 1, None, &[(7, false)])]);
    let new = screen_package(vec![reserved("slot0", 1)]);
    let report = diff_packages(&old, &new);
    assert_eq!(
        rows(&report),
        vec![(Category::DeclRemoved, Verdict::Breaking)]
    );
    assert_eq!(report.changes[0].path, "app/Screen/slot0");
}

#[test]
fn named_member_removed_without_tombstone_is_breaking() {
    let old = screen_package(vec![nested_member("slot0", 1, None, &[(7, false)])]);
    let new = screen_package(vec![]);
    let report = diff_packages(&old, &new);
    assert_eq!(
        rows(&report),
        vec![(Category::InteractionRemoved, Verdict::Breaking)]
    );
    assert_eq!(report.changes[0].old_ordinal, Some(1));
}

#[test]
fn member_renamed_with_lock_rename_is_compatible() {
    let old = screen_package(vec![nested_member("before", 1, None, &[(8, false)])]);
    let new = screen_package(vec![nested_member("after", 1, None, &[(8, false)])]);
    let report = diff_packages(&old, &new);
    assert_eq!(
        rows(&report),
        vec![(Category::NestedMemberRenamed, Verdict::Compatible)]
    );
    assert_eq!(report.changes[0].path, "app/Screen/after");
    assert_eq!(report.changes[0].before.as_deref(), Some("before"));
    assert_eq!(report.changes[0].after.as_deref(), Some("after"));
    assert_eq!(
        crate::heading(Category::NestedMemberRenamed),
        Some("compatible on the wire, visible in source")
    );
}

#[test]
fn an_indexed_member_renamed_with_its_numbers_is_one_rename() {
    let old = screen_package(vec![nested_member("slots", 1, Some(2), &frozen_run(10, 2))]);
    let new = screen_package(vec![nested_member(
        "panels",
        1,
        Some(2),
        &frozen_run(10, 2),
    )]);
    let report = diff_packages(&old, &new);
    assert_eq!(
        rows(&report),
        vec![(Category::NestedMemberRenamed, Verdict::Compatible)]
    );
}

#[test]
fn a_rename_that_also_lowers_the_count_reports_both_rows() {
    let old = screen_package(vec![nested_member("slots", 1, Some(3), &frozen_run(10, 3))]);
    let mut new = screen_package(vec![nested_member(
        "panels",
        1,
        Some(2),
        &frozen_run(10, 2),
    )]);
    retire(&mut new, &[12]);
    let report = diff_packages(&old, &new);
    assert_eq!(
        rows(&report),
        vec![
            (Category::NestedMemberRenamed, Verdict::Compatible),
            (Category::NestedCountLowered, Verdict::Compatible),
        ]
    );
}

#[test]
fn a_rename_that_moves_the_ordinal_is_not_a_rename() {
    let old = screen_package(vec![
        nested_member("before", 1, None, &[(8, false)]),
        signal("level", 2, "T"),
    ]);
    let new = screen_package(vec![
        signal("level", 1, "T"),
        nested_member("after", 2, None, &[(8, false)]),
    ]);
    let report = diff_packages(&old, &new);
    assert_eq!(report.verdict, Verdict::Breaking);
    assert!(
        report
            .changes
            .iter()
            .all(|change| change.category != Category::NestedMemberRenamed),
        "{:?}",
        report.changes
    );
}

#[test]
fn named_to_indexed_switch_is_a_removal_and_an_addition() {
    let old = screen_package(vec![nested_member("slot", 1, None, &[(7, false)])]);
    let new = screen_package(vec![nested_member("slot", 1, Some(1), &[(20, false)])]);
    let report = diff_packages(&old, &new);
    assert_eq!(
        rows(&report),
        vec![
            (Category::InteractionRemoved, Verdict::Breaking),
            (Category::InteractionAppended, Verdict::Compatible),
        ]
    );
    assert_eq!(report.verdict, Verdict::Breaking);
    assert_eq!(
        report.changes[0].before.as_deref(),
        Some("nested slot: app.Widget")
    );
    assert_eq!(
        report.changes[1].after.as_deref(),
        Some("nested slot: [app.Widget; 1]")
    );
}

#[test]
fn target_changed_is_breaking() {
    let old = screen_package(vec![nested_member("slot0", 1, None, &[(7, false)])]);
    let new = screen_package(vec![nested_to(
        "slot0",
        1,
        None,
        "app.Gadget",
        &[(7, false)],
    )]);
    let report = diff_packages(&old, &new);
    assert_eq!(
        rows(&report),
        vec![(Category::NestedTargetChanged, Verdict::Breaking)]
    );
    assert_eq!(report.changes[0].before.as_deref(), Some("app.Widget"));
    assert_eq!(report.changes[0].after.as_deref(), Some("app.Gadget"));
}

#[test]
fn a_change_inside_the_nested_interface_is_reported_once() {
    let screen = |widget: Vec<v2::Decl>| {
        app_package(vec![
            frozen(
                "Screen",
                2,
                vec![nested_member("slots", 1, Some(5), &frozen_run(10, 5))],
            ),
            frozen("Widget", 1, widget),
        ])
    };
    let old = screen(vec![event("doorOpened", 1, "T")]);
    let new = screen(vec![
        event("doorClosed", 1, "T"),
        event("doorOpened", 2, "T"),
    ]);
    let report = diff_packages(&old, &new);
    let rows: Vec<(&str, Category)> = report
        .changes
        .iter()
        .map(|change| (change.path.as_str(), change.category))
        .collect();
    assert_eq!(
        rows,
        vec![("app/Widget/doorClosed", Category::InteractionInserted)],
        "one row, against the nested interface, and none per instance"
    );
}

#[test]
fn first_nested_member_in_a_nested_interface_is_visible_in_source() {
    let screen = |widget: Vec<v2::Decl>| {
        app_package(vec![
            frozen(
                "Screen",
                2,
                vec![nested_member("slots", 1, Some(2), &frozen_run(10, 2))],
            ),
            frozen("Widget", 1, widget),
            frozen("Gadget", 3, vec![event("tick", 1, "T")]),
        ])
    };
    let old = screen(vec![event("doorOpened", 1, "T")]);
    let new = screen(vec![
        event("doorOpened", 1, "T"),
        nested_to("inner", 2, None, "app.Gadget", &[(30, false)]),
    ]);
    let report = diff_packages(&old, &new);
    assert_eq!(
        rows(&report),
        vec![(Category::NestedDepthIntroduced, Verdict::Compatible)]
    );
    assert_eq!(
        crate::heading(Category::NestedDepthIntroduced),
        Some("compatible on the wire, visible in source")
    );
}

#[test]
fn a_first_nested_member_in_an_interface_nobody_nests_is_an_append() {
    let screen = |members: Vec<v2::Decl>| {
        app_package(vec![
            frozen("Screen", 2, members),
            frozen("Gadget", 3, vec![event("tick", 1, "T")]),
        ])
    };
    let old = screen(vec![event("doorOpened", 1, "T")]);
    let new = screen(vec![
        event("doorOpened", 1, "T"),
        nested_to("inner", 2, None, "app.Gadget", &[(30, false)]),
    ]);
    let report = diff_packages(&old, &new);
    assert_eq!(
        rows(&report),
        vec![(Category::InteractionAppended, Verdict::Compatible)]
    );
}

#[test]
fn every_new_nested_category_has_an_explain_entry() {
    for category in [
        Category::NestedCountRaised,
        Category::NestedCountLowered,
        Category::NestedMemberRenamed,
        Category::NestedTargetChanged,
        Category::NestedDepthIntroduced,
    ] {
        let word = crate::category_word(category);
        assert!(word.starts_with("nested_"), "{word}");
        assert!(
            crate::explain(category).lines().count() > 2,
            "{word} has no rule row"
        );
    }
}

// --------------------------------------------------------------------------
// Nested interface members: the target's package, and the depth row.
// --------------------------------------------------------------------------

/// A package `name` of the unit `app` holding `interfaces`.
fn unit_package(name: &str, interfaces: Vec<v2::Interface>) -> v2::Package {
    v2::Package {
        name: name.to_string(),
        unit: "app".to_string(),
        ..app_package(interfaces)
    }
}

/// The interface `Screen`, with the number 2, whose one nested member names
/// `target` as the checker writes it: bare for the same package.
fn screen_of(target: &str) -> v2::Interface {
    frozen(
        "Screen",
        2,
        vec![nested_to("slot", 1, None, target, &[(7, false)])],
    )
}

/// A bare target names an interface of the declaring package, so moving the
/// nesting interface to another package changes the target even though the
/// written reference does not.
#[test]
fn a_moved_nesting_interface_with_a_bare_target_changes_the_target() {
    let widget = |number| frozen("Widget", number, door_opened("DoorState"));
    let old = unit_package("app", vec![screen_of("Widget"), widget(1)]);
    let new_root = unit_package("app", vec![widget(1)]);
    let new_ui = unit_package("app.ui", vec![screen_of("Widget"), widget(3)]);
    let report = diff_sets(&[old], &[new_root, new_ui]);
    let target = report
        .changes
        .iter()
        .find(|change| change.category == Category::NestedTargetChanged)
        .unwrap_or_else(|| panic!("no target change: {:?}", report.changes));
    assert_eq!(target.before.as_deref(), Some("app.Widget"));
    assert_eq!(target.after.as_deref(), Some("app.ui.Widget"));
}

/// The same move that keeps the qualified target keeps the target.
#[test]
fn a_moved_nesting_interface_with_a_qualified_target_keeps_the_target() {
    let widget = frozen("Widget", 1, door_opened("DoorState"));
    let old = unit_package("app", vec![screen_of("Widget"), widget.clone()]);
    let new_root = unit_package("app", vec![widget]);
    let new_ui = unit_package("app.ui", vec![screen_of("app.Widget")]);
    let report = diff_sets(&[old], &[new_root, new_ui]);
    assert!(
        report
            .changes
            .iter()
            .all(|change| change.category != Category::NestedTargetChanged),
        "{:?}",
        report.changes
    );
}

/// A nested member of the same package is written bare, and the depth row
/// finds it.
#[test]
fn the_depth_row_finds_a_bare_target_of_the_same_package() {
    let package = |widget: Vec<v2::Decl>| {
        app_package(vec![
            screen_of("Widget"),
            frozen("Widget", 1, widget),
            frozen("Gadget", 3, vec![event("tick", 1, "T")]),
        ])
    };
    let old = package(vec![event("doorOpened", 1, "T")]);
    let new = package(vec![
        event("doorOpened", 1, "T"),
        nested_to("inner", 2, None, "Gadget", &[(30, false)]),
    ]);
    let report = diff_packages(&old, &new);
    assert_eq!(
        rows(&report),
        vec![(Category::NestedDepthIntroduced, Verdict::Compatible)]
    );
}

#[test]
fn an_indexed_to_named_switch_is_a_removal_and_an_addition() {
    let old = screen_package(vec![nested_member("slot", 1, Some(1), &[(20, false)])]);
    let new = screen_package(vec![nested_member("slot", 1, None, &[(7, false)])]);
    let report = diff_packages(&old, &new);
    assert_eq!(
        rows(&report),
        vec![
            (Category::InteractionRemoved, Verdict::Breaking),
            (Category::InteractionAppended, Verdict::Compatible),
        ]
    );
}

/// A new name that the old body already used is not a rename of the member
/// that moved onto it.
#[test]
fn a_rename_onto_a_live_name_of_the_old_body_is_not_a_rename() {
    let old = screen_package(vec![
        nested_member("a", 1, None, &[(8, false)]),
        signal("b", 2, "T"),
    ]);
    let new = screen_package(vec![nested_member("b", 1, None, &[(8, false)])]);
    let report = diff_packages(&old, &new);
    assert!(
        report
            .changes
            .iter()
            .all(|change| change.category != Category::NestedMemberRenamed),
        "{:?}",
        report.changes
    );
    assert_eq!(report.verdict, Verdict::Breaking);
}

/// A slot freed by an untombstoned removal and taken by the first nested
/// member stays a reused identity: the append row is kept, beside the depth
/// row.
#[test]
fn the_first_nested_member_in_a_reused_slot_keeps_the_append_row() {
    let package = |widget: Vec<v2::Decl>| {
        app_package(vec![
            screen_of("app.Widget"),
            frozen("Widget", 1, widget),
            frozen("Gadget", 3, vec![event("tick", 1, "T")]),
        ])
    };
    let old = package(vec![event("a", 1, "T"), event("gone", 2, "T")]);
    let new = package(vec![
        event("a", 1, "T"),
        nested_to("inner", 2, None, "app.Gadget", &[(30, false)]),
    ]);
    let report = diff_packages(&old, &new);
    assert_eq!(
        rows(&report),
        vec![
            (Category::InteractionRemoved, Verdict::Breaking),
            (Category::NestedDepthIntroduced, Verdict::Compatible),
            (Category::InteractionAppended, Verdict::Breaking),
        ]
    );
}

/// A first nested member inserted before an existing interaction is a
/// breaking insertion, and the depth row is reported beside it.
#[test]
fn the_first_nested_member_inserted_reports_the_depth_beside_the_insertion() {
    let package = |widget: Vec<v2::Decl>| {
        app_package(vec![
            screen_of("app.Widget"),
            frozen("Widget", 1, widget),
            frozen("Gadget", 3, vec![event("tick", 1, "T")]),
        ])
    };
    let old = package(vec![event("a", 1, "T")]);
    let new = package(vec![
        nested_to("inner", 1, None, "app.Gadget", &[(30, false)]),
        event("a", 2, "T"),
    ]);
    let report = diff_packages(&old, &new);
    assert_eq!(
        rows(&report),
        vec![
            (Category::NestedDepthIntroduced, Verdict::Compatible),
            (Category::InteractionInserted, Verdict::Breaking),
        ]
    );
}

/// Only the first nested member of an interface is the depth.
#[test]
fn a_second_nested_member_is_an_append() {
    let package = |members: Vec<v2::Decl>| {
        app_package(vec![
            screen_of("app.Widget"),
            frozen("Widget", 1, members),
            frozen("Gadget", 3, vec![event("tick", 1, "T")]),
        ])
    };
    let old = package(vec![nested_to("x", 1, None, "app.Gadget", &[(30, false)])]);
    let new = package(vec![
        nested_to("x", 1, None, "app.Gadget", &[(30, false)]),
        nested_to("y", 2, None, "app.Gadget", &[(31, false)]),
    ]);
    let report = diff_packages(&old, &new);
    assert_eq!(
        rows(&report),
        vec![(Category::InteractionAppended, Verdict::Compatible)]
    );
}

/// An inline shape of a service is never the target of a nested member, even
/// when it is named like one.
#[test]
fn an_inline_shape_is_not_a_depth_target() {
    let package = |members: Vec<v2::Decl>| v2::Package {
        name: "app".to_string(),
        decls: Vec::new(),
        interfaces: vec![frozen(
            "Screen",
            2,
            vec![nested_to("slot", 1, None, "app.Widget", &[(7, false)])],
        )],
        services: vec![inline_service("Widget", 5, members)],
        retired: Vec::new(),
        unit: String::new(),
    };
    let old = package(vec![event("a", 1, "T")]);
    let new = package(vec![
        event("a", 1, "T"),
        nested_to("inner", 2, None, "app.Gadget", &[(30, false)]),
    ]);
    let report = diff_packages(&old, &new);
    assert!(
        report
            .changes
            .iter()
            .all(|change| change.category != Category::NestedDepthIntroduced),
        "{:?}",
        report.changes
    );
}

// --------------------------------------------------------------------------
// Nested interface members: interface identity and lost instance numbers.
// --------------------------------------------------------------------------

/// Renaming the nested interface with `ridl lock --rename` keeps its number,
/// so the member still names the same interface: the rename is the one row.
#[test]
fn a_renamed_target_interface_is_not_a_target_change() {
    let package = |target: &str| {
        app_package(vec![
            screen_of(&format!("app.{target}")),
            frozen(target, 1, door_opened("DoorState")),
        ])
    };
    let report = diff_packages(&package("Widget"), &package("Panel"));
    assert_eq!(
        rows(&report),
        vec![(Category::InterfaceRenamed, Verdict::Compatible)],
        "{:?}",
        report.changes
    );
    assert_eq!(report.verdict, Verdict::Compatible);
}

/// Instances that kept their numbers under another name but swapped their
/// indexes are not a rename: each index now carries another number.
#[test]
fn a_rename_that_swaps_the_indexes_is_not_a_rename() {
    let old = screen_package(vec![nested_member(
        "slots",
        1,
        Some(2),
        &[(10, false), (11, false)],
    )]);
    let new = screen_package(vec![nested_member(
        "panels",
        1,
        Some(2),
        &[(11, false), (10, false)],
    )]);
    let report = diff_packages(&old, &new);
    assert!(
        report
            .changes
            .iter()
            .all(|change| change.category != Category::NestedMemberRenamed),
        "{:?}",
        report.changes
    );
    assert_eq!(report.verdict, Verdict::Breaking);
}

/// A lowered count whose removed index moved its number to another member is
/// not a retirement: the index is reported removed, and the change is
/// breaking.
#[test]
fn a_lowered_count_whose_index_moved_to_another_member_is_breaking() {
    let old = screen_package(vec![nested_member("slots", 1, Some(2), &frozen_run(10, 2))]);
    let new = screen_package(vec![
        nested_member("slots", 1, Some(1), &frozen_run(10, 1)),
        nested_to("spare", 2, None, "app.Gadget", &[(11, false)]),
    ]);
    let report = diff_packages(&old, &new);
    assert!(
        report
            .changes
            .iter()
            .all(|change| change.category != Category::NestedCountLowered),
        "{:?}",
        report.changes
    );
    let removed = report
        .changes
        .iter()
        .find(|change| change.category == Category::DeclRemoved)
        .unwrap_or_else(|| panic!("no removal: {:?}", report.changes));
    assert_eq!(removed.path, "app/Screen/slots.1");
    assert_eq!(report.verdict, Verdict::Breaking);
}

/// A retired outer interface whose instance number is neither kept nor
/// retired lost that number: the instance is reported removed.
#[test]
fn a_retired_outer_interface_with_an_unretired_instance_is_breaking() {
    let old = screen_package(vec![nested_member("slot", 1, None, &[(7, false)])]);
    let mut new = app_package(vec![frozen("Widget", 1, door_opened("DoorState"))]);
    retire(&mut new, &[2]);
    let report = diff_packages(&old, &new);
    assert_eq!(
        rows(&report),
        vec![
            (Category::InterfaceRetired, Verdict::Compatible),
            (Category::DeclRemoved, Verdict::Breaking),
        ],
        "{:?}",
        report.changes
    );
    assert_eq!(report.changes[1].path, "app/Screen/slot");

    retire(&mut new, &[7]);
    let report = diff_packages(&old, &new);
    assert_eq!(
        rows(&report),
        vec![(Category::InterfaceRetired, Verdict::Compatible)]
    );
}

/// A retired outer interface reports the lost instances of its own members
/// only: an instance of another interface of the package that is still
/// present is not reported under the retired interface's path.
#[test]
fn a_retired_outer_interface_reports_only_its_own_instances() {
    let panel = || {
        frozen(
            "Panel",
            3,
            vec![nested_member("slot", 1, None, &[(9, false)])],
        )
    };
    let old = app_package(vec![
        frozen(
            "Screen",
            2,
            vec![nested_member("slot", 1, None, &[(7, false)])],
        ),
        panel(),
        frozen("Widget", 1, door_opened("DoorState")),
    ]);
    let mut new = app_package(vec![panel(), frozen("Widget", 1, door_opened("DoorState"))]);
    retire(&mut new, &[2, 7]);
    let report = diff_packages(&old, &new);
    assert_eq!(
        rows(&report),
        vec![(Category::InterfaceRetired, Verdict::Compatible)],
        "{:?}",
        report.changes
    );
    assert_eq!(report.changes[0].path, "app/Screen");
}

/// A provisional instance number is no identity: a retired entry with the
/// same number does not sanction its removal, and the instance is reported
/// removed.
#[test]
fn a_provisional_instance_is_not_retired_by_an_equal_retired_number() {
    let old = screen_package(vec![nested_member("slot0", 1, None, &[(7, true)])]);
    let mut new = screen_package(vec![reserved("slot0", 1)]);
    retire(&mut new, &[7]);
    let report = diff_packages(&old, &new);
    assert_eq!(
        rows(&report),
        vec![(Category::DeclRemoved, Verdict::Breaking)],
        "{:?}",
        report.changes
    );
    assert_eq!(report.changes[0].path, "app/Screen/slot0");
}

/// An indexed member removed under a tombstone with live numbers reports each
/// unretired index at its own path.
#[test]
fn an_indexed_member_removed_with_live_keys_names_each_index() {
    let old = screen_package(vec![nested_member("slots", 1, Some(3), &frozen_run(10, 3))]);
    let mut new = screen_package(vec![reserved("slots", 1)]);
    retire(&mut new, &[11]);
    let report = diff_packages(&old, &new);
    let paths: Vec<&str> = report
        .changes
        .iter()
        .map(|change| change.path.as_str())
        .collect();
    assert_eq!(paths, vec!["app/Screen/slots.0", "app/Screen/slots.2"]);
    assert_eq!(report.verdict, Verdict::Breaking);
}

/// An instance number that moved to a member of another interface, in the
/// same slot of that interface's body, is not a rename of the old member.
#[test]
fn an_instance_moved_to_another_interface_is_not_a_rename() {
    let old = app_package(vec![
        frozen(
            "Screen",
            2,
            vec![nested_member("a", 1, None, &[(8, false)])],
        ),
        frozen("Panel", 3, vec![nested_member("x", 1, None, &[(9, false)])]),
        frozen("Widget", 1, door_opened("DoorState")),
    ]);
    let new = app_package(vec![
        frozen(
            "Screen",
            2,
            vec![nested_member("b", 1, None, &[(9, false)])],
        ),
        frozen("Panel", 3, vec![nested_member("y", 1, None, &[(8, false)])]),
        frozen("Widget", 1, door_opened("DoorState")),
    ]);
    let report = diff_packages(&old, &new);
    assert!(
        report
            .changes
            .iter()
            .all(|change| change.category != Category::NestedMemberRenamed),
        "{:?}",
        report.changes
    );
}

/// Instance numbers pair only within one unit: the lock of another unit
/// allocated its numbers independently.
#[test]
fn instance_matching_does_not_pair_numbers_across_units() {
    use crate::walk::InstanceMatching;

    let old = unit_package("app", vec![screen_of("Widget")]);
    let mut other = unit_package(
        "lib",
        vec![frozen(
            "Screen",
            2,
            vec![nested_to("moved", 1, None, "Widget", &[(7, false)])],
        )],
    );
    other.unit = "lib".to_string();
    let new = unit_package("app", vec![frozen("Screen", 2, Vec::new())]);
    let matching = InstanceMatching::new(&[&old], &[&new, &other]);
    assert!(
        matching.pair("app", "Screen.slot").is_none(),
        "number 7 of unit lib is not number 7 of unit app"
    );
}

/// A change of a remote declaration is judged as the same change of a local
/// declaration is. Both sides of each case are compiled from source, so a cell
/// exists only where the language accepts the source.
mod remote_parity {
    use std::collections::BTreeSet;
    use std::path::Path;

    use ridl_ir::v2;

    use crate::{Change, Verdict, diff_refs_with};

    const HELPERS: &str = r#"package dep.types
type A: integer [0..100]
type B: integer [0..50]
type Label: string [1..8] = "a"
struct S0 { v: A }
struct S1 { v: A }
error struct F0 { v: A }
error struct F1 { v: A }
struct Outer { t: T }
union OuterUnion { picked: T  other: S1 }
"#;

    /// The consumer positions: a name, then the body of the consumer package.
    const POSITIONS: &[(&str, &str)] = &[
        ("signal", "interface Api { signal s: T @10ms }"),
        ("event", "interface Api { event e: T @[100ms..1s] }"),
        ("fixed", "interface Api { fixed f: T }"),
        (
            "command_param",
            "interface Api { command c(p: T) @[..100ms] }",
        ),
        (
            "query_param",
            "interface Api { query q(p: T): A @[..100ms] }",
        ),
        ("query_return", "interface Api { query q(): T @[..100ms] }"),
        (
            "fallible_return",
            "error enum Fault { X = 0 }\ninterface Api { query q(): T | Fault @[..100ms] }",
        ),
        // Compiled against `T` with the `error` modifier. The language refuses
        // it on a scalar and on an enum set (TYPL-212), so those cells are
        // left out.
        (
            "fallible_error",
            "interface Api { query q(): A | T @[..100ms] }",
        ),
        (
            "stream_param",
            "interface Api { command c(items: <T>) @[..100ms] }",
        ),
        (
            "stream_return",
            "interface Api { query q(): <T> @[..100ms] }",
        ),
        (
            "array_element",
            "struct W { items: [T; 0..4] }\ninterface Api { signal s: W @10ms }",
        ),
        (
            "map_key",
            "struct W { m: [T : A; 0..4] }\ninterface Api { signal s: W @10ms }",
        ),
        (
            "map_value",
            "struct W { m: [Label : T; 0..4] }\ninterface Api { signal s: W @10ms }",
        ),
        (
            "tuple_member",
            "interface Api { query q(): (a: T, b: A) @[..100ms] }",
        ),
        (
            "local_struct_field",
            "struct W { f: T }\ninterface Api { signal s: W @10ms }",
        ),
        (
            "local_union_arm",
            "union U { picked: T  other: S1 }\ninterface Api { signal s: U @10ms }",
        ),
        ("remote_struct", "interface Api { signal s: Outer @10ms }"),
        (
            "remote_union",
            "interface Api { signal s: OuterUnion @10ms }",
        ),
        ("unused_local_struct", "struct W { f: T }"),
    ];

    const STRUCT: &str = "struct T { a: A  b: A }";
    const ENUM: &str = "enum T { X = 0  Y = 1 }";
    const OPEN_ENUM: &str = "open enum T { X = 0  Y = 1 }";
    const ENUM_SET: &str = "enumset T { X = 0  Y = 1 }";
    const OPEN_ENUM_SET: &str = "open enumset T { X = 0  Y = 1 }";
    const UNION: &str = "union T { x: S0  y: S1 }";
    const SCALAR: &str = "type T: integer [0..100]";
    const STRING: &str = r#"type T: string [1..8] = "a""#;

    /// Name, the declaration of `T` before, and after.
    const CHANGES: &[(&str, &str, &str)] = &[
        ("struct removed", STRUCT, "struct T { a: A }"),
        ("struct reserved", STRUCT, "struct T { a: A  reserved b }"),
        ("struct renamed", STRUCT, "struct T { a: A  c: A }"),
        ("struct reordered", STRUCT, "struct T { b: A  a: A }"),
        ("struct inserted", STRUCT, "struct T { a: A  c: A  b: A }"),
        ("struct retyped", STRUCT, "struct T { a: A  b: B }"),
        ("struct made optional", STRUCT, "struct T { a: A  b: A? }"),
        (
            "struct appended optional",
            STRUCT,
            "struct T { a: A  b: A  c: A? }",
        ),
        (
            "struct appended required",
            STRUCT,
            "struct T { a: A  b: A  c: Label }",
        ),
        (
            "struct doc",
            STRUCT,
            "struct T {\n  /// The first.\n  a: A\n  b: A\n}",
        ),
        ("enum removed", ENUM, "enum T { X = 0 }"),
        ("enum renamed", ENUM, "enum T { X = 0  Z = 1 }"),
        ("enum renumbered", ENUM, "enum T { X = 0  Y = 2 }"),
        ("enum reordered", ENUM, "enum T { Y = 1  X = 0 }"),
        (
            "enum appended strict",
            ENUM,
            "enum T { X = 0  Y = 1  Z = 2 }",
        ),
        (
            "enum appended open",
            OPEN_ENUM,
            "open enum T { X = 0  Y = 1  Z = 2 }",
        ),
        ("enum closed", OPEN_ENUM, ENUM),
        ("enum opened", ENUM, OPEN_ENUM),
        ("enum set removed", ENUM_SET, "enumset T { X = 0 }"),
        ("enum set renamed", ENUM_SET, "enumset T { X = 0  Z = 1 }"),
        (
            "enum set renumbered",
            ENUM_SET,
            "enumset T { X = 0  Y = 2 }",
        ),
        ("enum set reordered", ENUM_SET, "enumset T { Y = 1  X = 0 }"),
        (
            "enum set appended strict",
            ENUM_SET,
            "enumset T { X = 0  Y = 1  Z = 2 }",
        ),
        (
            "enum set appended open",
            OPEN_ENUM_SET,
            "open enumset T { X = 0  Y = 1  Z = 2 }",
        ),
        ("enum set closed", OPEN_ENUM_SET, ENUM_SET),
        ("enum set opened", ENUM_SET, OPEN_ENUM_SET),
        ("union removed", UNION, "union T { x: S0 }"),
        ("union renamed", UNION, "union T { x: S0  z: S1 }"),
        ("union retyped", UNION, "union T { x: S0  y: S0 }"),
        ("union reordered", UNION, "union T { y: S1  x: S0 }"),
        ("union appended", UNION, "union T { x: S0  y: S1  z: S0 }"),
        ("scalar narrowed", SCALAR, "type T: integer [0..50]"),
        ("scalar widened", SCALAR, "type T: integer [0..200]"),
        (
            "scalar backing",
            SCALAR,
            "type T: float [0.0..100.0 step 1.0]",
        ),
        ("scalar init", SCALAR, "type T: integer [0..100] = 5"),
        ("string narrowed", STRING, r#"type T: string [1..4] = "a""#),
        ("string widened", STRING, r#"type T: string [1..16] = "a""#),
        ("string init", STRING, r#"type T: string [1..8] = "b""#),
        ("struct to enum", STRUCT, ENUM),
        ("enum to enum set", ENUM, ENUM_SET),
        ("enum set to union", ENUM_SET, UNION),
        ("union to scalar", UNION, SCALAR),
        ("scalar to struct", SCALAR, STRUCT),
    ];

    struct Compiled {
        dep: v2::Package,
        /// One consumer package per position, or `None` where the language
        /// refuses it.
        consumers: Vec<Option<v2::Package>>,
        /// Whether the language refuses the declaration of `T` itself.
        dep_refused: bool,
    }

    fn compile(dir: &Path, declaration: &str) -> Compiled {
        let _ = std::fs::remove_dir_all(dir);
        let write = |relative: &str, text: String| {
            let path = dir.join(relative);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        let manifest = |name: &str| format!("[package]\nname = \"{name}\"\nversion = \"1.0.0\"\n");
        let members: Vec<String> = std::iter::once("dep".to_string())
            .chain((0..POSITIONS.len()).map(|i| format!("p{i:02}")))
            .map(|member| format!("\"{member}\""))
            .collect();
        write(
            "ridl.toml",
            format!("[workspace]\nmembers = [{}]\n", members.join(", ")),
        );
        write("dep/ridl.toml", manifest("dep.types"));
        write("dep/types.typl", format!("{HELPERS}{declaration}\n"));
        for (index, (_, body)) in POSITIONS.iter().enumerate() {
            let package = format!("app.p{index:02}");
            let imports: String = ["T", "A", "Label", "S1", "Outer", "OuterUnion"]
                .iter()
                .filter(|name| {
                    body.split(|c: char| !c.is_ascii_alphanumeric())
                        .any(|word| word == **name)
                })
                .map(|name| format!("import dep.types.{name}\n"))
                .collect();
            write(&format!("p{index:02}/ridl.toml"), manifest(&package));
            write(
                &format!("p{index:02}/api.ridl"),
                format!("package {package}\n{imports}{body}\n"),
            );
        }
        let mut db = ridl_core::RidlDatabase::default();
        let output = ridlc::compile_workspace(&mut db, dir).expect("the workspace loads");
        let mut refused = BTreeSet::new();
        let mut dep_refused = false;
        for diagnostic in &output.diagnostics {
            if diagnostic.severity != ridl_core::diag::Severity::Error {
                continue;
            }
            let path = output
                .sources
                .path(diagnostic.primary.file)
                .unwrap_or_default();
            match (0..POSITIONS.len()).find(|i| path.contains(&format!("p{i:02}/"))) {
                Some(member) => {
                    refused.insert(member);
                }
                None => {
                    assert!(
                        path.contains("dep/"),
                        "{declaration}: {path}: {}",
                        diagnostic.message
                    );
                    dep_refused = true;
                }
            }
        }
        let package = |name: &str| {
            output
                .checked
                .iter()
                .find(|checked| checked.ir.name == name)
                .expect("the package is checked")
                .ir
                .clone()
        };
        Compiled {
            dep: package("dep.types"),
            consumers: (0..POSITIONS.len())
                .map(|i| (!refused.contains(&i)).then(|| package(&format!("app.p{i:02}"))))
                .collect(),
            dep_refused,
        }
    }

    /// `declaration` with the `error` modifier, as an error arm needs it. The
    /// arms of an error union are error types too (TYPL-214).
    fn as_error(declaration: &str) -> String {
        format!(
            "error {}",
            declaration.replace("S0", "F0").replace("S1", "F1")
        )
    }

    /// Whether the language refuses `declaration` at `position`.
    fn refused(position: &str, declaration: &str) -> bool {
        match position {
            // A map key is a named string type or a primitive (TYPL-209).
            "map_key" => !declaration.starts_with("type T: string"),
            "fallible_error" => ["type ", "enumset ", "open enumset "]
                .iter()
                .any(|head| declaration.starts_with(head)),
            _ => false,
        }
    }

    /// A remote scalar that no interaction reaches draws no `width_changed` and
    /// no `constraint_changed`; the local rule reports both.
    fn known_exception(change: &str, position: &str) -> bool {
        position == "unused_local_struct"
            && [
                "scalar narrowed",
                "scalar widened",
                "scalar backing",
                "string narrowed",
                "string widened",
            ]
            .contains(&change)
    }

    #[test]
    fn a_remote_change_is_breaking_when_the_local_change_is() {
        let root = std::env::temp_dir().join(format!("ridl-diff-parity-{}", std::process::id()));
        let mut failures = Vec::new();
        for (change, before, after) in CHANGES {
            let old = compile(&root.join("old"), before);
            let new = compile(&root.join("new"), after);
            let old_error = compile(&root.join("old-error"), &as_error(before));
            let new_error = compile(&root.join("new-error"), &as_error(after));
            assert!(!old.dep_refused && !new.dep_refused, "{change}");
            assert_ne!(old.dep, new.dep, "{change}");
            for (index, (position, _)) in POSITIONS.iter().enumerate() {
                let cell = format!("{change} / {position}");
                let (old, new) = if *position == "fallible_error" {
                    (&old_error, &new_error)
                } else {
                    (&old, &new)
                };
                let app =
                    |side: &Compiled| side.consumers[index].clone().filter(|_| !side.dep_refused);
                let (Some(old_app), Some(new_app)) = (&app(old), &app(new)) else {
                    if !refused(position, before) && !refused(position, after) {
                        failures.push(format!("{cell}: refused, not expected"));
                    }
                    continue;
                };
                if refused(position, before) || refused(position, after) {
                    failures.push(format!("{cell}: accepted, expected to be refused"));
                    continue;
                }
                // Only the declarations this consumer reaches count. `Outer`
                // and `OuterUnion` hold `T`, and their own lines belong to the
                // positions that reach them.
                let wrapper = match *position {
                    "remote_struct" => "Outer",
                    "remote_union" => "OuterUnion",
                    _ => "T",
                };
                let local = diff_refs_with(&[old_app, &old.dep], &[new_app, &new.dep], &[], &[])
                    .changes
                    .iter()
                    .any(|c| {
                        c.verdict == Verdict::Breaking
                            && ["T", wrapper]
                                .iter()
                                .any(|decl| c.declaration() == Some(*decl))
                            && c.package() == "dep.types"
                    });
                let (lines, issues) = crate::remote_inline::compare(
                    &[old_app],
                    &[new_app],
                    &[old_app, &old.dep],
                    &[new_app, &new.dep],
                    &[],
                    false,
                );
                // A struct that becomes another kind has no new head to measure.
                assert!(
                    issues
                        .iter()
                        .all(|issue| issue.reason == crate::ContextIssueReason::KindChanged),
                    "{cell}: {issues:?}"
                );
                let breaking: Vec<&Change> = lines
                    .iter()
                    .filter(|c| c.verdict == Verdict::Breaking)
                    .collect();
                assert_ne!(old.dep, new.dep, "{cell}");
                if known_exception(change, position) {
                    assert!(local, "{cell}: the local side is not breaking");
                }
                let expected = local && !known_exception(change, position);
                if expected == breaking.is_empty() {
                    failures.push(format!(
                        "{cell}: local {local}, remote {}",
                        !breaking.is_empty()
                    ));
                }
                let prefix = format!("app.p{index:02}/");
                for line in breaking {
                    if !line.path.starts_with(&prefix) {
                        failures.push(format!("{cell}: at {}", line.path));
                    }
                }
            }
        }
        let _ = std::fs::remove_dir_all(&root);
        assert!(
            failures.is_empty(),
            "{} cells differ:\n{}",
            failures.len(),
            failures.join("\n")
        );
    }
}

/// `StructDef.fixed_layout` is derived from the field types, so it changes
/// when a held declaration changes. These cases compile both sides from source.
mod derived_fixed_layout {
    use ridl_ir::v2;

    use crate::{Category, DiffReport, Verdict};

    const INNER: &str = "struct Inner { v: A }";
    /// The append is compatible, and `Inner` and its holders stop being fixed.
    const INNER_GROWN: &str = "struct Inner { v: A  name: Label? }";
    /// The append is breaking, because an old payload has no `name`.
    const INNER_BROKEN: &str = "struct Inner { v: A  name: Label }";
    const OUTER: &str = "struct Outer { i: Inner  x: A }";

    /// The checked packages `dep.types` and `app.api` of one workspace.
    fn compile(case: &str, dep: &str, app: &str) -> (v2::Package, v2::Package) {
        let dir = std::env::temp_dir().join(format!(
            "ridl-diff-fixed-layout-{}-{case}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let write = |relative: &str, text: String| {
            let path = dir.join(relative);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        let manifest = |name: &str| format!("[package]\nname = \"{name}\"\nversion = \"1.0.0\"\n");
        write(
            "ridl.toml",
            "[workspace]\nmembers = [\"dep\", \"app\"]\n".to_owned(),
        );
        write("dep/ridl.toml", manifest("dep.types"));
        write(
            "dep/types.typl",
            format!(
                "package dep.types\ntype A: integer [0..100]\ntype B: integer [0..50]\n\
                 type Label: string [1..8] = \"a\"\n{dep}\n"
            ),
        );
        write("app/ridl.toml", manifest("app.api"));
        write("app/api.ridl", format!("package app.api\n{app}\n"));
        let mut db = ridl_core::RidlDatabase::default();
        let output = ridlc::compile_workspace(&mut db, &dir).expect("the workspace loads");
        let errors: Vec<&str> = output
            .diagnostics
            .iter()
            .filter(|d| d.severity == ridl_core::diag::Severity::Error)
            .map(|d| d.message.as_str())
            .collect();
        assert!(errors.is_empty(), "{case}: {errors:?}");
        let package = |name: &str| {
            output
                .checked
                .iter()
                .find(|checked| checked.ir.name == name)
                .expect("the package is checked")
                .ir
                .clone()
        };
        let packages = (package("dep.types"), package("app.api"));
        let _ = std::fs::remove_dir_all(&dir);
        packages
    }

    fn fixed_layout(package: &v2::Package, name: &str) -> bool {
        match &package
            .decls
            .iter()
            .find(|d| d.name == name)
            .expect("the declaration exists")
            .kind
        {
            Some(v2::decl::Kind::StructDef(def)) => def.fixed_layout,
            _ => panic!("{name} is not a struct"),
        }
    }

    /// The line that `podbuf_inline_append` adds for the grown `Inner`. It is
    /// breaking only with `--encoding podbuf`.
    const PODBUF_APPEND: (&str, Category, Verdict) = (
        "app.api/Inner/name",
        Category::PodbufInlineAppend,
        Verdict::Compatible,
    );

    fn rows(report: &DiffReport) -> Vec<(&str, Category, Verdict)> {
        report
            .changes
            .iter()
            .map(|c| (c.path.as_str(), c.category, c.verdict))
            .collect()
    }

    /// The report for two sets of declarations of one compared package.
    fn local(case: &str, before: &[&str], after: &[&str]) -> DiffReport {
        let api = "interface Api { signal s: Outer @10ms }";
        let side = |side: &str, decls: &[&str]| {
            compile(
                &format!("{case}-{side}"),
                "",
                &format!(
                    "import dep.types.A\nimport dep.types.B\nimport dep.types.Label\n{}\n{api}",
                    decls.join("\n")
                ),
            )
        };
        let (old_dep, old) = side("old", before);
        let (new_dep, new) = side("new", after);
        assert!(fixed_layout(&old, "Outer"), "{case}");
        assert!(!fixed_layout(&new, "Outer"), "{case}");
        crate::diff_refs_with_contexts(&[&old], &[&new], &[&old_dep], &[&new_dep], &[]).unwrap()
    }

    /// The report for a consumer whose own declarations are `app`, when only
    /// the remote package changes.
    fn remote(case: &str, app: &str, before: &[&str], after: &[&str]) -> DiffReport {
        let (old_dep, old) = compile(&format!("{case}-old"), &before.join("\n"), app);
        let (new_dep, new) = compile(&format!("{case}-new"), &after.join("\n"), app);
        crate::diff_refs_with_contexts(&[&old], &[&new], &[&old_dep], &[&new_dep], &[]).unwrap()
    }

    const REMOTE_OUTER: &str = "import dep.types.Outer\ninterface Api { signal s: Outer @10ms }";
    const LOCAL_HOLDER: &str = "import dep.types.Inner\nstruct Holder { i: Inner }\n\
                                interface Api { signal s: Holder @10ms }";

    #[test]
    fn a_held_compatible_append_reports_only_the_held_struct() {
        let report = local("append", &[INNER, OUTER], &[INNER_GROWN, OUTER]);
        assert_eq!(
            rows(&report),
            vec![
                (
                    "app.api/Inner/name",
                    Category::DeclAdded,
                    Verdict::Compatible
                ),
                PODBUF_APPEND,
            ]
        );
        assert_eq!(report.verdict, Verdict::Compatible);
    }

    #[test]
    fn a_held_breaking_append_reports_only_the_held_struct() {
        let report = local("broken", &[INNER, OUTER], &[INNER_BROKEN, OUTER]);
        assert_eq!(
            rows(&report),
            vec![("app.api/Inner/name", Category::DeclAdded, Verdict::Breaking)]
        );
    }

    #[test]
    fn a_reorder_beside_a_changed_flag_reports_only_the_reorder() {
        let report = local(
            "reorder",
            &[INNER, OUTER],
            &[INNER_GROWN, "struct Outer { x: A  i: Inner }"],
        );
        assert_eq!(
            rows(&report),
            vec![
                (
                    "app.api/Inner/name",
                    Category::DeclAdded,
                    Verdict::Compatible
                ),
                (
                    "app.api/Outer/x",
                    Category::MemberReordered,
                    Verdict::Breaking
                ),
                (
                    "app.api/Outer/i",
                    Category::MemberReordered,
                    Verdict::Breaking
                ),
                PODBUF_APPEND,
            ]
        );
    }

    #[test]
    fn a_field_change_beside_a_changed_flag_is_reported() {
        let report = local(
            "retype",
            &[INNER, OUTER],
            &[INNER_GROWN, "struct Outer { i: Inner  x: B }"],
        );
        assert_eq!(
            rows(&report),
            vec![
                (
                    "app.api/Inner/name",
                    Category::DeclAdded,
                    Verdict::Compatible
                ),
                (
                    "app.api/Outer",
                    Category::ConstraintChanged,
                    Verdict::Breaking
                ),
                PODBUF_APPEND,
            ]
        );
    }

    #[test]
    fn a_remote_struct_holding_a_grown_struct_draws_only_the_podbuf_line() {
        let report = remote(
            "remote-append",
            REMOTE_OUTER,
            &[INNER, OUTER],
            &[INNER_GROWN, OUTER],
        );
        assert_eq!(
            rows(&report),
            vec![(
                "app.api/Api/s",
                Category::PodbufRemoteInlineGrowth,
                Verdict::Compatible
            )]
        );
        assert_eq!(report.verdict, Verdict::Compatible);
    }

    #[test]
    fn a_local_struct_holding_a_grown_remote_struct_draws_only_the_podbuf_line() {
        let report = remote("holder", LOCAL_HOLDER, &[INNER], &[INNER_GROWN]);
        assert_eq!(
            rows(&report),
            vec![(
                "app.api/Holder/i",
                Category::PodbufRemoteInlineGrowth,
                Verdict::Compatible
            )]
        );
        assert_eq!(report.verdict, Verdict::Compatible);
    }

    #[test]
    fn remote_breaking_changes_beside_a_changed_flag_are_reported() {
        let declaration = |report: &DiffReport| -> Vec<(Category, Option<String>)> {
            report
                .changes
                .iter()
                .filter(|c| c.category != Category::PodbufRemoteInlineGrowth)
                .map(|c| {
                    assert_eq!(c.verdict, Verdict::Breaking);
                    assert_eq!(c.path, "app.api/Api/s");
                    (c.category, c.after.clone())
                })
                .collect()
        };
        let report = remote(
            "remote-broken",
            REMOTE_OUTER,
            &[INNER, OUTER],
            &[INNER_BROKEN, OUTER],
        );
        assert_eq!(
            declaration(&report),
            vec![(Category::DeclAdded, Some("dep.types.Inner/name".to_owned()))]
        );
        let report = remote(
            "remote-retype",
            REMOTE_OUTER,
            &[INNER, OUTER],
            &[INNER_GROWN, "struct Outer { i: Inner  x: B }"],
        );
        assert_eq!(
            declaration(&report),
            vec![(
                Category::ConstraintChanged,
                Some("dep.types.Outer: new body".to_owned())
            )]
        );
    }

    const REQUIRED: &str = "struct Inner { v: A  name: Label }";

    /// The holder's line, which stays when a held declaration is not found.
    fn holder_line(path: &str) -> (&str, Category, Verdict) {
        (path, Category::ConstraintChanged, Verdict::Breaking)
    }

    /// The report when neither side carries the remote package, as for a
    /// single `.ir.json` file or a snapshot directory without `context.json`.
    fn without_context(case: &str, app: &str, before: &str, after: &str) -> DiffReport {
        let (_, old) = compile(&format!("{case}-old"), before, app);
        let (_, new) = compile(&format!("{case}-new"), after, app);
        crate::diff_refs_with_contexts(&[&old], &[&new], &[], &[], &[]).unwrap()
    }

    #[test]
    fn a_held_type_that_is_not_found_keeps_the_holder_line() {
        let held = "import dep.types.Inner\nstruct Holder { i: Inner }";
        for (case, before, after) in [
            ("optional", INNER, INNER_GROWN),
            ("required", INNER, REQUIRED),
            ("backing", INNER, "struct Inner { v: Label }"),
            (
                "union",
                INNER,
                "union Inner { v: Other }\nstruct Other { v: A }",
            ),
        ] {
            let report = without_context(&format!("lost-{case}"), held, before, after);
            assert_eq!(rows(&report), vec![holder_line("app.api/Holder")], "{case}");
        }
        let array = "import dep.types.Inner\nstruct Holder { i: [Inner; 2] }";
        let report = without_context("lost-array", array, INNER, REQUIRED);
        assert_eq!(rows(&report), vec![holder_line("app.api/Holder")]);
    }

    #[test]
    fn a_type_held_two_levels_down_that_is_not_found_keeps_the_holder_lines() {
        let app = "import dep.types.Inner\nstruct Middle { i: Inner }\n\
                   struct Holder { m: Middle }";
        let report = without_context("lost-depth", app, INNER, REQUIRED);
        let mut lines = rows(&report);
        lines.sort_by_key(|line| line.0);
        assert_eq!(
            lines,
            vec![holder_line("app.api/Holder"), holder_line("app.api/Middle")]
        );
    }

    #[test]
    fn a_pair_of_packages_keeps_the_holder_line_of_another_package() {
        let held = "import dep.types.Inner\nstruct Holder { i: Inner }";
        let (_, old) = compile("pair-old", INNER, held);
        let (_, new) = compile("pair-new", REQUIRED, held);
        let report = crate::diff_packages(&old, &new);
        assert_eq!(rows(&report), vec![holder_line("app.api/Holder")]);
    }

    /// One shared context cannot hold two states of a remote package, so no
    /// line can name the held change.
    #[test]
    fn a_shared_context_keeps_the_holder_line_of_a_remote_type() {
        let held = "import dep.types.Inner\nstruct Holder { i: Inner }";
        let (old_dep, old) = compile("shared-old", INNER, held);
        let (_, new) = compile("shared-new", REQUIRED, held);
        let report = crate::diff_refs_in(&[&old], &[&new], &[&old_dep]);
        assert_eq!(rows(&report), vec![holder_line("app.api/Holder")]);
    }

    /// The same init on both sides, so only the flag of the holder differs, and
    /// no interaction reaches the scalar.
    #[test]
    fn a_remote_scalar_that_changes_backing_keeps_the_holder_line() {
        let app = "import dep.types.S\nstruct Holder { v: S }";
        let report = remote(
            "scalar-backing",
            app,
            &["type S: integer [0..100] = 0"],
            &[r#"type S: string [1..8] = "0""#],
        );
        assert_eq!(
            rows(&report),
            vec![
                holder_line("app.api/Holder"),
                (
                    "app.api/Holder/v",
                    Category::PodbufRemoteInlineGrowth,
                    Verdict::Compatible
                )
            ]
        );
    }

    /// `ridl.std` is the same on both sides, so a type of it needs no line of
    /// its own, also through a shared context.
    #[test]
    fn a_held_built_in_type_counts_as_found() {
        let api = |inner: &str| {
            format!(
                "import dep.types.A\nimport dep.types.Label\n\
                 {inner}\nstruct Outer {{ i: Inner  at: Timestamp }}"
            )
        };
        let (old_dep, old) = compile("std-old", "", &api(INNER));
        let (new_dep, new) = compile("std-new", "", &api(INNER_GROWN));
        assert!(fixed_layout(&old, "Outer") && !fixed_layout(&new, "Outer"));
        let std = ridlc::std_ir();
        let report = crate::diff_refs_in(
            &[&old, &old_dep],
            &[&new, &new_dep],
            std::slice::from_ref(&&std),
        );
        assert_eq!(
            rows(&report),
            vec![
                (
                    "app.api/Inner/name",
                    Category::DeclAdded,
                    Verdict::Compatible
                ),
                PODBUF_APPEND,
            ]
        );
    }

    /// A package that only one side compares draws no line for its
    /// declarations.
    #[test]
    fn a_held_package_compared_on_one_side_keeps_the_holder_line() {
        let held = "import dep.types.Inner\nstruct Holder { i: Inner }";
        let (old_dep, old) = compile("one-side-old", INNER, held);
        let (new_dep, new) = compile("one-side-new", REQUIRED, held);
        let report =
            crate::diff_refs_with_contexts(&[&old], &[&new, &new_dep], &[&old_dep], &[], &[])
                .unwrap();
        assert!(
            rows(&report).contains(&holder_line("app.api/Holder")),
            "{:?}",
            rows(&report)
        );
    }

    /// No interaction reaches the holder, so the remote comparison draws no
    /// line for the scalar's constraint or width.
    #[test]
    fn a_remote_scalar_with_a_changed_constraint_keeps_the_holder_line() {
        let app = "import dep.types.Inner\nstruct Holder { i: Inner }";
        let before = "type R: integer [0..100]\nstruct Inner { r: R }";
        let mut lost = Vec::new();
        for (case, scalar) in [
            ("narrowed", "type R: integer [0..50]"),
            ("widened", "type R: integer [0..100000]"),
        ] {
            let after = format!("{scalar}\nstruct Inner {{ r: R  n: Label? }}");
            let report = remote(&format!("scalar-{case}"), app, &[before], &[after.as_str()]);
            if !rows(&report).contains(&holder_line("app.api/Holder")) {
                lost.push(case);
            }
        }
        assert!(lost.is_empty(), "no holder line: {lost:?}");
    }

    /// Every held type is in the one package that `diff_packages` compares.
    #[test]
    fn a_pair_of_packages_draws_no_line_on_a_holder_of_its_own_struct() {
        let api = |inner: &str| {
            format!(
                "type N: integer [0..100]\ntype Text: string [1..8] = \"a\"\n{inner}\n\
                 struct Outer {{ i: Inner  x: N }}"
            )
        };
        let (_, old) = compile("same-pair-old", "", &api("struct Inner { v: N }"));
        let (_, new) = compile(
            "same-pair-new",
            "",
            &api("struct Inner { v: N  name: Text? }"),
        );
        assert!(fixed_layout(&old, "Outer") && !fixed_layout(&new, "Outer"));
        let report = crate::diff_packages(&old, &new);
        assert_eq!(
            rows(&report),
            vec![(
                "app.api/Inner/name",
                Category::DeclAdded,
                Verdict::Compatible
            )]
        );
    }

    /// The flag goes from false to true.
    #[test]
    fn a_struct_that_becomes_fixed_draws_no_line() {
        for (case, before, expected) in [
            ("shrunk-optional", INNER_GROWN, Verdict::Breaking),
            ("shrunk-required", INNER_BROKEN, Verdict::Breaking),
        ] {
            let api = "import dep.types.A\nimport dep.types.Label\n";
            let holder = "struct Outer { i: Inner  x: A }";
            let (old_dep, old) = compile(
                &format!("{case}-old"),
                "",
                &format!("{api}{before}\n{holder}"),
            );
            let (new_dep, new) = compile(
                &format!("{case}-new"),
                "",
                &format!("{api}{INNER}\n{holder}"),
            );
            assert!(!fixed_layout(&old, "Outer") && fixed_layout(&new, "Outer"));
            let report =
                crate::diff_refs_with_contexts(&[&old], &[&new], &[&old_dep], &[&new_dep], &[])
                    .unwrap();
            assert_eq!(
                rows(&report),
                vec![("app.api/Inner/name", Category::DeclRemoved, expected)],
                "{case}"
            );
        }
    }
}

mod string_values {
    use ridl_ir::v2;

    use crate::{diff_refs_with, render_json, render_text};

    fn constant(value: &str) -> v2::Package {
        v2::Package {
            name: "veh.cluster".to_string(),
            decls: vec![v2::Decl {
                name: "A".to_string(),
                kind: Some(v2::decl::Kind::ConstDef(v2::ConstDef {
                    value: value.to_string(),
                    ..Default::default()
                })),
                ..Default::default()
            }],
            ..Default::default()
        }
    }

    /// The IR holds the value of a string literal, which can hold a line break.
    /// The text report keeps one line for each change; the JSON report holds
    /// the value itself.
    #[test]
    fn a_control_character_in_a_value_does_not_break_the_text_line() {
        let (old, new) = (constant("a"), constant("a\n\t\0\\b"));
        let report = diff_refs_with(&[&old], &[&new], &[], &[]);
        let text = render_text(&report);
        assert!(text.contains(r"a -> a\n\t\u{0}\\b"), "{text:?}");
        let json: serde_json::Value = serde_json::from_str(&render_json(&report)).unwrap();
        assert_eq!(json["changes"][0]["after"], "a\n\t\0\\b");
    }

    /// A backslash is written as two, so that a backslash and a `t` do not
    /// read as a tab. This is the change a value of an earlier release, which
    /// held the source text of its literal, shows against the value now.
    #[test]
    fn a_backslash_in_a_value_does_not_read_as_an_escape() {
        let (old, new) = (constant(r"a\tb"), constant("a\tb"));
        let text = render_text(&diff_refs_with(&[&old], &[&new], &[], &[]));
        assert!(text.contains(r"a\\tb -> a\tb"), "{text:?}");
    }

    fn package(kind: v2::decl::Kind) -> v2::Package {
        v2::Package {
            name: "veh.cluster".to_string(),
            decls: vec![v2::Decl {
                name: "A".to_string(),
                kind: Some(kind),
                ..Default::default()
            }],
            ..Default::default()
        }
    }

    fn text_of(old: &v2::Package, new: &v2::Package) -> String {
        render_text(&diff_refs_with(&[old], &[new], &[], &[]))
    }

    /// Whether a constant is a regex constant is read from the IR, not from
    /// its text: a string value can start with `regex `.
    #[test]
    fn a_string_value_that_starts_with_the_word_regex_is_a_value() {
        let text = text_of(&constant(r"regex a\tb"), &constant("regex a\tb"));
        assert!(text.contains(r"regex a\\tb -> regex a\tb"), "{text:?}");
    }

    #[test]
    fn the_pattern_of_a_regex_constant_is_shown_as_written() {
        let regex = |pattern: &str| {
            package(v2::decl::Kind::ConstDef(v2::ConstDef {
                regex: Some(pattern.to_string()),
                ..Default::default()
            }))
        };
        let text = text_of(&regex(r"/a\.b/"), &regex(r"/a\.c/"));
        assert!(text.contains(r"regex /a\.b/ -> regex /a\.c/"), "{text:?}");
    }

    /// Only an init or constant value doubles a backslash: the pattern of a
    /// constraint is source text.
    #[test]
    // The compatibility field is the shortest way to give a constraint a pattern.
    #[allow(deprecated)]
    fn a_backslash_of_a_constraint_line_is_shown_as_written() {
        let type_def = |pattern: &str| {
            package(v2::decl::Kind::TypeDef(v2::TypeDef {
                constraint: Some(v2::Constraint {
                    pattern: Some(pattern.to_string()),
                    ..Default::default()
                }),
                ..Default::default()
            }))
        };
        let text = text_of(&type_def(r"/a\.b/"), &type_def(r"/a\.c/"));
        assert!(text.contains("constraint_changed"), "{text:?}");
        assert!(text.contains(r"/a\.b/"), "{text:?}");
        assert!(!text.contains(r"\\"), "{text:?}");
    }
}

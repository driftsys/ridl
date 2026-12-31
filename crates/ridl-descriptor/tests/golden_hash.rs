// This test uses the half of the crate that builds a descriptor, which the
// `std` feature carries.
#![cfg(feature = "std")]

//! The catalog hash of the corpus package is pinned.
//! A different value here means the reduced unit or the binary encoding
//! changed; ADR-0014 decision 15 says when the pin may move.
//!
//! driftsys/ridl#275's criterion, that the hash does not depend on which
//! wire schema a build emits, is tested end to end by
//! `catalog_hash_is_the_same_whether_a_build_emits_proto_flatbuffers_or_both`
//! in `crates/ridl/tests/facade.rs`.

use std::path::Path;

use ridl_descriptor::hash::catalog_hash;

/// The fixture uses the global service name introduced by ADR-0034.
/// Its rename changes the hash input; ADR-0014 decision 15 governs this pin.
const CORPUS_HASH: &str = "a11f2751c7d972044ef03e56fcb6c719e6ef06ca5e798c8890ef4eaf6bd6a77e";

const VEHICLE_STATUS_HASH: &str =
    "47e429aa6e6a5f6fe313374c49aeda4b22e40b2b46c2dc90ed10ec1ef33d198e";

/// The corpus snapshot was published before shapes carried a number (`"number"`
/// does not occur in the file). The pin must cover the numbers, so the test
/// numbers the shapes in `Package::shapes()` order, 1.., all provisional,
/// before hashing.
fn numbered_corpus() -> ridl_ir::v2::Package {
    let snapshot = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../ridl/tests/baseline-corpus/.ridl/baseline/corpus.baseline.ir.json");
    let text = std::fs::read_to_string(&snapshot).expect("the corpus snapshot is checked in");
    let mut package = ridl_ir::v2::from_json(&text).expect("the snapshot is canonical IR JSON");
    let mut next = 1u32;
    for interface in &mut package.interfaces {
        interface.number = next;
        interface.provisional = true;
        next += 1;
    }
    for service in &mut package.services {
        for shape in &mut service.shapes {
            if let Some(ridl_ir::v2::service_shape::Kind::Inline(interface)) = &mut shape.kind {
                interface.number = next;
                interface.provisional = true;
                next += 1;
            }
        }
    }
    package
}

#[test]
fn the_corpus_hash_is_pinned() {
    let package = numbered_corpus();
    assert!(package.shapes().all(|shape| shape.interface.number != 0));
    let hash = catalog_hash(ridl_ir::v2::unit_of(&package), &[&package]);
    let hex: String = hash.iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(hex, CORPUS_HASH);
}

#[test]
fn the_wrappers_return_what_the_ridl_ir_functions_return() {
    let package = numbered_corpus();
    let unit = ridl_ir::v2::unit_of(&package);
    let packages = [&package];

    let reduced = ridl_descriptor::hash::reduced_unit(unit, &packages);
    assert_eq!(
        reduced,
        ridl_ir::catalog_hash::reduced_unit(unit, &packages)
    );
    assert!(reduced.shapes().next().is_some());

    let reachable = ridl_descriptor::hash::reachable_decls(unit, &packages);
    let expected = ridl_ir::catalog_hash::reachable_decls(unit, &packages);
    assert!(!expected.is_empty());
    assert_eq!(
        reachable.keys().collect::<Vec<_>>(),
        expected.keys().collect::<Vec<_>>()
    );
    assert!(reachable.iter().all(|(name, decl)| expected[name] == *decl));
}

#[test]
fn the_first_corpus_interface_hash_is_pinned() {
    let package = numbered_corpus();
    let shape = package.shapes().next().unwrap();
    let hash = ridl_ir::catalog_hash::interface_hash(&package, &shape, &[]);
    let hex: String = hash.iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(hex, VEHICLE_STATUS_HASH);
}

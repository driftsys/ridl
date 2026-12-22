//! The regeneration guard of the interaction-face fixtures
//! (`docs/design/interaction-face.md`).
//!
//! `tests/generated/interaction_face.rs` is `generate_face_with`'s output for
//! `tests/fixtures/interaction_face.ridl` with both encodings, checked in and `include!`d by
//! `tests/interaction_face.rs`; `tests/generated/stream_face.rs` is the same
//! for `tests/fixtures/stream_face.ridl`, `include!`d by `tests/stream_face.rs`,
//! and `tests/generated/nested_face.rs` for `tests/fixtures/nested_face.ridl`,
//! `include!`d by `tests/nested_face.rs`.
//! This guard lives in its own test target, apart
//! from the tests that consume the fixtures, so that when a change to the
//! emitter changes the face's shape and those tests no longer compile against
//! the stale fixture, `RIDL_UPDATE_GENERATED=1 cargo test -p
//! ridl-backend-rust --test interaction_face_regeneration` still builds and
//! rewrites them.

#[path = "support/ir.rs"]
mod ir;

/// The encodings the fixture is generated with: both codecs, so the face
/// tests run every payload-carrying kind over a FlatBuffers port and over a
/// proto3 port.
const ENCODINGS: &[ridl_backend_rust::WireEncoding] = &[
    ridl_backend_rust::WireEncoding::FlatBuffers,
    ridl_backend_rust::WireEncoding::Proto3,
];

/// Regenerates the fixture `name` through `generate_face_with`, using the
/// crate's own compile helper rather than a new cargo subprocess, and
/// compares it byte-for-byte against the checked-in file
/// `tests/generated/<name>.rs`. `RIDL_UPDATE_GENERATED=1` writes the fresh
/// output instead of comparing.
fn generated_face_matches_the_emitter(name: &str) {
    let package = ir::compile_fixture(&format!("{name}.ridl"));
    let face = ridl_backend_rust::generate_face_with(&package, ENCODINGS)
        .expect("generate_face_with")
        .rust_source;

    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/generated/{name}.rs"));

    if std::env::var_os("RIDL_UPDATE_GENERATED").is_some() {
        std::fs::write(&path, &face)
            .unwrap_or_else(|error| panic!("write {}: {error}", path.display()));
        return;
    }

    let checked_in = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("read {}: {error}", path.display()));
    assert_eq!(
        face, checked_in,
        "generated {name}.rs is stale; regenerate it with \
         RIDL_UPDATE_GENERATED=1 cargo test -p ridl-backend-rust --test interaction_face_regeneration"
    );
}

#[test]
fn generated_interaction_face_matches_the_emitter() {
    generated_face_matches_the_emitter("interaction_face");
}

#[test]
fn generated_stream_face_matches_the_emitter() {
    generated_face_matches_the_emitter("stream_face");
}

#[test]
fn generated_nested_face_matches_the_emitter() {
    generated_face_matches_the_emitter("nested_face");
}

#[test]
fn generated_nested_streams_match_the_emitter() {
    generated_face_matches_the_emitter("nested_streams");
}

/// The fixture declares public interfaces only, and the guard above pins what
/// `generate_face_with` emits for them. `ridl build --emit rust`, with
/// `flatbuffers` and `proto3` in `[backend.rust] encodings`, goes through the
/// backend contract (`src/contract.rs`), which calls `generate_pipeline_over`, the
/// function `generate_pipeline` wraps; it emits the same items in another
/// order. This test compares the two outputs as sorted lists of
/// top-level items, so the checked-in fixture pins the pipeline's item set for
/// a public interface as well; the pipeline's item order is not pinned. A
/// change to what either entry point emits for a public interface fails it, or
/// fails the guard above.
#[test]
fn the_pipeline_emits_the_items_of_the_checked_in_face() {
    // The refresh test above writes the fixture while the test runner may run
    // this test in parallel. Reading the fixture then returns the old or the
    // new content, so a refresh run skips the comparison; run the target again
    // without the variable to check the refreshed fixture.
    if std::env::var_os("RIDL_UPDATE_GENERATED").is_some() {
        return;
    }
    let package = ir::compile_fixture("interaction_face.ridl");
    let pipeline = ridl_backend_rust::generate_pipeline(&package, ENCODINGS, false, &[])
        .expect("generate_pipeline")
        .rust_source;
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/generated/interaction_face.rs");
    let checked_in = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("read {}: {error}", path.display()));
    let pipeline = sorted_items(&pipeline);
    let checked_in = sorted_items(&checked_in);
    let only_pipeline = missing_from(&pipeline, &checked_in);
    let only_fixture = missing_from(&checked_in, &pipeline);
    assert!(
        only_pipeline.is_empty() && only_fixture.is_empty(),
        "generate_pipeline and the checked-in face differ. If the guard above \
         also fails, the fixture is stale: regenerate it with \
         RIDL_UPDATE_GENERATED=1 cargo test -p ridl-backend-rust --test \
         interaction_face_regeneration, then rerun. Otherwise the pipeline's \
         output for a public interface has diverged from generate_face_with's.\n\
         items only in the pipeline output ({}):\n{}\n\
         items only in the checked-in face ({}):\n{}",
        only_pipeline.len(),
        only_pipeline.join("\n"),
        only_fixture.len(),
        only_fixture.join("\n"),
    );
}

/// The items of `left` (a sorted list) that `right` (a sorted list) does not
/// hold, counted with multiplicity.
fn missing_from<'a>(left: &'a [String], right: &[String]) -> Vec<&'a str> {
    let mut right = right.iter().peekable();
    let mut missing = Vec::new();
    for item in left {
        while right.next_if(|other| *other < item).is_some() {}
        if right.next_if(|other| *other == item).is_none() {
            missing.push(item.as_str());
        }
    }
    missing
}

/// Every top-level item of `source`, rendered as one string, in sorted order.
fn sorted_items(source: &str) -> Vec<String> {
    use quote::ToTokens;
    let file = syn::parse_file(source).expect("the generated source parses");
    let mut items: Vec<String> = file
        .items
        .iter()
        .map(|item| item.to_token_stream().to_string())
        .collect();
    items.sort();
    items
}

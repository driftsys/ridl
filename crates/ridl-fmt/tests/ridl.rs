//! RIDL reference Appendix A: fixed point, token identity and structure at
//! widths 100, 60 and 40, with only D-4 annotation-order normalization.

#[path = "support/invariants.rs"]
mod invariants;

use ridl_fmt::{FormatOptions, FormatOutcome, format};
use ridl_syntax::Profile;

#[test]
fn the_reference_ridl_appendix_formats_idempotently_and_preserves_content() {
    let reference = include_str!("../../../docs/specification/ridl-language-reference.md");
    let appendix = reference
        .split_once("## Appendix A")
        .unwrap()
        .1
        .split_once("## Appendix B")
        .unwrap()
        .0;
    let sources: Vec<_> = appendix
        .split("```ridl\n")
        .skip(1)
        .map(|rest| rest.split_once("```").unwrap().0)
        .collect();
    assert_eq!(sources.len(), 1, "Appendix A holds one whole-file example");
    for source in sources {
        for width in [100, 60, 40] {
            let options = FormatOptions {
                max_line_length: Some(width),
            };
            let FormatOutcome::Formatted(once) = format(source, Profile::Ridl, &options) else {
                panic!("reference must parse")
            };
            assert_eq!(
                format(&once, Profile::Ridl, &options),
                FormatOutcome::Formatted(once.clone()),
                "width {width}"
            );
            assert_eq!(
                invariants::content_tokens(source, Profile::Ridl),
                invariants::content_tokens(&once, Profile::Ridl),
                "comments and tokens, width {width}"
            );
            assert_eq!(
                invariants::syntax_structure(source, Profile::Ridl),
                invariants::syntax_structure(&once, Profile::Ridl),
                "structure, width {width}"
            );
        }
    }
}

fn formatted(input: &str) -> String {
    match format(input, Profile::Ridl, &FormatOptions::default()) {
        FormatOutcome::Formatted(text) => text,
        other => panic!("expected formatted output, got {other:?}"),
    }
}

#[test]
fn nested_members_format_to_the_canonical_line() {
    let input = "package p\ninterface S {\n  slot0   :Widget\n  slots:[ Widget ;5 ]\n}\n";
    let want = "package p\n\ninterface S {\n  slot0 : Widget\n  slots : [Widget; 5]\n}\n";
    assert_eq!(formatted(input), want);
    assert_eq!(formatted(want), want);
}

#[test]
fn nested_members_in_an_inline_service_and_with_a_doc_comment_are_kept() {
    let want = "package p\n\nservice Doors {\n  /// The left door.\n  left : Widget\n  right : Widget\n}\n";
    assert_eq!(formatted(want), want);
}

#[test]
fn nested_members_keep_the_annotations_the_checker_refuses() {
    let want = "package p\n\ninterface S {\n  a : Widget @10ms\n  b : Widget [ deprecated ]\n}\n";
    assert_eq!(formatted(want), want);
}

#[test]
fn a_broken_nested_member_returns_parse_errors() {
    assert!(matches!(
        format(
            "package p\ninterface S {\n  slots : [Widget;\n}\n",
            Profile::Ridl,
            &FormatOptions::default()
        ),
        FormatOutcome::ParseErrors(_)
    ));
}

//! The `ridl diff` gating contract.
//!
//! These tests run the real binary over real source trees, so the local merge
//! gate exercises the CI gating contract itself (ADR-0008 decision 11): a
//! breaking change exits 1, a compatible one exits 0.
//!
//! They also carry the two cases that only exist end to end — the
//! `[defaults].timing` rule, which is only a timing change once the compiler has
//! resolved the manifest default into every untimed interaction (ADR-0008
//! decision 12), and `--explain`, which is the classifier's rule table rendered
//! for a human.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Runs `ridl` with `args`, returning `(exit_code, stdout, stderr)`.
fn ridl(args: &[&std::ffi::OsStr]) -> (i32, String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_ridl"))
        .args(args)
        .output()
        .expect("the ridl binary must run");
    let code = output.status.code().expect("the process exits with a code");
    (
        code,
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

/// One of the checked-in gate trees under `crates/ridl-diff/test_data/gate/`.
fn gate(variant: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../ridl-diff/test_data/gate")
        .join(variant)
}

/// The `breaking` tree is the `base` tree with its two interactions swapped: a
/// reorder, which shifts both wire identities.
#[test]
fn the_breaking_gate_tree_exits_one() {
    let (code, stdout, stderr) = ridl(&[
        "diff".as_ref(),
        gate("base").as_os_str(),
        gate("breaking").as_os_str(),
    ]);
    assert_eq!(code, 1, "a breaking tree gates, stderr:\n{stderr}");
    assert!(stdout.starts_with("breaking"), "stdout:\n{stdout}");
    assert!(
        stdout.contains("interaction_reordered"),
        "the reorder must be named, stdout:\n{stdout}"
    );
}

/// The `compatible` tree is the `base` tree with one interaction appended at the
/// end of the body.
#[test]
fn the_compatible_gate_tree_exits_zero() {
    let (code, stdout, stderr) = ridl(&[
        "diff".as_ref(),
        gate("base").as_os_str(),
        gate("compatible").as_os_str(),
    ]);
    assert_eq!(code, 0, "a compatible tree passes, stderr:\n{stderr}");
    assert!(stdout.starts_with("compatible"), "stdout:\n{stdout}");
    assert!(
        stdout.contains("[compatible] interaction_appended veh.cluster/VehicleStatus/hoodOpened"),
        "stdout:\n{stdout}"
    );
}

// --------------------------------------------------------------------------
// `[defaults].timing` — end to end over two trees differing only in ridl.toml.
// --------------------------------------------------------------------------

/// A unique directory under the system temp dir, removed on drop.
struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let mut path = std::env::temp_dir();
        path.push(format!(
            "ridl-diff-gate-{label}-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst),
        ));
        std::fs::create_dir_all(&path).expect("create the temp dir");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }

    fn write(&self, relative: &str, text: &str) {
        std::fs::write(self.0.join(relative), text).expect("write the fixture file");
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// One untimed signal, so the package's whole timing contract comes from the
/// manifest default.
const UNTIMED: &str = "package veh.cluster
type Speed: km/h [0.0..250.0 step 0.5]
interface VehicleStatus {
  signal currentSpeed: Speed
}
";

/// A package tree whose only variable is the `[defaults].timing` string.
fn defaults_tree(label: &str, timing: &str) -> TempDir {
    let dir = TempDir::new(label);
    dir.write(
        "ridl.toml",
        &format!(
            "[package]\nname = \"veh.cluster\"\nversion = \"1.0.0\"\n\n\
             [defaults]\ntiming = \"{timing}\"\n"
        ),
    );
    dir.write("cluster.ridl", UNTIMED);
    dir
}

/// The rule needs no special case in the classifier: because diff compares the
/// *resolved* IR (ADR-0008 decision 12), editing `[defaults].timing` arrives as
/// an ordinary `timing_changed` on every defaulted interaction and is decided by
/// the ordinary bound rules. Loosening the staleness bound is breaking (ridl
/// §9.1: "the default is a convenience, not a loophole").
#[test]
fn loosening_the_configured_timing_default_is_breaking() {
    let old = defaults_tree("defaults-tight", "[100ms..1000ms]");
    let new = defaults_tree("defaults-loose", "[100ms..2000ms]");

    let (code, stdout, stderr) = ridl(&[
        "diff".as_ref(),
        old.path().as_os_str(),
        new.path().as_os_str(),
    ]);
    assert_eq!(
        code, 1,
        "a loosened staleness bound gates, stdout:\n{stdout}stderr:\n{stderr}"
    );
    assert!(
        stdout.contains("[breaking] timing_changed veh.cluster/VehicleStatus/currentSpeed"),
        "the manifest edit must surface as a timing change on the defaulted \
         interaction, stdout:\n{stdout}"
    );
    // The rendered values are the resolved microsecond bounds, not the manifest
    // text — proof that the classifier judged resolved IR.
    assert!(
        stdout.contains("1000000us") && stdout.contains("2000000us"),
        "the resolved bounds must render, stdout:\n{stdout}"
    );
}

/// The other direction of the same rule: tightening the configured default
/// strengthens every consumer-visible guarantee, so it passes.
#[test]
fn tightening_the_configured_timing_default_is_compatible() {
    let old = defaults_tree("defaults-loose-2", "[100ms..2000ms]");
    let new = defaults_tree("defaults-tight-2", "[100ms..1000ms]");

    let (code, stdout, stderr) = ridl(&[
        "diff".as_ref(),
        old.path().as_os_str(),
        new.path().as_os_str(),
    ]);
    assert_eq!(
        code, 0,
        "a tightened staleness bound passes, stdout:\n{stdout}stderr:\n{stderr}"
    );
    assert!(
        stdout.contains("[compatible] timing_changed veh.cluster/VehicleStatus/currentSpeed"),
        "stdout:\n{stdout}"
    );
}

// --------------------------------------------------------------------------
// `--explain`.
// --------------------------------------------------------------------------

/// `--explain` prints the category's rule row, both verdict directions
/// included — the CI-facing documentation of record.
#[test]
fn explain_prints_the_rule_row_for_a_category() {
    let (code, stdout, stderr) = ridl(&[
        "diff".as_ref(),
        "--explain".as_ref(),
        "timing_changed".as_ref(),
    ]);
    assert_eq!(code, 0, "explaining a known category exits 0:\n{stderr}");
    assert!(
        stdout.starts_with("timing_changed\n"),
        "the row is headed by the category as the report prints it, stdout:\n{stdout}"
    );
    assert!(
        stdout.contains("compatible") && stdout.contains("breaking"),
        "both directions must be documented, stdout:\n{stdout}"
    );
    assert!(
        stdout.contains("min raised") && stdout.contains("min lowered"),
        "the directional rule must be spelled out, stdout:\n{stdout}"
    );
}

/// Every category a report can print is explainable, so a reader can always take
/// a word out of the output and ask what it means. The list is the crate's own
/// `CATEGORIES`, so a category added to the enum is checked here without a
/// second list to maintain.
#[test]
fn every_reported_category_is_explainable() {
    for known in ridl_diff::CATEGORIES {
        let category = ridl_diff::category_word(known);
        let (code, stdout, stderr) =
            ridl(&["diff".as_ref(), "--explain".as_ref(), category.as_ref()]);
        assert_eq!(code, 0, "{category} must be explainable, stderr:\n{stderr}");
        assert!(
            stdout.starts_with(&format!("{category}\n")),
            "{category} printed the wrong row, stdout:\n{stdout}"
        );
    }
}

/// The verdict label each `--explain` row prints at the start of a line
/// (`  compatible  ...`, `  breaking    ...`) must be the verdict the
/// classifier fixes for that category, so the row and the gate cannot
/// disagree. A category whose verdict the classifier reads from the two
/// bodies prints both labels, one per direction, and is skipped here: its
/// fixed verdict cannot be read without a pair of bodies, and
/// `explain_prints_the_rule_row_for_a_category` covers such a row. So are
/// `podbuf_inline_append`, `podbuf_remote_inline_growth`, `podbuf_width_change`,
/// `podbuf_strict_enum_append`, `flatbuffers_width_change` and
/// `proto3_width_change`, whose verdict the classifier reads from the
/// encodings `--encoding` names: each row prints one label per case, and
/// `diff_cli.rs` covers both.
/// (`podbuf_strict_enum_append` is superseded and no longer reported, but
/// its row keeps its two labels.)
#[test]
fn each_fixed_verdict_row_names_the_verdict_the_classifier_gives() {
    use ridl_diff::{Category, Change, Verdict};
    let body_dependent = [
        Category::DeclAdded,
        Category::VisibilityChanged,
        Category::InteractionAppended,
        Category::ConstraintChanged,
        Category::TimingChanged,
        Category::RpcBoundChanged,
        Category::ContractChanged,
        Category::PodbufInlineAppend,
        Category::PodbufRemoteInlineGrowth,
        Category::PodbufWidthChange,
        Category::PodbufStrictEnumAppend,
        Category::FlatbuffersWidthChange,
        Category::Proto3WidthChange,
    ];
    let empty = ridl_ir::v2::Package::default();
    let mut checked = 0;
    for category in ridl_diff::CATEGORIES {
        if body_dependent.contains(&category) {
            continue;
        }
        let change = Change {
            old_ordinal: None,
            old_was_tombstone: false,
            pattern_sides: (false, false),
            path: "p/x".to_string(),
            category,
            verdict: Verdict::Identical,
            before: None,
            after: None,
        };
        let expected = match ridl_diff::classify(&change, &empty, &empty) {
            Verdict::Identical => "identical",
            Verdict::Compatible => "compatible",
            Verdict::Breaking => "breaking",
        };
        let word = ridl_diff::category_word(category);
        let (code, stdout, stderr) = ridl(&["diff".as_ref(), "--explain".as_ref(), word.as_ref()]);
        assert_eq!(code, 0, "{word} must be explainable, stderr:\n{stderr}");
        let labels: Vec<&str> = stdout
            .lines()
            .filter_map(|line| line.strip_prefix("  "))
            .filter(|line| !line.starts_with(' '))
            .filter_map(|line| line.split_whitespace().next())
            .filter(|label| ["identical", "compatible", "breaking"].contains(label))
            .collect();
        assert_eq!(
            labels,
            [expected],
            "the {word} row must name the classifier's verdict alone, stdout:\n{stdout}"
        );
        checked += 1;
    }
    assert!(
        checked >= 20,
        "most categories have a fixed verdict: {checked}"
    );
}

/// The category words are the report's stable vocabulary — the `category`
/// field of the JSON schema and the argument `--explain` takes — so a renamed
/// variant must fail here rather than reach a consumer. This list is a second
/// copy on purpose: the test above reads `CATEGORIES` and so covers a new
/// variant by itself, but pins no spelling. A new category is added here in
/// the order `CATEGORIES` declares it, which is the order the unknown-category
/// error prints.
#[test]
fn the_category_spellings_are_pinned() {
    let rendered: Vec<&str> = ridl_diff::CATEGORIES
        .into_iter()
        .map(ridl_diff::category_word)
        .collect();
    assert_eq!(
        rendered,
        [
            "decl_added",
            "decl_removed",
            "interface_renamed",
            "interface_retired",
            "interface_frozen",
            "interface_number_changed",
            "member_reordered",
            "enum_reordered",
            "interaction_appended",
            "interaction_inserted",
            "interaction_reordered",
            "interaction_removed",
            "interaction_retired",
            "kind_changed",
            "nested_count_raised",
            "nested_count_lowered",
            "nested_member_renamed",
            "nested_target_changed",
            "nested_depth_introduced",
            "payload_changed",
            "return_changed",
            "params_changed",
            "timing_changed",
            "rpc_bound_changed",
            "limit_changed",
            "contract_changed",
            "interaction_class_changed",
            "width_changed",
            "constraint_changed",
            "init_changed",
            "reserved_name_redeclared",
            "service_changed",
            "service_interface_added",
            "service_interface_removed",
            "doc_only",
            "visibility_changed",
            "podbuf_inline_append",
            "podbuf_remote_inline_growth",
            "podbuf_width_change",
            "podbuf_strict_enum_append",
            "strict_enum_append",
            "enum_opened",
            "enum_closed",
            "flatbuffers_width_change",
            "proto3_width_change",
        ],
        "a category word is part of the stable report schema"
    );
}

/// The `member_reordered` row states what its detail carries — the ordinal for
/// a struct field or union arm, the explicit value or bit for an enum value or
/// enum-set bit — and the limit of the category: it is reported only when both
/// bodies hold the same member names.
#[test]
fn explain_member_reordered_states_its_detail_and_its_limit() {
    let (code, stdout, stderr) = ridl(&[
        "diff".as_ref(),
        "--explain".as_ref(),
        "member_reordered".as_ref(),
    ]);
    assert_eq!(code, 0, "explaining a known category exits 0:\n{stderr}");
    assert!(
        stdout.starts_with("member_reordered\n") && stdout.contains("breaking"),
        "the row is headed by the category and names its verdict, stdout:\n{stdout}"
    );
    // The row is wrapped for the terminal; the assertions read its sentences,
    // not its line breaks.
    let text = stdout.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        text.contains("old and new ordinal") && text.contains("old and new value or bit"),
        "the row states what the detail carries for each composite kind, stdout:\n{stdout}"
    );
    assert!(
        text.contains("same member names"),
        "the row states when the category is reported, stdout:\n{stdout}"
    );
}

/// An unknown category is a usage error, and the message lists what is valid.
#[test]
fn explain_rejects_an_unknown_category() {
    let (code, _, stderr) = ridl(&[
        "diff".as_ref(),
        "--explain".as_ref(),
        "no_such_category".as_ref(),
    ]);
    assert_eq!(code, 2, "an unknown category is a usage error");
    assert!(
        stderr.contains("timing_changed"),
        "the valid categories must be listed, stderr:\n{stderr}"
    );
}

/// Without `--explain`, both inputs are still required.
#[test]
fn a_diff_without_inputs_is_a_usage_error() {
    let (code, _, stderr) = ridl(&["diff".as_ref()]);
    assert_eq!(code, 2, "a diff with no inputs exits 2");
    assert!(stderr.contains("--explain"), "stderr:\n{stderr}");
}

//! Integration tests for `ridl diff`: the exit
//! contract (0 compatible/identical, 1 breaking, 2 error), source and
//! `.ir.json` inputs, in-process compilation via `ridlc::compile_workspace`,
//! and the stable machine-readable JSON schema.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

/// A unique directory under the system temp dir, removed on drop.
struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let mut path = std::env::temp_dir();
        path.push(format!(
            "ridl-diff-{label}-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst),
        ));
        std::fs::create_dir_all(&path).expect("create the temp dir");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }

    fn write(&self, relative: &str, text: &str) -> PathBuf {
        let path = self.0.join(relative);
        std::fs::create_dir_all(path.parent().expect("a relative path has a parent"))
            .expect("create parent directories");
        std::fs::write(&path, text).expect("write the fixture file");
        path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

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

const MANIFEST: &str = "[package]\nname = \"veh.cluster\"\nversion = \"1.0.0\"\n";

/// Records the interface numbers of the workspace at `root` with plain
/// `ridl lock`: `ridl baseline` refuses a provisional number (RIDL-411), so a
/// workspace publishes only once its lock is written.
fn lock(root: &Path) {
    let (code, _, stderr) = ridl(&["lock".as_ref(), root.as_os_str()]);
    assert_eq!(code, 0, "the fixture's lock is allocated: {stderr}");
}

const BASE: &str = "package veh.cluster
type Speed: km/h [0.0..250.0 step 0.5]
type DoorState: integer [0..1]
interface VehicleStatus {
  signal currentSpeed: Speed @10ms
  event doorOpened: DoorState
}
";

/// A breaking change: the signal payload type changes (Speed -> Speed2).
const BREAKING: &str = "package veh.cluster
type Speed: km/h [0.0..250.0 step 0.5]
type Speed2: km/h [0.0..300.0 step 0.5]
type DoorState: integer [0..1]
interface VehicleStatus {
  signal currentSpeed: Speed2 @10ms
  event doorOpened: DoorState
}
";

/// A compatible change: a new interaction is appended at the end.
const COMPATIBLE: &str = "package veh.cluster
type Speed: km/h [0.0..250.0 step 0.5]
type DoorState: integer [0..1]
interface VehicleStatus {
  signal currentSpeed: Speed @10ms
  event doorOpened: DoorState
  event hoodOpened: DoorState
}
";

/// A source that fails to compile: an unknown payload type.
const BROKEN: &str = "package veh.cluster
interface VehicleStatus {
  signal currentSpeed: NoSuchType @10ms
}
";

/// `ridl diff <file> <file>` over two identical single-file sources exits 0.
#[test]
fn source_files_identical_exits_zero() {
    let dir = TempDir::new("same");
    let old = dir.write("old.ridl", BASE);
    let new = dir.write("new.ridl", BASE);
    let (code, stdout, stderr) = ridl(&["diff".as_ref(), old.as_os_str(), new.as_os_str()]);
    assert_eq!(code, 0, "identical sources exit 0, stderr:\n{stderr}");
    // `render_text` terminates every line itself, so the text output must not
    // pick up a trailing blank line.
    assert_eq!(
        stdout, "identical\n",
        "the text rendering must not gain a blank line, got:\n{stdout:?}"
    );
}

/// `ridl diff` refuses the two non-JSON IR encodings by name — diffs and
/// baselines stay `.ir.json` (ADR-0014 decision 5). Before the refusal the
/// file fell through to the source compiler, which parsed the artifact as
/// `.typl` and reported FORM-104 into it — a misdiagnosis of the actual
/// mistake.
#[test]
fn non_json_ir_snapshots_are_refused() {
    let dir = TempDir::new("refuse");
    let source = dir.write("new.ridl", BASE);
    for name in ["old.ir.txtpb", "old.ir.binpb"] {
        let artifact = dir.write(name, "name: \"veh.cluster\"\n");
        let (code, _, stderr) = ridl(&["diff".as_ref(), artifact.as_os_str(), source.as_os_str()]);
        assert_eq!(code, 2, "`{name}` is an input error, stderr:\n{stderr}");
        assert!(
            stderr.contains(".ir.json"),
            "the refusal must name the accepted encoding:\n{stderr}"
        );
        assert!(
            !stderr.contains("FORM-104"),
            "the artifact must not be parsed as source:\n{stderr}"
        );
    }
}

/// A workspace whose root also holds IR artifacts — exactly what
/// `ridl build ws --out-dir ws --emit ir-text` produces — is still a source
/// tree: the directory refusal below must not fire when the directory
/// directly holds a `ridl.toml` or a `.typl`/`.ridl` file, or a real
/// workspace would be misreported as a snapshot directory and told to
/// re-emit itself.
#[test]
fn a_source_tree_holding_stray_ir_artifacts_still_compiles() {
    let dir = TempDir::new("stray");
    dir.write("ws/ridl.toml", MANIFEST);
    dir.write("ws/iface.ridl", BASE);
    dir.write("ws/veh.cluster.ir.txtpb", "name: \"veh.cluster\"\n");
    let old = dir.path().join("ws");
    let new = dir.write("new.ridl", BASE);

    let (code, stdout, stderr) = ridl(&["diff".as_ref(), old.as_os_str(), new.as_os_str()]);

    assert_eq!(code, 0, "a source tree compiles as source:\n{stderr}");
    assert_eq!(stdout, "identical\n", "stdout:\n{stdout:?}");
}

/// A directory holding an IR artifact and a `.rsdl` file is a source tree, as
/// it is with a `.typl` or `.ridl` file: it reaches the compiler, which reports
/// the missing manifest, instead of being described as an artifact directory.
#[test]
fn a_directory_holding_an_rsdl_file_is_a_source_tree() {
    let dir = TempDir::new("rsdl-tree");
    dir.write("src/veh.cluster.ir.txtpb", "name: \"veh.cluster\"\n");
    dir.write("src/system.rsdl", "package veh.cluster\n");
    let src = dir.path().join("src");
    let source = dir.write("new.ridl", BASE);

    let (code, stdout, stderr) = ridl(&["diff".as_ref(), src.as_os_str(), source.as_os_str()]);

    assert_eq!(code, 2, "the tree has no manifest:\n{stderr}");
    assert!(stdout.is_empty(), "no report over a failed side:\n{stdout}");
    assert!(
        !stderr.contains("the directory holds IR artifacts"),
        "a source tree is compiled, not described as artifacts:\n{stderr}"
    );
}

/// A `ridl.toml` path designates its workspace, the same as handing the
/// workspace root itself — only IR artifacts are recognised by name, and
/// every other file reaches the source compiler ([`load_diff_side`]).
#[test]
fn a_manifest_path_designates_its_workspace() {
    let dir = TempDir::new("manifest");
    let manifest = dir.write("ws/ridl.toml", MANIFEST);
    dir.write("ws/iface.ridl", BASE);
    let new = dir.write("new.ridl", BASE);

    let (code, stdout, stderr) = ridl(&["diff".as_ref(), manifest.as_os_str(), new.as_os_str()]);

    assert_eq!(
        code, 0,
        "the manifest path compiles its workspace:\n{stderr}"
    );
    assert_eq!(stdout, "identical\n", "stdout:\n{stdout:?}");
}

/// A directory holding IR artifacts, no `.ir.json`, and no source — `ridl
/// diff out/ src/` after `--emit ir-text` — draws a message that describes
/// it (issue #218 item 4). Before the fix, the directory fell through to the
/// source compiler, which reported `` no `ridl.toml` found at or above ... ``
/// — a misdiagnosis of the actual mistake.
#[test]
fn a_directory_of_non_json_artifacts_is_described_not_compiled() {
    let dir = TempDir::new("txtpb-dir");
    dir.write("out/veh.cluster.ir.txtpb", "name: \"veh.cluster\"\n");
    let out = dir.path().join("out");
    let source = dir.write("new.ridl", BASE);

    let (code, stdout, stderr) = ridl(&["diff".as_ref(), out.as_os_str(), source.as_os_str()]);

    assert_eq!(code, 2, "the directory is an input error:\n{stderr}");
    assert!(
        stdout.is_empty(),
        "no report over a refused input:\n{stdout}"
    );
    assert_eq!(
        stderr,
        format!(
            "error: {}: the directory holds IR artifacts (`veh.cluster.ir.txtpb`) but no \
             `.ir.json` snapshot; `ridl diff` compares `.ir.json` snapshots only (ADR-0014 \
             decision 5); emit the packages with `--emit ir-json` to compare them\n",
            out.display()
        ),
        "the message describes the directory, not a missing manifest"
    );
}

/// A directory whose snapshots sit one level down — `ridl diff .ridl ws/`
/// instead of `ridl diff .ridl/baseline ws/` — is described, exit 2 (issue
/// #230).
///
/// This one failed **open**, which is worse than the silent desk check the
/// issue was filed for. The directory holds no `.ir.json` directly and is not
/// a source tree, so it fell through to the source compiler; the compiler
/// walked up to the workspace's own `ridl.toml` and compiled the *current*
/// source as the baseline side. Both sides were then the same tree, and the
/// gate printed `identical` and exited 0 over a breaking change. The control
/// below pins that the change really is breaking, so a regression here shows
/// up as a gate that passes rather than as a wording change.
#[test]
fn a_directory_whose_snapshots_are_nested_is_described_not_compiled() {
    let dir = TempDir::new("nested-dir");
    let root = dir.path().join("ws");
    dir.write("ws/ridl.toml", MANIFEST);
    dir.write("ws/iface.ridl", BASE);
    lock(&root);
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);
    assert_eq!(code, 0, "the baseline publishes:\n{stderr}");
    dir.write("ws/iface.ridl", BREAKING);

    // The control: aimed at the directory that holds the snapshots, this
    // exact comparison gates.
    let published = root.join(".ridl/baseline");
    let (control, control_out, control_err) =
        ridl(&["diff".as_ref(), published.as_os_str(), root.as_os_str()]);
    assert_eq!(
        control, 1,
        "the edit is breaking:\n{control_out}{control_err}"
    );

    let nest = root.join(".ridl");
    let (code, stdout, stderr) = ridl(&["diff".as_ref(), nest.as_os_str(), root.as_os_str()]);

    assert_eq!(code, 2, "one level too high is an input error:\n{stderr}");
    assert_eq!(
        stdout, "",
        "a refused input yields no report — least of all `identical`:\n{stdout}"
    );
    assert_eq!(
        stderr,
        format!(
            "error: {}: no `.ir.json` snapshot directly inside, but the subdirectory \
             `baseline` holds one; snapshots are read from one directory, never from the \
             directories below it; compare `{}` instead\n",
            nest.display(),
            published.display(),
        ),
        "the message names the subdirectory that holds the snapshots"
    );
}

/// A workspace that published its baseline *inside itself* — `ridl baseline
/// ws --out ws/published` — holds `.ir.json` files one level down, so the
/// nested-snapshot refusal above must not fire on it: it is a source tree,
/// and `ridl diff ws/ other` is an ordinary source comparison. The direct
/// `ridl.toml` is what keeps the two apart, the same test that exempts a tree
/// holding stray artifacts.
#[test]
fn a_source_tree_holding_its_own_snapshots_still_compiles() {
    let dir = TempDir::new("ownsnap");
    let root = dir.path().join("ws");
    dir.write("ws/ridl.toml", MANIFEST);
    dir.write("ws/iface.ridl", BASE);
    lock(&root);
    let published = root.join("published");
    let (code, _, stderr) = ridl(&[
        "baseline".as_ref(),
        root.as_os_str(),
        "--out".as_ref(),
        published.as_os_str(),
    ]);
    assert_eq!(code, 0, "the baseline publishes:\n{stderr}");
    assert!(
        published.join("veh.cluster.ir.json").is_file(),
        "the snapshots sit one level below the workspace root",
    );
    let new = dir.write("new.ridl", BREAKING);

    let (code, stdout, stderr) = ridl(&["diff".as_ref(), root.as_os_str(), new.as_os_str()]);

    assert_eq!(code, 1, "the source tree still compiles:\n{stderr}");
    assert!(
        stdout.starts_with("breaking"),
        "and the breaking change is found:\n{stdout}",
    );
}

/// `ridl diff` over a snapshot directory (the shape `.ridl/baseline/` takes)
/// and a source tree keeps working: the directory's `.ir.json` files are the
/// baseline side, the source tree is compiled, and an unchanged workspace is
/// identical.
#[test]
fn snapshot_dir_vs_source_tree_identical_exits_zero() {
    let dir = TempDir::new("snapdir");
    let root = dir.path().join("ws");
    dir.write("ws/ridl.toml", MANIFEST);
    dir.write("ws/iface.ridl", BASE);
    lock(&root);
    let published = dir.path().join("published");
    let (baseline_code, _, baseline_err) = ridl(&[
        "baseline".as_ref(),
        root.as_os_str(),
        "--out".as_ref(),
        published.as_os_str(),
    ]);
    assert_eq!(baseline_code, 0, "the baseline publishes:\n{baseline_err}");

    let (code, stdout, stderr) = ridl(&["diff".as_ref(), published.as_os_str(), root.as_os_str()]);

    assert_eq!(code, 0, "an unchanged workspace exits 0:\n{stderr}");
    assert_eq!(stdout, "identical\n", "stdout:\n{stdout:?}");
}

/// Retiring an interaction but writing its `reserved` tombstone at the end of
/// the body frees the retired ordinal, so a surviving interaction slides down
/// into it (ridl §11). Driven through real source so the compiler assigns the
/// ordinals: a retirement is compatible, but this one shifts a wire identity
/// and must gate.
#[test]
fn a_tombstone_written_out_of_its_slot_exits_one() {
    const HEADER: &str = "package veh.cluster\ntype T: integer [0..10]\n";
    let dir = TempDir::new("tombstone");
    // a=1, b=2, c=3
    let old = dir.write(
        "old.ridl",
        &format!(
            "{HEADER}interface I {{\n  signal a: T @10ms\n  signal b: T @10ms\n  signal c: T @10ms\n}}\n"
        ),
    );
    // a=1, c=2 (slid down from 3), reserved b=3
    let new = dir.write(
        "new.ridl",
        &format!(
            "{HEADER}interface I {{\n  signal a: T @10ms\n  signal c: T @10ms\n  reserved b\n}}\n"
        ),
    );

    let (code, stdout, stderr) = ridl(&["diff".as_ref(), old.as_os_str(), new.as_os_str()]);
    assert_eq!(
        code, 1,
        "an out-of-slot tombstone frees a wire slot, stdout:\n{stdout}stderr:\n{stderr}"
    );
    assert!(stdout.starts_with("breaking"), "stdout:\n{stdout}");
}

/// Control for the case above: the same retirement written in the retired
/// interaction's own slot keeps every later ordinal and stays compatible.
#[test]
fn a_tombstone_written_in_its_slot_exits_zero() {
    const HEADER: &str = "package veh.cluster\ntype T: integer [0..10]\n";
    let dir = TempDir::new("tombstone-ok");
    let old = dir.write(
        "old.ridl",
        &format!(
            "{HEADER}interface I {{\n  signal a: T @10ms\n  signal b: T @10ms\n  signal c: T @10ms\n}}\n"
        ),
    );
    // reserved b holds ordinal 2, so c keeps ordinal 3.
    let new = dir.write(
        "new.ridl",
        &format!(
            "{HEADER}interface I {{\n  signal a: T @10ms\n  reserved b\n  signal c: T @10ms\n}}\n"
        ),
    );

    let (code, stdout, stderr) = ridl(&["diff".as_ref(), old.as_os_str(), new.as_os_str()]);
    assert_eq!(
        code, 0,
        "an in-slot retirement is compatible, stdout:\n{stdout}stderr:\n{stderr}"
    );
    assert!(stdout.contains("interaction_retired"), "stdout:\n{stdout}");
}

/// `ridl diff <dir> <dir>` over two package directories: a breaking change
/// exits 1 (in-process compilation via `ridlc::compile_workspace`).
#[test]
fn source_dir_vs_source_dir_breaking_exits_one() {
    let old = TempDir::new("dir-old");
    old.write("ridl.toml", MANIFEST);
    old.write("iface.ridl", BASE);
    let new = TempDir::new("dir-new");
    new.write("ridl.toml", MANIFEST);
    new.write("iface.ridl", BREAKING);

    let (code, stdout, stderr) = ridl(&[
        "diff".as_ref(),
        old.path().as_os_str(),
        new.path().as_os_str(),
    ]);
    assert_eq!(code, 1, "a breaking change exits 1, stderr:\n{stderr}");
    assert!(stdout.starts_with("breaking"), "stdout:\n{stdout}");
    assert!(
        stdout.contains("payload_changed veh.cluster/VehicleStatus/currentSpeed"),
        "the honest path must surface, stdout:\n{stdout}"
    );
}

/// `ridl diff` over two sources that differ only in a range's maximum: the
/// narrowed range is a breaking `constraint_changed` row and exits 1, and the
/// widened send-only range is a compatible row and exits 0. Each assertion
/// names the row's own tag, so the rendered tag is checked, not only the headline.
#[test]
fn a_send_only_narrowed_range_exits_one_and_a_widened_range_exits_zero() {
    const WIDE: &str = "package veh.cluster\n\n/// Vehicle speed.\ntype Speed: integer [0..250]\ninterface I { command send(value: Speed) }\n";
    const NARROW: &str = "package veh.cluster\n\n/// Vehicle speed.\ntype Speed: integer [0..200]\ninterface I { command send(value: Speed) }\n";
    let dir = TempDir::new("range");
    let wide = dir.write("wide.ridl", WIDE);
    let narrow = dir.write("narrow.ridl", NARROW);

    let (code, stdout, stderr) = ridl(&["diff".as_ref(), wide.as_os_str(), narrow.as_os_str()]);
    assert_eq!(code, 1, "a narrowed range exits 1, stderr:\n{stderr}");
    assert!(stdout.starts_with("breaking"), "stdout:\n{stdout}");
    assert!(
        stdout.contains("[breaking] constraint_changed veh.cluster/Speed"),
        "stdout:\n{stdout}"
    );

    let (code, stdout, stderr) = ridl(&["diff".as_ref(), narrow.as_os_str(), wide.as_os_str()]);
    assert_eq!(code, 0, "a widened range exits 0, stderr:\n{stderr}");
    assert!(stdout.starts_with("compatible"), "stdout:\n{stdout}");
    assert!(
        stdout.contains("[compatible] constraint_changed veh.cluster/Speed"),
        "stdout:\n{stdout}"
    );
}

/// `ridl diff --encoding podbuf` over a field appended to a struct that
/// another struct holds inline, where the eight-byte field grows the head
/// from 8 to 16 bytes: exit 1 with the flag, exit 0 without it, and the line
/// sits under the heading "breaking under podbuf" both times. An encoding
/// the manifest does not name is a usage error, exit 2.
#[test]
fn diff_encoding_podbuf_exits_1_on_an_inline_append() {
    const INLINE_V1: &str = "package veh.cluster
type Level: integer [0..100]
type Wide: integer [0..9223372036854775807]
struct Reading {
  value: Level
}
struct Bounds {
  range: Reading
  limit: Level
}
";
    const INLINE_V2: &str = "package veh.cluster
type Level: integer [0..100]
type Wide: integer [0..9223372036854775807]
struct Reading {
  value: Level
  quality: Wide
}
struct Bounds {
  range: Reading
  limit: Level
}
";
    let dir = TempDir::new("encoding");
    let v1 = dir.write("v1.typl", INLINE_V1);
    let v2 = dir.write("v2.typl", INLINE_V2);

    let (code, stdout, stderr) = ridl(&[
        "diff".as_ref(),
        "--encoding".as_ref(),
        "podbuf".as_ref(),
        v1.as_os_str(),
        v2.as_os_str(),
    ]);
    assert_eq!(
        code, 1,
        "an inline append exits 1 under podbuf, stderr:\n{stderr}"
    );
    assert!(
        stdout.contains(
            "breaking under podbuf:\n  [breaking] podbuf_inline_append \
             veh.cluster/Reading/quality: (absent) -> nested inline in veh.cluster/Bounds/range"
        ),
        "stdout:\n{stdout}"
    );

    let (code, stdout, stderr) = ridl(&["diff".as_ref(), v1.as_os_str(), v2.as_os_str()]);
    assert_eq!(
        code, 0,
        "the same append exits 0 without the flag, stderr:\n{stderr}"
    );
    assert!(stdout.starts_with("compatible"), "stdout:\n{stdout}");
    assert!(
        stdout.contains(
            "breaking under podbuf:\n  [compatible] podbuf_inline_append veh.cluster/Reading/quality"
        ),
        "stdout:\n{stdout}"
    );

    let (code, stdout, stderr) = ridl(&[
        "diff".as_ref(),
        "--encoding".as_ref(),
        "flatbuffers".as_ref(),
        "--encoding".as_ref(),
        "proto3".as_ref(),
        v1.as_os_str(),
        v2.as_os_str(),
    ]);
    assert_eq!(code, 0, "no other encoding has the rule, stderr:\n{stderr}");
    assert!(stdout.starts_with("compatible"), "stdout:\n{stdout}");

    let (code, stdout, stderr) = ridl(&[
        "diff".as_ref(),
        "--encoding".as_ref(),
        "podbuff".as_ref(),
        v1.as_os_str(),
        v2.as_os_str(),
    ]);
    assert_eq!(
        code, 2,
        "an unknown encoding is a usage error, stdout:\n{stdout}"
    );
    assert!(
        stderr.contains("invalid value 'podbuff' for '--encoding <ENCODING>'"),
        "stderr:\n{stderr}"
    );
    assert!(
        stderr.contains("[possible values: flatbuffers, proto3, podbuf]"),
        "stderr:\n{stderr}"
    );
}

/// `ridl diff` judges only the encodings its `--encoding` flags name, never
/// the manifest's: over two workspaces whose root `ridl.toml` lists `podbuf`,
/// an inline append that does not fit inside the old head is compatible with
/// no flag (exit 0) and breaking with `--encoding podbuf` (exit 1).
#[test]
fn diff_reads_only_its_encoding_flags_not_the_manifest() {
    const PODBUF_MANIFEST: &str = "[package]\nname = \"veh.cluster\"\nversion = \"1.0.0\"\n\n\
                                   [backend.rust]\nencodings = [\"podbuf\"]\n";
    const INLINE_V1: &str = "package veh.cluster
type Level: integer [0..100]
type Wide: integer [0..9223372036854775807]
struct Reading {
  value: Level
}
struct Bounds {
  range: Reading
  limit: Level
}
";
    const INLINE_V2: &str = "package veh.cluster
type Level: integer [0..100]
type Wide: integer [0..9223372036854775807]
struct Reading {
  value: Level
  quality: Wide
}
struct Bounds {
  range: Reading
  limit: Level
}
";
    let old = TempDir::new("manifest-podbuf-old");
    old.write("ridl.toml", PODBUF_MANIFEST);
    old.write("cluster.ridl", INLINE_V1);
    let new = TempDir::new("manifest-podbuf-new");
    new.write("ridl.toml", PODBUF_MANIFEST);
    new.write("cluster.ridl", INLINE_V2);

    let (code, stdout, stderr) = ridl(&[
        "diff".as_ref(),
        old.path().as_os_str(),
        new.path().as_os_str(),
    ]);
    assert_eq!(
        code, 0,
        "with no flag the manifest's podbuf is not applied, stderr:\n{stderr}"
    );
    assert!(stdout.starts_with("compatible"), "stdout:\n{stdout}");
    assert!(
        stdout.contains("[compatible] podbuf_inline_append veh.cluster/Reading/quality"),
        "stdout:\n{stdout}"
    );

    let (code, stdout, stderr) = ridl(&[
        "diff".as_ref(),
        "--encoding".as_ref(),
        "podbuf".as_ref(),
        old.path().as_os_str(),
        new.path().as_os_str(),
    ]);
    assert_eq!(
        code, 1,
        "with --encoding podbuf the append is breaking, stderr:\n{stderr}"
    );
    assert!(
        stdout.contains("[breaking] podbuf_inline_append veh.cluster/Reading/quality"),
        "stdout:\n{stdout}"
    );
}

/// An enum value appended at 256 widens the enum's podbuf integer from `u8`
/// to `u16`: `podbuf_width_change`, exit 1 under `--encoding podbuf` and exit
/// 0 without the flag. A value appended at 255 keeps the width and draws no
/// such line. The same at the 255/256 arm boundary of a union, and for a
/// flag at bit 8 appended to an enum set whose highest bit is 7, where the
/// width is the one the checker infers from the source.
#[test]
fn an_appended_enum_value_flag_or_union_arm_that_widens_is_a_podbuf_break() {
    fn enum_source(count: usize) -> String {
        let values: String = (0..count)
            .map(|value| format!("  V{value} = {value}\n"))
            .collect();
        format!("package veh.cluster\nopen enum Mode {{\n{values}}}\n")
    }
    fn union_source(count: usize) -> String {
        let arms: String = (1..=count)
            .map(|arm| format!("  a{arm}: Level\n"))
            .collect();
        format!("package veh.cluster\ntype Level: integer [0..100]\nunion Outcome {{\n{arms}}}\n")
    }
    let dir = TempDir::new("width");
    for (name, old, new, line) in [
        (
            "enum",
            enum_source(256),
            enum_source(257),
            "podbuf_width_change veh.cluster/Mode: u8 -> u16",
        ),
        (
            "union",
            union_source(255),
            union_source(256),
            "podbuf_width_change veh.cluster/Outcome: u8 -> u16",
        ),
        (
            "enumset",
            "package veh.cluster\nopen enumset Flags {\n  A = 0\n  B = 7\n}\n".to_string(),
            "package veh.cluster\nopen enumset Flags {\n  A = 0\n  B = 7\n  C = 8\n}\n".to_string(),
            "podbuf_width_change veh.cluster/Flags: u8 -> u16",
        ),
    ] {
        let v1 = dir.write(&format!("{name}-v1.typl"), &old);
        let v2 = dir.write(&format!("{name}-v2.typl"), &new);
        let (code, stdout, stderr) = ridl(&[
            "diff".as_ref(),
            "--encoding".as_ref(),
            "podbuf".as_ref(),
            v1.as_os_str(),
            v2.as_os_str(),
        ]);
        assert_eq!(
            code, 1,
            "{name}: a width change exits 1 under podbuf, stderr:\n{stderr}"
        );
        assert!(
            stdout.contains(&format!("breaking under podbuf:\n  [breaking] {line}")),
            "{name} stdout:\n{stdout}"
        );
        let (code, stdout, _) = ridl(&["diff".as_ref(), v1.as_os_str(), v2.as_os_str()]);
        assert_eq!(code, 0, "{name}: the same append exits 0 without the flag");
        assert!(
            stdout.contains(&format!("breaking under podbuf:\n  [compatible] {line}")),
            "{name} stdout:\n{stdout}"
        );
    }
    for (name, old, new) in [
        ("enum-kept", enum_source(255), enum_source(256)),
        ("union-kept", union_source(254), union_source(255)),
    ] {
        let v1 = dir.write(&format!("{name}-v1.typl"), &old);
        let v2 = dir.write(&format!("{name}-v2.typl"), &new);
        let (code, stdout, stderr) = ridl(&[
            "diff".as_ref(),
            "--encoding".as_ref(),
            "podbuf".as_ref(),
            v1.as_os_str(),
            v2.as_os_str(),
        ]);
        // A kept width draws no width line, and an append to an open enum or
        // a union is compatible.
        assert_eq!(code, 0, "{name}: stderr:\n{stderr}");
        assert!(
            !stdout.contains("podbuf_width_change"),
            "{name} stdout:\n{stdout}"
        );
    }
}

#[test]
fn an_appended_enum_set_flag_that_widens_is_a_flatbuffers_break() {
    fn enum_source(count: usize) -> String {
        let values: String = (0..count)
            .map(|value| format!("  V{value} = {value}\n"))
            .collect();
        format!("package veh.cluster\nopen enum Mode {{\n{values}}}\n")
    }
    let dir = TempDir::new("flatbuffers-width");
    let source = |last, added: &str| {
        format!("package veh.cluster\nopen enumset Flags {{\n  A = 0\n  B = {last}\n{added}}}\n")
    };
    for (name, old, new) in [
        ("enumset-kept", source(6, ""), source(6, "  C = 7\n")),
        ("enum-kept", enum_source(256), enum_source(257)),
    ] {
        let v1 = dir.write(&format!("{name}-v1.typl"), &old);
        let v2 = dir.write(&format!("{name}-v2.typl"), &new);
        let (code, stdout, stderr) = ridl(&[
            "diff".as_ref(),
            "--encoding".as_ref(),
            "flatbuffers".as_ref(),
            v1.as_os_str(),
            v2.as_os_str(),
        ]);
        assert_eq!(code, 0, "{name}: {stderr}\n{stdout}");
        assert!(
            !stdout.contains("flatbuffers_width_change"),
            "{name}: {stdout}"
        );
    }
    let v1 = dir.write("v1.typl", &source(7, ""));
    let v2 = dir.write("v2.typl", &source(7, "  C = 8\n"));
    let (code, stdout, stderr) = ridl(&[
        "diff".as_ref(),
        "--encoding".as_ref(),
        "flatbuffers".as_ref(),
        v1.as_os_str(),
        v2.as_os_str(),
    ]);
    assert_eq!(code, 1, "stderr:\n{stderr}\nstdout:\n{stdout}");
    assert!(stdout.contains("breaking under flatbuffers:\n  [breaking] flatbuffers_width_change veh.cluster/Flags: u8 -> u16"), "{stdout}");
    let (code, stdout, stderr) = ridl(&["diff".as_ref(), v1.as_os_str(), v2.as_os_str()]);
    assert_eq!(code, 0, "{stderr}");
    assert!(stdout.contains("breaking under flatbuffers:\n  [compatible] flatbuffers_width_change veh.cluster/Flags: u8 -> u16"), "{stdout}");
}

#[test]
fn an_appended_enum_set_flag_at_bit_32_is_a_proto3_break() {
    let dir = TempDir::new("proto3-width");
    let source = |last, added: &str| {
        format!("package veh.cluster\nopen enumset Flags {{\n  A = 0\n  B = {last}\n{added}}}\n")
    };
    for (name, last, added) in [("kept-31", 30, "  C = 31\n"), ("kept-8", 7, "  C = 8\n")] {
        let v1 = dir.write(&format!("{name}-v1.typl"), &source(last, ""));
        let v2 = dir.write(&format!("{name}-v2.typl"), &source(last, added));
        let (code, stdout, stderr) = ridl(&[
            "diff".as_ref(),
            "--encoding".as_ref(),
            "proto3".as_ref(),
            v1.as_os_str(),
            v2.as_os_str(),
        ]);
        assert_eq!(code, 0, "{name}: {stderr}\n{stdout}");
        assert!(!stdout.contains("proto3_width_change"), "{name}: {stdout}");
    }
    let v1 = dir.write("v1.typl", &source(31, ""));
    let v2 = dir.write("v2.typl", &source(31, "  C = 32\n"));
    let (code, stdout, stderr) = ridl(&[
        "diff".as_ref(),
        "--encoding".as_ref(),
        "proto3".as_ref(),
        v1.as_os_str(),
        v2.as_os_str(),
    ]);
    assert_eq!(code, 1, "stderr:\n{stderr}\nstdout:\n{stdout}");
    assert!(stdout.contains("breaking under proto3:\n  [breaking] proto3_width_change veh.cluster/Flags: uint32 -> uint64"), "{stdout}");
    let (code, stdout, stderr) = ridl(&["diff".as_ref(), v1.as_os_str(), v2.as_os_str()]);
    assert_eq!(code, 0, "{stderr}");
    assert!(stdout.contains("breaking under proto3:\n  [compatible] proto3_width_change veh.cluster/Flags: uint32 -> uint64"), "{stdout}");
}

/// An enum value or an enum-set flag appended to a strict declaration:
/// `strict_enum_append`, exit 1 with no `--encoding` and under each one. The
/// same append to an `open` declaration exits 0. Opening exits 0 and closing
/// exits 1.
#[test]
fn an_appended_enum_value_or_flag_is_breaking_unless_the_declaration_is_open() {
    let dir = TempDir::new("strict-enum");
    for (name, keyword, line) in [
        ("enum", "enum Mode", "strict_enum_append veh.cluster/Mode"),
        (
            "enumset",
            "enumset Flags",
            "strict_enum_append veh.cluster/Flags",
        ),
    ] {
        let source = |open: &str, members: &str| {
            format!("package veh.cluster\n{open}{keyword} {{\n  A = 0\n{members}}}\n")
        };
        let v1 = dir.write(&format!("{name}-v1.typl"), &source("", ""));
        let v2 = dir.write(&format!("{name}-v2.typl"), &source("", "  B = 1\n"));
        for encoding in [None, Some("flatbuffers"), Some("proto3"), Some("podbuf")] {
            let mut args: Vec<&std::ffi::OsStr> = vec!["diff".as_ref()];
            if let Some(encoding) = encoding {
                args.push("--encoding".as_ref());
                args.push(encoding.as_ref());
            }
            args.extend([v1.as_os_str(), v2.as_os_str()]);
            let (code, stdout, stderr) = ridl(&args);
            assert_eq!(
                code, 1,
                "{name} {encoding:?}: exits 1, stderr:\n{stderr}\nstdout:\n{stdout}"
            );
            assert!(
                stdout.contains(&format!("[breaking] {line}")),
                "{name} {encoding:?} stdout:\n{stdout}"
            );
        }

        let o1 = dir.write(&format!("{name}-o1.typl"), &source("open ", ""));
        let o2 = dir.write(&format!("{name}-o2.typl"), &source("open ", "  B = 1\n"));
        let (code, stdout, stderr) = ridl(&["diff".as_ref(), o1.as_os_str(), o2.as_os_str()]);
        assert_eq!(code, 0, "{name}: open append, stderr:\n{stderr}");
        assert!(!stdout.contains("strict_enum_append"), "{name}: {stdout}");

        let (code, stdout, _) = ridl(&["diff".as_ref(), v1.as_os_str(), o1.as_os_str()]);
        assert_eq!(code, 0, "{name}: opening exits 0");
        assert!(stdout.contains("[compatible] enum_opened"), "{stdout}");
        let (code, stdout, _) = ridl(&["diff".as_ref(), o1.as_os_str(), v1.as_os_str()]);
        assert_eq!(code, 1, "{name}: closing exits 1");
        assert!(stdout.contains("[breaking] enum_closed"), "{stdout}");
    }
}

/// A fixed payload that is an exact-length array of the struct has no podbuf
/// head, so an append to the struct is not an inline use: exit 0 under
/// `--encoding podbuf`, and no `podbuf_inline_append` line.
#[test]
fn a_fixed_exact_array_payload_is_not_a_podbuf_inline_use() {
    const V1: &str = "package veh.cluster
type Level: integer [0..100]
type Wide: integer [0..9223372036854775807]
struct Reading {
  value: Level
}
interface Ctl {
  fixed window: [Reading; 2..2]
}
";
    const V2: &str = "package veh.cluster
type Level: integer [0..100]
type Wide: integer [0..9223372036854775807]
struct Reading {
  value: Level
  quality: Wide
}
interface Ctl {
  fixed window: [Reading; 2..2]
}
";
    let dir = TempDir::new("fixed-array");
    let v1 = dir.write("v1.ridl", V1);
    let v2 = dir.write("v2.ridl", V2);
    let (code, stdout, stderr) = ridl(&[
        "diff".as_ref(),
        "--encoding".as_ref(),
        "podbuf".as_ref(),
        v1.as_os_str(),
        v2.as_os_str(),
    ]);
    assert_eq!(code, 0, "no head holds the struct, stderr:\n{stderr}");
    assert!(stdout.starts_with("compatible"), "stdout:\n{stdout}");
    assert!(
        !stdout.contains("podbuf_inline_append"),
        "stdout:\n{stdout}"
    );
}

/// A compatible source change (an appended interaction) exits 0.
#[test]
fn source_dir_vs_source_dir_compatible_exits_zero() {
    let old = TempDir::new("dir-old-ok");
    old.write("ridl.toml", MANIFEST);
    old.write("iface.ridl", BASE);
    let new = TempDir::new("dir-new-ok");
    new.write("ridl.toml", MANIFEST);
    new.write("iface.ridl", COMPATIBLE);

    let (code, stdout, stderr) = ridl(&[
        "diff".as_ref(),
        old.path().as_os_str(),
        new.path().as_os_str(),
    ]);
    assert_eq!(code, 0, "a compatible change exits 0, stderr:\n{stderr}");
    assert!(stdout.starts_with("compatible"), "stdout:\n{stdout}");
    assert!(
        stdout.contains("interaction_appended veh.cluster/VehicleStatus/hoodOpened"),
        "stdout:\n{stdout}"
    );
}

/// `ridl diff` over two `.ir.json` snapshots produced by `ridl build`: a
/// breaking change exits 1.
#[test]
fn ir_json_vs_ir_json_breaking_exits_one() {
    let dir = TempDir::new("irjson");
    let old_src = dir.write("base.ridl", BASE);
    let new_src = dir.write("candidate.ridl", BREAKING);
    let out_old = TempDir::new("irjson-out-old");
    let out_new = TempDir::new("irjson-out-new");

    let (build_old, _, err_old) = ridl(&[
        "build".as_ref(),
        old_src.as_os_str(),
        "--emit".as_ref(),
        "ir-json".as_ref(),
        "--out-dir".as_ref(),
        out_old.path().as_os_str(),
    ]);
    assert_eq!(build_old, 0, "baseline builds, stderr:\n{err_old}");
    let (build_new, _, err_new) = ridl(&[
        "build".as_ref(),
        new_src.as_os_str(),
        "--emit".as_ref(),
        "ir-json".as_ref(),
        "--out-dir".as_ref(),
        out_new.path().as_os_str(),
    ]);
    assert_eq!(build_new, 0, "candidate builds, stderr:\n{err_new}");

    let old_ir = out_old.path().join("base.ir.json");
    let new_ir = out_new.path().join("candidate.ir.json");
    let (code, stdout, stderr) = ridl(&["diff".as_ref(), old_ir.as_os_str(), new_ir.as_os_str()]);
    assert_eq!(code, 1, "the snapshot diff is breaking, stderr:\n{stderr}");
    assert!(stdout.starts_with("breaking"), "stdout:\n{stdout}");
}

/// A source that fails to compile on either side yields exit 2 with the
/// compiler diagnostics rendered to stderr — `ridlc` stays untouched, but its
/// errors gate the diff.
#[test]
fn a_broken_source_exits_two() {
    let dir = TempDir::new("broken");
    let old = dir.write("good.ridl", BASE);
    let new = dir.write("broken.ridl", BROKEN);
    let (code, stdout, stderr) = ridl(&["diff".as_ref(), old.as_os_str(), new.as_os_str()]);
    assert_eq!(code, 2, "a compile error exits 2, stdout:\n{stdout}");
    assert!(
        stderr.contains("NoSuchType"),
        "the compiler diagnostic must render to stderr, got:\n{stderr}"
    );
    assert!(
        stdout.is_empty(),
        "no diff report is written when a side fails to compile, stdout:\n{stdout}"
    );
}

/// A missing input path is a usage error: exit 2.
#[test]
fn a_missing_input_exits_two() {
    let dir = TempDir::new("missing");
    let old = dir.write("old.ridl", BASE);
    let missing = dir.path().join("does-not-exist.ridl");
    let (code, _, stderr) = ridl(&["diff".as_ref(), old.as_os_str(), missing.as_os_str()]);
    assert_eq!(code, 2, "a missing input exits 2, stderr:\n{stderr}");
}

/// An rsdl workspace whose `deployment` has no `for` clause used to panic
/// `ridl diff`: `compile_workspace` lowers the system unconditionally, before
/// `load_diff_side`'s error check runs, while `ridlc build` cannot reach the
/// same lowering because FORM-101 blocks every artifact
/// (`crates/ridlc/src/lib.rs:973`). The missing `for` clause is a parse error
/// the parser still recovers from, so the deployment's closure is never
/// placed; the fix blocks that deployment's lowering the same way an
/// RSDL-7xx error does, instead of lowering a placement that is not there.
#[test]
fn a_deployment_with_no_for_clause_exits_two_not_panics() {
    let dir = TempDir::new("no-for");
    dir.write(
        "ws/ridl.toml",
        "[package]\nname = \"veh.demo\"\nversion = \"1.0.0\"\n",
    );
    dir.write(
        "ws/lane.ridl",
        "package veh.demo\n\ntype Flag: boolean\n\n\
         interface LaneAssist {\n  signal active: Flag @[100ms..1s]\n}\n\n\
         service LaneService : LaneAssist\n",
    );
    dir.write(
        "ws/topology.rsdl",
        "package veh.demo\n\n\
         component Lane { offers LaneService }\n\
         component Panel { requires LaneAssist }\n\
         system Vehicle { Lane, Panel }\n\
         deployment Desk {\n\
         \x20 machine Top { Lane }\n\
         \x20 machine Front { Panel }\n\
         }\n",
    );
    let root = dir.path().join("ws");
    let new = dir.write("new.ridl", BASE);

    let (code, stdout, stderr) = ridl(&["diff".as_ref(), root.as_os_str(), new.as_os_str()]);

    assert_eq!(
        code, 2,
        "the missing `for` clause is a compile error, not a panic:\n{stderr}"
    );
    assert!(stdout.is_empty(), "no report over a failed side:\n{stdout}");
    assert!(
        stderr.contains("error[FORM-101]"),
        "the missing `for` clause is reported:\n{stderr}"
    );
}

/// A package whose one deployment places `Panel` on `machine`: a contract and
/// a topology in one directory.
fn placed_workspace(dir: &TempDir, root: &str, machine: &str) -> PathBuf {
    dir.write(
        &format!("{root}/ridl.toml"),
        "[package]\nname = \"veh.demo\"\nversion = \"1.0.0\"\n",
    );
    dir.write(
        &format!("{root}/lane.ridl"),
        "package veh.demo\n\ntype Flag: boolean\n\n\
         interface LaneAssist {\n  signal active: Flag @[100ms..1s]\n}\n\n\
         service LaneService : LaneAssist\n",
    );
    dir.write(
        &format!("{root}/topology.rsdl"),
        &format!(
            "package veh.demo\n\n\
             component Lane {{ offers LaneService }}\n\
             component Panel {{ requires LaneAssist }}\n\
             system Vehicle {{ Lane, Panel }}\n\
             deployment Desk for Vehicle {{\n\
             \x20 machine Top {{ Lane }}\n\
             \x20 machine {machine} {{ Panel }}\n\
             }}\n"
        ),
    );
    dir.path().join(root)
}

/// rsdl reference §14: moving an instance to another machine
/// leaves the contracts untouched, so the verdict is `identical` and the exit
/// code 0, and the move is listed under "placement changed" with no verdict.
#[test]
fn a_moved_instance_is_listed_under_placement_changed() {
    let dir = TempDir::new("placement");
    let old = placed_workspace(&dir, "old", "Front");
    let new = placed_workspace(&dir, "new", "Rear");
    let expected = "identical\n\
                    placement changed\n\
                    \x20 Desk/Rear: (absent) -> machine\n\
                    \x20 Desk/Front: machine -> (removed)\n\
                    \x20 Desk/veh.demo.Panel.Unit: Front -> Rear\n";

    let (code, stdout, stderr) = ridl(&["diff".as_ref(), old.as_os_str(), new.as_os_str()]);
    assert_eq!(
        code, 0,
        "a placement change has no verdict, stderr:\n{stderr}"
    );
    assert_eq!(stdout, expected);

    let (code, stdout, stderr) = ridl(&[
        "diff".as_ref(),
        old.as_os_str(),
        new.as_os_str(),
        "--format".as_ref(),
        "json".as_ref(),
    ]);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    let value: serde_json::Value = serde_json::from_str(&stdout).expect("valid JSON");
    assert_eq!(value["verdict"], "identical");
    assert_eq!(
        value["placement_changed"][2],
        serde_json::json!({
            "path": "Desk/veh.demo.Panel.Unit",
            "before": "Front",
            "after": "Rear"
        })
    );
    assert!(value.get("composition_changed").is_none());
}

/// The header line of an `instances.lock`.
const INSTANCE_LOCK_HEADER: &str =
    "# instances.lock — written by ridl lock; do not edit by hand.\n";

/// A placed workspace with an `instances.lock` giving `Panel`'s unit instance
/// `number`, or no lock.
fn numbered_workspace(dir: &TempDir, root: &str, number: Option<u32>) -> PathBuf {
    let path = placed_workspace(dir, root, "Front");
    if let Some(number) = number {
        dir.write(
            &format!("{root}/instances.lock"),
            &format!(
                "{INSTANCE_LOCK_HEADER}next {}\nveh.demo.Panel/Unit {number}\n",
                number + 1
            ),
        );
    }
    path
}

/// rsdl reference §14: a locked instance number that differs between the two
/// sides is breaking, so the exit code is 1 and the change is listed under
/// "instance number changed (breaking)".
#[test]
fn a_changed_instance_number_is_breaking_and_exits_one() {
    let dir = TempDir::new("instance-number");
    let old = numbered_workspace(&dir, "old", Some(1));
    let new = numbered_workspace(&dir, "new", Some(2));

    let (code, stdout, stderr) = ridl(&["diff".as_ref(), old.as_os_str(), new.as_os_str()]);
    assert_eq!(code, 1, "stderr:\n{stderr}");
    assert_eq!(
        stdout,
        "breaking\ninstance number changed (breaking)\n  veh.demo.Panel/Unit: 1 -> 2\n"
    );

    let (code, stdout, stderr) = ridl(&[
        "diff".as_ref(),
        old.as_os_str(),
        new.as_os_str(),
        "--format".as_ref(),
        "json".as_ref(),
    ]);
    assert_eq!(code, 1, "stderr:\n{stderr}");
    let value: serde_json::Value = serde_json::from_str(&stdout).expect("valid JSON");
    assert_eq!(value["verdict"], "breaking");
    assert_eq!(
        value["instance_number_changed"][0],
        serde_json::json!({
            "path": "veh.demo.Panel/Unit",
            "before": "1",
            "after": "2"
        })
    );
}

/// Locking the number that a provisional instance already had changes
/// nothing for a client: the diff exits 0 and lists no instance number.
#[test]
fn locking_a_provisional_number_unchanged_exits_zero() {
    let dir = TempDir::new("instance-number-lock");
    let old = numbered_workspace(&dir, "old", None);
    let new = numbered_workspace(&dir, "new", Some(1));

    let (code, stdout, stderr) = ridl(&["diff".as_ref(), old.as_os_str(), new.as_os_str()]);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert!(!stdout.contains("instance number changed"), "{stdout}");
}

/// A package whose two distributions hold `first` and `second`, the member
/// line in `D` carrying a backend key.
fn distributed_workspace(dir: &TempDir, root: &str, first: &str, second: &str) -> PathBuf {
    dir.write(
        &format!("{root}/ridl.toml"),
        "[package]\nname = \"app\"\nversion = \"1.0.0\"\n",
    );
    dir.write(
        &format!("{root}/main.rsdl"),
        &format!(
            "package app\n\n\
             component A {{}}\n\
             component B {{}}\n\
             system S {{ A, B }}\n\
             distribution D {{ {first} [ sign.key = \"release\" ] }}\n\
             distribution E {{ {second} }}\n"
        ),
    );
    dir.path().join(root)
}

/// rsdl reference §14: a component moved between two distributions leaves
/// the contracts untouched, so the verdict is `identical` and the exit code
/// 0, and each member line added or removed is listed under "composition
/// changed" with its backend key compared with an empty side.
#[test]
fn a_member_moved_between_distributions_is_listed_under_composition_changed() {
    let dir = TempDir::new("distribution");
    let old = distributed_workspace(&dir, "old", "A", "B");
    let new = distributed_workspace(&dir, "new", "B", "A");
    let expected = "identical\n\
                    composition changed\n\
                    \x20 app.D/app.B: (absent) -> member\n\
                    \x20 app.D/app.B/attributes: [] -> [ sign.key = \"release\" ]\n\
                    \x20 app.D/app.A: member -> (removed)\n\
                    \x20 app.D/app.A/attributes: [ sign.key = \"release\" ] -> []\n\
                    \x20 app.E/app.A: (absent) -> member\n\
                    \x20 app.E/app.B: member -> (removed)\n";

    let (code, stdout, stderr) = ridl(&["diff".as_ref(), old.as_os_str(), new.as_os_str()]);
    assert_eq!(
        code, 0,
        "a composition change has no verdict, stderr:\n{stderr}"
    );
    assert_eq!(stdout, expected);
}

/// A workspace whose component `Own` requires `interface`, or nothing.
/// `Own` offers the service of `Horn`, and `Other` the service of `Doors`.
fn requirement_workspace(dir: &TempDir, root: &str, interface: Option<&str>) -> PathBuf {
    dir.write(
        &format!("{root}/ridl.toml"),
        "[package]\nname = \"app\"\nversion = \"1.0.0\"\n",
    );
    dir.write(
        &format!("{root}/contracts.ridl"),
        "package app\n\n\
         type Flag: boolean\n\
         interface Horn {\n  signal sounding: Flag @[100ms..1s]\n}\n\
         interface Doors {\n  signal locked: Flag @[100ms..1s]\n}\n\
         service HornService : Horn\n\
         service DoorsService : Doors\n",
    );
    let line = interface
        .map(|interface| format!("  requires {interface}\n"))
        .unwrap_or_default();
    dir.write(
        &format!("{root}/main.rsdl"),
        &format!(
            "package app\n\n\
             component Own {{\n  offers HornService\n{line}}}\n\
             component Other {{ offers DoorsService }}\n\
             system S {{ Own, Other }}\n"
        ),
    );
    dir.path().join(root)
}

/// rsdl reference §14: a `requires` line on an interface the component itself
/// offers has the verdict of a line on an interface another component offers,
/// when it is added and when it is removed.
#[test]
fn a_requires_line_on_an_own_interface_has_the_verdict_of_any_other() {
    let dir = TempDir::new("own-requirement");
    let none = requirement_workspace(&dir, "none", None);
    let own = requirement_workspace(&dir, "own", Some("Horn"));
    let other = requirement_workspace(&dir, "other", Some("Doors"));
    let diff = |old: &Path, new: &Path| ridl(&["diff".as_ref(), old.as_os_str(), new.as_os_str()]);

    for (workspace, interface) in [(&own, "app.Horn"), (&other, "app.Doors")] {
        let (code, stdout, stderr) = diff(&none, workspace);
        assert_eq!(code, 0, "stdout:\n{stdout}\nstderr:\n{stderr}");
        assert_eq!(
            stdout,
            format!(
                "identical\n\
                 composition changed\n\
                 \x20 app.Own/requires/{interface}: (absent) -> requires {interface}\n"
            )
        );

        let (code, stdout, stderr) = diff(workspace, &none);
        assert_eq!(code, 0, "stdout:\n{stdout}\nstderr:\n{stderr}");
        assert_eq!(
            stdout,
            format!(
                "identical\n\
                 composition changed\n\
                 \x20 app.Own/requires/{interface}: requires {interface} -> (removed)\n"
            )
        );
    }
}

/// `--format json` prints the stable schema and still keys the exit code on
/// the verdict.
#[test]
fn format_json_matches_the_schema_and_exit_code() {
    let dir = TempDir::new("json");
    let old = dir.write("old.ridl", BASE);
    let new = dir.write("new.ridl", BREAKING);
    let (code, stdout, stderr) = ridl(&[
        "diff".as_ref(),
        old.as_os_str(),
        new.as_os_str(),
        "--format".as_ref(),
        "json".as_ref(),
    ]);
    assert_eq!(code, 1, "a breaking change exits 1, stderr:\n{stderr}");

    let value: serde_json::Value =
        serde_json::from_str(&stdout).expect("--format json emits valid JSON");
    assert_eq!(value["verdict"], "breaking");
    let changes = value["changes"].as_array().expect("changes is an array");
    assert!(!changes.is_empty(), "there is at least one change");
    for change in changes {
        assert!(change.get("path").is_some(), "every change has a path");
        assert!(
            change.get("category").is_some(),
            "every change has a category"
        );
        assert!(
            change.get("verdict").is_some(),
            "every change has a verdict"
        );
        // before/after are always present (null when not applicable).
        assert!(change.as_object().unwrap().contains_key("before"));
        assert!(change.as_object().unwrap().contains_key("after"));
    }
    assert!(
        changes.iter().any(
            |change| change["category"] == "payload_changed" && change["verdict"] == "breaking"
        ),
        "the payload change is present and breaking, stdout:\n{stdout}"
    );
}

/// A named-form service's list is a set (ADR-0015 decision 19 as amended):
/// an interface leaving it is compatible on the wire and visible in source,
/// so the text report lists it under that heading, after every unheaded
/// change, with the heading printed once.
#[test]
fn a_service_set_removal_renders_under_the_heading() {
    const HEADER: &str = "package veh.cluster\ntype T: integer [0..10]\ninterface I {\n  signal a: T @10ms\n}\ninterface J {\n  signal b: T @10ms\n}\n";
    let dir = TempDir::new("service-set");
    let old = dir.write("old.ridl", &format!("{HEADER}service Dash : I, J\n"));
    let new = dir.write(
        "new.ridl",
        &format!("{HEADER}interface K {{\n  signal c: T @10ms\n}}\nservice Dash : I\n"),
    );

    let (code, stdout, stderr) = ridl(&["diff".as_ref(), old.as_os_str(), new.as_os_str()]);
    assert_eq!(code, 0, "a set removal is compatible, stderr:\n{stderr}");
    assert_eq!(
        stdout,
        "compatible\n  [compatible] decl_added veh.cluster/K: (absent) -> interface\ncompatible on the wire, visible in source:\n  [compatible] service_interface_removed veh.cluster/veh.cluster.Dash/J: J -> (removed)\n"
    );
}

/// An interface is matched by its `interfaces.lock` number (lock design §7):
/// a rename that keeps its number is `interface_renamed`, compatible on the
/// wire and visible in source, so the text report groups it with a set
/// removal under the one heading, printed once. Each side is a bare `.ridl`
/// file whose directory holds the lock (plan decision PD-8).
#[test]
fn the_text_report_groups_renames_and_set_removals_under_one_heading() {
    const HEADER: &str = "# interfaces.lock — written by ridl lock; do not edit by hand.\n";
    const TYPES: &str =
        "package veh.cluster\ntype T: integer [0..10]\ninterface I {\n  signal a: T @10ms\n}\n";
    let dir = TempDir::new("renamed-by-number");
    let old = dir.write(
        "old/dash.ridl",
        &format!("{TYPES}interface J {{\n  signal b: T @10ms\n}}\nservice Dash : I, J\n"),
    );
    dir.write(
        "old/interfaces.lock",
        &format!("{HEADER}next 3\nI 1\nJ 2\n"),
    );
    let new = dir.write(
        "new/dash.ridl",
        &format!("{TYPES}interface Jay {{\n  signal b: T @10ms\n}}\nservice Dash : I\n"),
    );
    dir.write(
        "new/interfaces.lock",
        &format!("{HEADER}next 3\nI 1\nJay 2\n"),
    );

    let (code, stdout, stderr) = ridl(&["diff".as_ref(), old.as_os_str(), new.as_os_str()]);
    assert_eq!(
        code, 0,
        "a rename on its number and a set removal are both compatible, stderr:\n{stderr}"
    );
    assert_eq!(
        stdout,
        "compatible\ncompatible on the wire, visible in source:\n  [compatible] interface_renamed veh.cluster/Jay: J -> Jay\n  [compatible] service_interface_removed veh.cluster/veh.cluster.Dash/J: J -> (removed)\n"
    );
}

/// An interface whose number moved to another package of its unit is one
/// interface: `interface_renamed` under the package that holds it now, with
/// the two catalog names as its sides. Each side is a unit of three packages
/// with one `interfaces.lock` at the manifest's directory.
#[test]
fn the_text_report_names_a_move_between_packages_of_a_unit_as_a_rename() {
    const HEADER: &str = "# interfaces.lock — written by ridl lock; do not edit by hand.\n";
    let dir = TempDir::new("moved-within-unit");
    for side in ["old", "new"] {
        dir.write(
            &format!("{side}/ridl.toml"),
            "[package]\nname = \"veh.hmi\"\nversion = \"1.0.0\"\n",
        );
        dir.write(
            &format!("{side}/hmi.ridl"),
            "package veh.hmi\ntype Level: integer [0..9]\ninterface Session { signal s : Level @[100ms..1s] }\n",
        );
        dir.write(
            &format!("{side}/cluster/gauge.ridl"),
            "package veh.hmi.cluster\nimport veh.hmi.Level\ninterface Gauge { signal g : Level @[100ms..1s] }\n",
        );
        dir.write(
            &format!("{side}/climate/fan.ridl"),
            "package veh.hmi.climate\nimport veh.hmi.Level\ninterface Fan { signal f : Level @[100ms..1s] }\n",
        );
    }
    let speed = |package: &str| {
        format!(
            "package {package}\nimport veh.hmi.Level\ninterface Speed {{ signal v : Level @[100ms..1s] }}\n"
        )
    };
    dir.write("old/cluster/speed.ridl", &speed("veh.hmi.cluster"));
    dir.write(
        "old/interfaces.lock",
        &format!("{HEADER}next 5\nSession 1\nclimate.Fan 2\ncluster.Gauge 3\ncluster.Speed 4\n"),
    );
    dir.write("new/climate/speed.ridl", &speed("veh.hmi.climate"));
    dir.write(
        "new/interfaces.lock",
        &format!("{HEADER}next 5\nSession 1\nclimate.Fan 2\ncluster.Gauge 3\nclimate.Speed 4\n"),
    );
    let old = dir.path().join("old");
    let new = dir.path().join("new");

    let (code, stdout, stderr) = ridl(&["diff".as_ref(), old.as_os_str(), new.as_os_str()]);
    assert_eq!(
        code, 0,
        "a move within the unit is compatible, stderr:\n{stderr}"
    );
    assert_eq!(
        stdout,
        "compatible\ncompatible on the wire, visible in source:\n  [compatible] interface_renamed veh.hmi.climate/Speed: cluster.Speed -> climate.Speed\n"
    );
}

/// A directory side holding a snapshot-named entry whose metadata cannot be
/// read — a symlink to a file that is gone — is exit 2 naming the entry,
/// not a snapshot set one short (driftsys/ridl#339 case 3): the listing is
/// the one `ridl baseline` and `ridl check` read, and it fails closed for
/// every caller. A valid snapshot sits beside the entry, so a listing that
/// skipped the entry would compare against that snapshot and exit 0 — the
/// exit 2 here comes from the entry, not from an empty directory falling
/// through to the compiler.
#[cfg(unix)]
#[test]
fn a_directory_side_with_a_snapshot_it_cannot_stat_is_refused() {
    let dir = TempDir::new("dangling-side");
    dir.write("ws/ridl.toml", MANIFEST);
    let source = dir.write("ws/base.ridl", BASE);
    let root = dir.path().join("ws");
    lock(&root);
    let snapshots = dir.path().join("snapshots");
    let (code, _, stderr) = ridl(&[
        "baseline".as_ref(),
        root.as_os_str(),
        "--out".as_ref(),
        snapshots.as_os_str(),
    ]);
    assert_eq!(code, 0, "the snapshot is published: {stderr}");
    let entry = snapshots.join("zz-dangling.ir.json");
    std::os::unix::fs::symlink("missing.ir.json", &entry).expect("create a dangling symlink");

    let (code, _, stderr) = ridl(&["diff".as_ref(), snapshots.as_os_str(), source.as_os_str()]);

    assert_eq!(
        code, 2,
        "a snapshot entry that cannot be read is an input error:\n{stderr}"
    );
    assert!(
        stderr.contains(&entry.display().to_string()),
        "the message names the entry it could not read:\n{stderr}"
    );
    assert!(
        !stderr.contains("ridl.toml"),
        "the directory is refused for the entry, not compiled as source:\n{stderr}"
    );
    assert!(
        std::fs::symlink_metadata(&entry)
            .expect("the entry is still there")
            .file_type()
            .is_symlink(),
        "the entry is left as it is",
    );
}

/// The stat check runs before a directory is read as a source tree, so a
/// source workspace holding a dangling snapshot-named entry is refused too,
/// naming the entry — it is not compiled as the source it also is. This pins
/// the `load_diff_side` rustdoc and the CLI reference's `ridl diff` section.
#[cfg(unix)]
#[test]
fn a_source_workspace_holding_a_snapshot_it_cannot_stat_is_refused() {
    let dir = TempDir::new("dangling-in-source");
    dir.write("ws/ridl.toml", MANIFEST);
    let source = dir.write("ws/base.ridl", BASE);
    let root = dir.path().join("ws");
    let entry = root.join("zz-dangling.ir.json");
    std::os::unix::fs::symlink("missing.ir.json", &entry).expect("create a dangling symlink");

    let (code, _, stderr) = ridl(&["diff".as_ref(), root.as_os_str(), source.as_os_str()]);

    assert_eq!(
        code, 2,
        "the entry is refused before the workspace is compiled as source:\n{stderr}"
    );
    assert!(
        stderr.contains(&entry.display().to_string()),
        "the message names the entry it could not read:\n{stderr}"
    );
}

fn remote_input_inventory(
    root: &Path,
) -> std::collections::BTreeMap<PathBuf, (Vec<u8>, std::time::SystemTime)> {
    let mut files = std::collections::BTreeMap::new();
    if !root.exists() {
        return files;
    }
    for entry in std::fs::read_dir(root).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files.extend(remote_input_inventory(&path));
        } else {
            files.insert(
                path.clone(),
                (
                    std::fs::read(&path).unwrap(),
                    std::fs::metadata(path).unwrap().modified().unwrap(),
                ),
            );
        }
    }
    files
}

/// Offline source fixture: only the verified remote pin and remote head change.
fn remote_inline_source(dir: &TempDir, side: &str, grown: bool, inline: bool) -> PathBuf {
    let root = dir.path().join(side);
    let vendor = root.join("vendor/dep");
    dir.write(
        &format!("{side}/vendor/dep/ridl.toml"),
        "[package]\nname = \"dep\"\nversion = \"1.0.0\"\n",
    );
    let extra = if grown {
        "\n second: integer [0..9223372036854775807]"
    } else {
        ""
    };
    dir.write(
        &format!("{side}/vendor/dep/types.typl"),
        &format!(
            "package dep\nstruct Reading {{\n first: integer [0..9223372036854775807]{extra}\n}}\n"
        ),
    );
    dir.write(&format!("{side}/ridl.toml"), "[package]\nname = \"app\"\nversion = \"1.0.0\"\n[imports]\ndep = \"https://example.invalid/dep.tar\"\n");
    let payload = if inline { "Reading" } else { "integer" };
    dir.write(&format!("{side}/app.typl"), &format!("package app\nimport dep.Reading\nstruct Sample {{\n reading: {payload}\n sequence: integer [0..9223372036854775807]\n}}\n"));
    let lock = ridl_core::lock::Lockfile {
        entries: [(
            "https://example.invalid/dep.tar".into(),
            ridl_core::lock::LockEntry {
                sha256: "a".repeat(64),
                tree: Some(ridl_core::tree_hash(&vendor).unwrap()),
            },
        )]
        .into_iter()
        .collect(),
    };
    ridl_core::lock::write_lockfile(&root.join("ridl.lock"), &lock).unwrap();
    root
}

fn remote_strict_enum_source(dir: &TempDir, side: &str, kind: &str, appended: bool) -> PathBuf {
    let root = remote_flags_source(dir, side, false);
    let extra = if appended { "  C = 2\n  D = 3\n" } else { "" };
    dir.write(
        &format!("{side}/vendor/dep/types.typl"),
        &format!("package dep\n{kind} Flags {{\n  A = 0\n  B = 1\n{extra}}}\n"),
    );
    let lock_path = root.join("ridl.lock");
    let mut lock = ridl_core::lock::read_lockfile(&lock_path).0.unwrap();
    lock.entries
        .get_mut("https://example.invalid/dep.tar")
        .unwrap()
        .tree = Some(ridl_core::tree_hash(&root.join("vendor/dep")).unwrap());
    ridl_core::lock::write_lockfile(&lock_path, &lock).unwrap();
    root
}

#[test]
fn remote_pin_only_strict_enum_append_breaks_sources_and_enriched_baselines() {
    // Mutations: discard remote strict appends at the CLI boundary; skip enum
    // sets; restrict the verdict to podbuf; substitute missing baseline context.
    let dir = TempDir::new("remote-strict-append");
    for kind in ["enum", "enumset"] {
        let old = remote_strict_enum_source(&dir, &format!("{kind}-old"), kind, false);
        let new = remote_strict_enum_source(&dir, &format!("{kind}-new"), kind, true);
        let baseline = dir.path().join(format!("{kind}-baseline"));
        remote_inline_baseline(&old, &baseline, true);
        let legacy = dir.path().join(format!("{kind}-legacy"));
        remote_inline_baseline(&old, &legacy, false);
        for before in [&old, &baseline] {
            for encoding in [None, Some("podbuf"), Some("flatbuffers"), Some("proto3")] {
                let mut args: Vec<&std::ffi::OsStr> = vec![
                    "diff".as_ref(),
                    before.as_os_str(),
                    new.as_os_str(),
                    "--format".as_ref(),
                    "json".as_ref(),
                ];
                if let Some(encoding) = encoding {
                    args.push("--encoding".as_ref());
                    args.push(encoding.as_ref());
                }
                let (code, stdout, stderr) = ridl(&args);
                assert_eq!(code, 1, "{kind}: {stdout}\n{stderr}");
                let report: serde_json::Value = serde_json::from_str(&stdout).unwrap();
                assert_eq!(report["verdict"], "breaking");
                let changes = report["changes"].as_array().unwrap();
                assert_eq!(changes.len(), 1, "{report}");
                assert_eq!(changes[0]["category"], "strict_enum_append");
                assert_eq!(changes[0]["path"], "app/Sample/flags");
                assert_eq!(changes[0]["verdict"], "breaking");
                assert_eq!(changes[0]["before"], "dep.Flags: A, B");
                assert_eq!(changes[0]["after"], "dep.Flags: A, B, C, D");
            }
        }
        let (code, stdout, stderr) = ridl(&["diff".as_ref(), legacy.as_os_str(), new.as_os_str()]);
        assert_eq!(code, 0, "{stdout}\n{stderr}");
        assert!(!stdout.contains("strict_enum_append"), "{stdout}");
    }
}

/// A changed import pin that closes a remote `open` enum or enum set is
/// `enum_closed` at the consumer path, exit 1.
#[test]
fn remote_pin_only_closing_an_open_enum_is_breaking() {
    let dir = TempDir::new("remote-enum-closed");
    for kind in ["enum", "enumset"] {
        let open = format!("open {kind}");
        let old = remote_strict_enum_source(&dir, &format!("{kind}-old"), &open, false);
        let new = remote_strict_enum_source(&dir, &format!("{kind}-new"), kind, false);
        let baseline = dir.path().join(format!("{kind}-baseline"));
        remote_inline_baseline(&old, &baseline, true);
        for before in [&old, &baseline] {
            let (code, stdout, stderr) = ridl(&[
                "diff".as_ref(),
                before.as_os_str(),
                new.as_os_str(),
                "--format".as_ref(),
                "json".as_ref(),
            ]);
            assert_eq!(code, 1, "{kind}: {stdout}\n{stderr}");
            let report: serde_json::Value = serde_json::from_str(&stdout).unwrap();
            assert_eq!(report["verdict"], "breaking");
            let changes = report["changes"].as_array().unwrap();
            assert_eq!(changes.len(), 1, "{report}");
            assert_eq!(changes[0]["category"], "enum_closed");
            assert_eq!(changes[0]["path"], "app/Sample/flags");
            assert_eq!(changes[0]["verdict"], "breaking");
            assert_eq!(changes[0]["before"], "dep.Flags: open");
            assert_eq!(changes[0]["after"], "dep.Flags: strict");
        }
    }
}

/// The pin fixture of `remote_flags_source` with `app.ridl` as the consumer
/// source and `declaration` as the remote `dep.Mode`.
fn remote_mode_source(dir: &TempDir, side: &str, app: &str, declaration: &str) -> PathBuf {
    let root = remote_flags_source(dir, side, false);
    std::fs::remove_file(root.join("app.typl")).unwrap();
    dir.write(&format!("{side}/app.ridl"), app);
    dir.write(
        &format!("{side}/vendor/dep/types.typl"),
        &format!("package dep\n{declaration}\n"),
    );
    let lock_path = root.join("ridl.lock");
    let mut lock = ridl_core::lock::read_lockfile(&lock_path).0.unwrap();
    lock.entries
        .get_mut("https://example.invalid/dep.tar")
        .unwrap()
        .tree = Some(ridl_core::tree_hash(&root.join("vendor/dep")).unwrap());
    ridl_core::lock::write_lockfile(&lock_path, &lock).unwrap();
    root
}

/// A changed import pin that changes the kind of a remote declaration is
/// `kind_changed` at the consumer path, exit 1.
#[test]
fn remote_pin_only_changing_a_declarations_kind_is_breaking() {
    let dir = TempDir::new("remote-kind-changed");
    let app = "package app\nimport dep.Mode\ninterface I {\n command c(m: Mode)\n}\n";
    for (label, before, after, kinds) in [
        (
            "open",
            "open enum Mode {\n  A = 0\n}",
            "type Mode: integer [0..3]",
            ("enum", "type"),
        ),
        (
            "strict",
            "enum Mode {\n  A = 0\n}",
            "type Mode: integer [0..3]",
            ("enum", "type"),
        ),
        (
            "scalar",
            "type Mode: integer [0..3]",
            "enum Mode {\n  A = 0\n}",
            ("type", "enum"),
        ),
    ] {
        let old = remote_mode_source(&dir, &format!("{label}-old"), app, before);
        let new = remote_mode_source(&dir, &format!("{label}-new"), app, after);
        let (code, stdout, stderr) = ridl(&[
            "diff".as_ref(),
            old.as_os_str(),
            new.as_os_str(),
            "--format".as_ref(),
            "json".as_ref(),
        ]);
        assert_eq!(code, 1, "{label}: {stdout}\n{stderr}");
        let report: serde_json::Value = serde_json::from_str(&stdout).unwrap();
        assert_eq!(report["verdict"], "breaking");
        let changes = report["changes"].as_array().unwrap();
        assert_eq!(changes.len(), 1, "{label}: {report}");
        assert_eq!(changes[0]["category"], "kind_changed");
        assert_eq!(changes[0]["path"], "app/I/c");
        assert_eq!(changes[0]["verdict"], "breaking");
        assert_eq!(changes[0]["before"], format!("dep.Mode: {}", kinds.0));
        assert_eq!(changes[0]["after"], format!("dep.Mode: {}", kinds.1));
    }
}

/// A rename through `ridl lock --rename` in the same step as a change of the
/// remote pin keeps the remote lines, at the new path. A rename alone, and
/// one beside a compatible remote change, draw no remote line.
#[test]
fn remote_pin_changes_follow_a_renamed_interface() {
    const OPEN: &str = "open enum Mode {\n  A = 0\n}";
    const STRICT: &str = "enum Mode {\n  A = 0\n}";
    let cases = [
        (
            "declared",
            "package app\nimport dep.Mode\ninterface Old {\n signal s: Mode @10ms\n}\n",
            "Old",
            "New",
            "app/New/s",
            (0, "compatible"),
        ),
        // Renaming a service also removes it under its old name, which is
        // breaking without any change of the remote package.
        (
            "inline",
            "package app\nimport dep.Mode\nservice Old {\n signal s: Mode @10ms\n}\n",
            "service:app.Old",
            "service:app.New",
            "app/app.New/s",
            (1, "breaking"),
        ),
        (
            "nested",
            "package app\nimport dep.Mode\ninterface Old {\n signal s: Mode @10ms\n}\n\
             interface Outer {\n inner: Old\n}\n",
            "Old",
            "New",
            "app/New/s",
            (0, "compatible"),
        ),
    ];
    for (label, app, old_name, new_name, path, unchanged) in cases {
        let dir = TempDir::new(&format!("remote-rename-{label}"));
        let old = remote_mode_source(&dir, "old", app, OPEN);
        lock(&old);
        for (side, declaration, (code, verdict), closes) in [
            ("closed", STRICT, (1, "breaking"), true),
            ("same", OPEN, unchanged, false),
        ] {
            let new = remote_mode_source(&dir, side, &app.replace("Old", "New"), declaration);
            std::fs::copy(old.join("interfaces.lock"), new.join("interfaces.lock")).unwrap();
            let rename = format!("{old_name}={new_name}");
            let (locked, _, stderr) = ridl(&[
                "lock".as_ref(),
                new.as_os_str(),
                "--rename".as_ref(),
                rename.as_ref(),
            ]);
            assert_eq!(locked, 0, "{label}: {stderr}");
            let (actual, stdout, stderr) = ridl(&[
                "diff".as_ref(),
                old.as_os_str(),
                new.as_os_str(),
                "--format".as_ref(),
                "json".as_ref(),
            ]);
            assert_eq!(actual, code, "{label} {side}: {stdout}\n{stderr}");
            let report: serde_json::Value = serde_json::from_str(&stdout).unwrap();
            assert_eq!(report["verdict"], verdict, "{label} {side}: {report}");
            let closed: Vec<_> = report["changes"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|change| change["category"] == "enum_closed")
                .map(|change| change["path"].as_str().unwrap())
                .collect();
            let expected: &[&str] = if closes { &[path] } else { &[] };
            assert_eq!(closed, expected, "{label} {side}: {report}");
        }
    }
}

fn remote_flags_source(dir: &TempDir, side: &str, widened: bool) -> PathBuf {
    let root = dir.path().join(side);
    let vendor = root.join("vendor/dep");
    dir.write(
        &format!("{side}/vendor/dep/ridl.toml"),
        "[package]\nname = \"dep\"\nversion = \"1.0.0\"\n",
    );
    let extra = if widened { "  C = 32\n" } else { "" };
    dir.write(
        &format!("{side}/vendor/dep/types.typl"),
        &format!("package dep\nopen enumset Flags {{\n  A = 0\n  B = 31\n{extra}}}\n"),
    );
    dir.write(&format!("{side}/ridl.toml"),
        "[package]\nname = \"app\"\nversion = \"1.0.0\"\n[imports]\ndep = \"https://example.invalid/dep.tar\"\n");
    dir.write(
        &format!("{side}/app.typl"),
        "package app\nimport dep.Flags\nstruct Sample {\n flags: Flags\n}\n",
    );
    let lock = ridl_core::lock::Lockfile {
        entries: [(
            "https://example.invalid/dep.tar".into(),
            ridl_core::lock::LockEntry {
                sha256: "a".repeat(64),
                tree: Some(ridl_core::tree_hash(&vendor).unwrap()),
            },
        )]
        .into_iter()
        .collect(),
    };
    ridl_core::lock::write_lockfile(&root.join("ridl.lock"), &lock).unwrap();
    root
}

/// Build historical fixtures independently of baseline publication/recovery.
fn remote_inline_baseline(source: &Path, out: &Path, enriched: bool) {
    let output = ridlc::compile_workspace(&mut ridl_core::RidlDatabase::default(), source).unwrap();
    assert!(
        !output
            .diagnostics
            .iter()
            .any(|d| d.severity == ridl_core::Severity::Error)
    );
    let (remote, own): (Vec<_>, Vec<_>) = output
        .checked
        .iter()
        .map(|p| &p.ir)
        .partition(|p| ridlc::is_remote(p, &output.remote_units));
    std::fs::create_dir_all(out).unwrap();
    for package in &own {
        std::fs::write(
            out.join(format!("{}.ir.json", package.name)),
            ridl_ir::v2::to_json_pretty(package).unwrap(),
        )
        .unwrap();
    }
    if enriched {
        let context =
            ridlc::baseline_context::capture_context(&own, &remote, &output.remote_units).unwrap();
        ridlc::baseline_context::write_context(out, &context).unwrap();
    }
}

#[test]
fn remote_pin_only_inline_growth_exits_one_for_sources_and_enriched_baselines() {
    let dir = TempDir::new("remote-growth");
    let old = remote_inline_source(&dir, "old", false, true);
    let new = remote_inline_source(&dir, "new", true, true);
    let baseline = dir.path().join("baseline");
    remote_inline_baseline(&old, &baseline, true);
    let before = remote_input_inventory(dir.path());
    // SHA-256 of the fixture URL: only that cache entry could be accessed.
    let cache = ridl_core::Cache::user_default()
        .root
        .join("83d8e8e1b5362aa8d63beac38c539cc1aabdb41d0e7257a3fde21269afedfebd");
    let cache_before = remote_input_inventory(&cache);
    for old in [&old, &baseline] {
        let (code, stdout, stderr) = ridl(&[
            "diff".as_ref(),
            old.as_os_str(),
            new.as_os_str(),
            "--encoding".as_ref(),
            "podbuf".as_ref(),
            "--format".as_ref(),
            "json".as_ref(),
        ]);
        assert_eq!(
            code, 1,
            "remote growth breaks the consumer: {stdout}\n{stderr}"
        );
        let report: serde_json::Value = serde_json::from_str(&stdout).unwrap();
        assert_eq!(report["verdict"], "breaking");
        let changes = report["changes"].as_array().unwrap();
        assert_eq!(changes.len(), 1, "only the consumer changes: {report}");
        assert_eq!(changes[0]["category"], "podbuf_remote_inline_growth");
        assert_eq!(changes[0]["path"], "app/Sample/reading");
        assert_eq!(changes[0]["before"], "dep.Reading: 8");
        assert_eq!(changes[0]["after"], "dep.Reading: 16");
        let (code, stdout, stderr) = ridl(&["diff".as_ref(), old.as_os_str(), new.as_os_str()]);
        assert_eq!(code, 0, "{stderr}");
        assert!(stdout.starts_with("compatible\n"), "{stdout}");
        assert!(
            stdout.contains("podbuf_remote_inline_growth app/Sample/reading"),
            "{stdout}"
        );
    }
    assert_eq!(before, remote_input_inventory(dir.path()));
    assert_eq!(cache_before, remote_input_inventory(&cache));
}

#[test]
fn remote_pin_only_enum_set_widening_is_a_flatbuffers_and_proto3_break() {
    // Mutation: discard width changes returned by the remote comparison.
    let dir = TempDir::new("remote-enum-set-width");
    let old = remote_flags_source(&dir, "old", false);
    let new = remote_flags_source(&dir, "new", true);
    let baseline = dir.path().join("baseline");
    remote_inline_baseline(&old, &baseline, true);
    let legacy = dir.path().join("legacy");
    remote_inline_baseline(&old, &legacy, false);
    let before = remote_input_inventory(dir.path());
    let cache = ridl_core::Cache::user_default()
        .root
        .join("83d8e8e1b5362aa8d63beac38c539cc1aabdb41d0e7257a3fde21269afedfebd");
    let cache_before = remote_input_inventory(&cache);
    for old in [&old, &baseline] {
        let (code, stdout, stderr) = ridl(&[
            "diff".as_ref(),
            old.as_os_str(),
            new.as_os_str(),
            "--encoding".as_ref(),
            "flatbuffers".as_ref(),
            "--format".as_ref(),
            "json".as_ref(),
        ]);
        assert_eq!(code, 1, "{stdout}\n{stderr}");
        let report: serde_json::Value = serde_json::from_str(&stdout).unwrap();
        assert_eq!(report["verdict"], "breaking");
        let changes = report["changes"].as_array().unwrap();
        assert_eq!(changes.len(), 3, "{report}");
        for (category, before, after, verdict) in [
            (
                "flatbuffers_width_change",
                "dep.Flags: u32",
                "dep.Flags: u64",
                "breaking",
            ),
            (
                "proto3_width_change",
                "dep.Flags: uint32",
                "dep.Flags: uint64",
                "compatible",
            ),
            (
                "podbuf_remote_inline_growth",
                "dep.Flags: 4",
                "dep.Flags: 8",
                "compatible",
            ),
        ] {
            let matching: Vec<_> = changes
                .iter()
                .filter(|c| c["category"] == category)
                .collect();
            assert_eq!(matching.len(), 1, "{report}");
            assert_eq!(matching[0]["path"], "app/Sample/flags");
            assert_eq!(matching[0]["before"], before);
            assert_eq!(matching[0]["after"], after);
            assert_eq!(matching[0]["verdict"], verdict);
        }
        let (code, stdout, stderr) = ridl(&[
            "diff".as_ref(),
            old.as_os_str(),
            new.as_os_str(),
            "--encoding".as_ref(),
            "proto3".as_ref(),
        ]);
        assert_eq!(code, 1, "{stdout}\n{stderr}");
        let (code, stdout, stderr) = ridl(&["diff".as_ref(), old.as_os_str(), new.as_os_str()]);
        assert_eq!(code, 0, "{stdout}\n{stderr}");
    }
    let (code, stdout, stderr) = ridl(&[
        "diff".as_ref(),
        legacy.as_os_str(),
        new.as_os_str(),
        "--encoding".as_ref(),
        "flatbuffers".as_ref(),
        "--format".as_ref(),
        "json".as_ref(),
    ]);
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    let report: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert!(
        !report["changes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["category"] == "flatbuffers_width_change"),
        "{report}"
    );
    assert_eq!(before, remote_input_inventory(dir.path()));
    assert_eq!(cache_before, remote_input_inventory(&cache));
}

#[test]
fn remote_dropped_or_retyped_holder_exits_one_without_new_context() {
    let dir = TempDir::new("remote-holder-changed");
    let old = remote_inline_source(&dir, "old", false, true);
    for (side, reading, change) in [
        ("dropped", "", "decl_removed app/Sample/reading"),
        (
            "retyped",
            " reading: integer\n",
            "constraint_changed app/Sample",
        ),
    ] {
        let new = dir.path().join(side);
        dir.write(
            &format!("{side}/ridl.toml"),
            "[package]\nname = \"app\"\nversion = \"1.0.0\"\n",
        );
        dir.write(&format!("{side}/app.typl"), &format!(
            "package app\nstruct Sample {{\n{reading} sequence: integer [0..9223372036854775807]\n}}\n"
        ));
        let (code, stdout, stderr) = ridl(&[
            "diff".as_ref(),
            old.as_os_str(),
            new.as_os_str(),
            "--encoding".as_ref(),
            "podbuf".as_ref(),
        ]);
        assert_eq!(
            code, 1,
            "the consumer change is breaking: {stdout}\n{stderr}"
        );
        assert!(stdout.contains(change), "{stdout}");
        assert!(!stderr.contains("new context is missing"), "{stderr}");
    }
}

#[test]
fn remote_dropped_holder_with_grown_new_remote_exits_one_without_growth() {
    // Mutation: measure new remote heads for a dropped old consumer use.
    let dir = TempDir::new("remote-dropped-grown");
    let old = remote_inline_source(&dir, "old", false, true);
    let new = remote_inline_source(&dir, "new", true, true);
    let retained = "\nstruct Retained { readings: [Reading; 0..4] }\n";
    let old_source = std::fs::read_to_string(old.join("app.typl")).unwrap();
    dir.write("old/app.typl", &(old_source + retained));
    dir.write("new/app.typl", &format!("package app\nimport dep.Reading\nstruct Sample {{ sequence: integer [0..9223372036854775807] }}\n{retained}"));
    let (code, stdout, stderr) = ridl(&[
        "diff".as_ref(),
        old.as_os_str(),
        new.as_os_str(),
        "--encoding".as_ref(),
        "podbuf".as_ref(),
    ]);
    assert_eq!(code, 1, "{stdout}\n{stderr}");
    assert!(
        stdout.contains("decl_removed app/Sample/reading"),
        "{stdout}"
    );
    assert!(!stdout.contains("podbuf_remote_inline_growth"), "{stdout}");
}

#[test]
fn remote_legacy_inline_baseline_requires_historical_evidence() {
    let dir = TempDir::new("remote-legacy");
    let source = remote_inline_source(&dir, "source", false, true);
    let legacy = dir.path().join("legacy");
    let enriched = dir.path().join("enriched");
    remote_inline_baseline(&source, &legacy, false);
    remote_inline_baseline(&source, &enriched, true);
    let before = remote_input_inventory(dir.path());
    for (old, new, missing_side) in [
        (&legacy, &source, "old context is missing dep.Reading"),
        (&legacy, &enriched, "old context is missing dep.Reading"),
        (&legacy, &legacy, "old context is missing dep.Reading"),
        (&enriched, &legacy, "new context is missing dep.Reading"),
    ] {
        let (code, stdout, stderr) = ridl(&[
            "diff".as_ref(),
            old.as_os_str(),
            new.as_os_str(),
            "--encoding".as_ref(),
            "podbuf".as_ref(),
        ]);
        assert_eq!(
            code, 2,
            "missing historical context prevents judgment: {stdout}\n{stderr}"
        );
        assert!(stdout.is_empty(), "no complete report exists: {stdout}");
        assert!(
            stderr.contains(ridlc::baseline_context::CONTEXT_REMEDY),
            "the shared remedy text is missing: {stderr}"
        );
        for expected in [
            "app/Sample/reading",
            "dep.Reading",
            missing_side,
            "HISTORICAL_SOURCE --repair-context --out",
            "CURRENT_SOURCE --reset-history --out",
            "historical",
            "preserv",
        ] {
            assert!(stderr.contains(expected), "missing {expected}: {stderr}");
        }
        if missing_side.starts_with("new") {
            assert!(
                stderr.contains("candidate")
                    && stderr.contains("source path")
                    && stderr.contains("enriched snapshot directory"),
                "{stderr}"
            );
        }
    }
    assert_eq!(before, remote_input_inventory(dir.path()));
}

#[test]
fn remote_unchanged_enriched_baseline_exits_zero() {
    let dir = TempDir::new("remote-unchanged");
    let source = remote_inline_source(&dir, "source", false, true);
    let baseline = dir.path().join("baseline");
    remote_inline_baseline(&source, &baseline, true);
    let (code, stdout, stderr) = ridl(&[
        "diff".as_ref(),
        baseline.as_os_str(),
        source.as_os_str(),
        "--encoding".as_ref(),
        "podbuf".as_ref(),
    ]);
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(stdout, "identical\n");
}

#[test]
fn remote_context_is_not_required_without_podbuf_or_remote_uses() {
    let dir = TempDir::new("remote-negative");
    for inline in [false, true] {
        let source =
            remote_inline_source(&dir, if inline { "inline" } else { "local" }, false, inline);
        let baseline = source.with_extension("baseline");
        remote_inline_baseline(&source, &baseline, false);
        let mut args = vec!["diff".as_ref(), baseline.as_os_str(), source.as_os_str()];
        if !inline {
            args.extend([
                std::ffi::OsStr::new("--encoding"),
                std::ffi::OsStr::new("podbuf"),
            ]);
        }
        let (code, stdout, stderr) = ridl(&args);
        assert_eq!(code, 0, "{stderr}");
        assert_eq!(stdout, "identical\n");
    }
}

#[test]
fn remote_malformed_enriched_baseline_is_an_input_error() {
    let dir = TempDir::new("remote-malformed");
    let source = remote_inline_source(&dir, "source", false, true);
    let baseline = dir.path().join("baseline");
    remote_inline_baseline(&source, &baseline, true);
    std::fs::write(baseline.join("context.json"), "{broken").unwrap();
    let before = remote_input_inventory(dir.path());
    let (code, stdout, stderr) = ridl(&[
        "diff".as_ref(),
        baseline.as_os_str(),
        source.as_os_str(),
        "--encoding".as_ref(),
        "podbuf".as_ref(),
    ]);
    assert_eq!(code, 2, "{stdout}\n{stderr}");
    assert!(stdout.is_empty());
    assert!(stderr.contains("context.json"), "{stderr}");
    assert_eq!(before, remote_input_inventory(dir.path()));
}

#[test]
fn widened_received_constraint_exits_one() {
    let dir = TempDir::new("received-constraint");
    let source = "package app\ntype S: integer [0..100]\ninterface I { signal read: S @10ms }\n";
    let old = dir.write("old.ridl", source);
    let new = dir.write("new.ridl", &source.replace("100", "200"));
    let (code, stdout, stderr) = ridl(&["diff".as_ref(), old.as_os_str(), new.as_os_str()]);
    assert_eq!(code, 1, "{stdout}\n{stderr}");
    assert!(
        stdout.contains("[breaking] constraint_changed app/S"),
        "{stdout}"
    );
}

fn remote_constraint_source(dir: &TempDir, side: &str, max: u32, received: bool) -> PathBuf {
    let root = remote_flags_source(dir, side, false);
    dir.write(
        &format!("{side}/vendor/dep/types.typl"),
        &format!("package dep\ntype S: integer [0..{max}]\n"),
    );
    let interaction = if received {
        "signal value: S @10ms"
    } else {
        "command value(v: S)"
    };
    dir.write(
        &format!("{side}/app.ridl"),
        &format!("package app\nimport dep.S\ninterface I {{ {interaction} }}\n"),
    );
    std::fs::remove_file(root.join("app.typl")).unwrap();
    let mut lock = ridl_core::lock::read_lockfile(&root.join("ridl.lock"))
        .0
        .unwrap();
    lock.entries.values_mut().next().unwrap().tree =
        Some(ridl_core::tree_hash(&root.join("vendor/dep")).unwrap());
    ridl_core::lock::write_lockfile(&root.join("ridl.lock"), &lock).unwrap();
    root
}

fn remote_constraint_comparison(received: bool, narrowed: bool) {
    let dir = TempDir::new("remote-constraint");
    let (a, b) = if narrowed { (200, 100) } else { (100, 200) };
    let old = remote_constraint_source(&dir, "old", a, received);
    let new = remote_constraint_source(&dir, "new", b, received);
    let baseline = dir.path().join("baseline");
    remote_inline_baseline(&old, &baseline, true);
    let legacy = dir.path().join("legacy");
    remote_inline_baseline(&old, &legacy, false);
    let mut results = Vec::new();
    for old in [&old, &baseline] {
        let (code, stdout, stderr) = ridl(&[
            "diff".as_ref(),
            old.as_os_str(),
            new.as_os_str(),
            "--format".as_ref(),
            "json".as_ref(),
        ]);
        eprintln!("remote received={received} narrowed={narrowed}: exit={code} {stdout} {stderr}");
        results.push((code, stdout));
    }
    for (code, stdout) in results {
        let report: serde_json::Value = serde_json::from_str(&stdout).unwrap();
        let changes = report["changes"].as_array().unwrap();
        assert_eq!(changes.len(), 1, "{report}");
        assert_eq!(code, i32::from(received || narrowed), "{report}");
        assert_eq!(changes[0]["category"], "constraint_changed");
        assert_eq!(changes[0]["path"], "app/I/value");
        assert_eq!(
            changes[0]["verdict"],
            if received || narrowed {
                "breaking"
            } else {
                "compatible"
            }
        );
        assert!(
            changes[0]["before"]
                .as_str()
                .unwrap()
                .starts_with("dep.S: ")
        );
        assert!(changes[0]["after"].as_str().unwrap().starts_with("dep.S: "));
    }
    let (code, stdout, stderr) = ridl(&[
        "diff".as_ref(),
        legacy.as_os_str(),
        new.as_os_str(),
        "--format".as_ref(),
        "json".as_ref(),
    ]);
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    let report: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert!(report["changes"].as_array().unwrap().is_empty(), "{report}");
}

#[test]
fn remote_constraint_widening_received() {
    remote_constraint_comparison(true, false);
}

#[test]
fn remote_constraint_widening_send_only() {
    remote_constraint_comparison(false, false);
}

#[test]
fn remote_constraint_narrowing_received() {
    remote_constraint_comparison(true, true);
}

#[test]
fn remote_constraint_narrowing_send_only() {
    remote_constraint_comparison(false, true);
}

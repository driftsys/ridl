//! Integration tests for the `<unit>.catalogs` files `ridl baseline` publishes
//! beside the snapshots: the catalog hash of the baseline being published,
//! then the earlier hashes a consumer built against still works with, back to
//! the last history restart.

mod remote_support;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use remote_support::{COMMON_UNIT, Stub, unit_tar};

/// A unique directory under the system temp dir, removed on drop.
struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let mut path = std::env::temp_dir();
        path.push(format!(
            "ridl-catalog-chain-{label}-{}-{}",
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

/// The unit of the one package every fixture declares.
const UNIT: &str = "veh.cluster";

/// Writes `source` as the workspace's one source file and records its
/// interface numbers with plain `ridl lock`, since `ridl baseline` refuses a
/// provisional number (RIDL-411).
fn set_source(dir: &TempDir, source: &str) -> PathBuf {
    dir.write("ridl.toml", MANIFEST);
    dir.write("cluster.ridl", source);
    let root = dir.path().to_path_buf();
    let (code, _, stderr) = ridl(&["lock".as_ref(), root.as_os_str()]);
    assert_eq!(code, 0, "the fixture's lock is allocated: {stderr}");
    root
}

/// Runs `ridl baseline` on `root`, returning `(exit_code, stderr)`.
fn baseline(root: &Path) -> (i32, String) {
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);
    (code, stderr)
}

/// Runs `ridl baseline` on `root` and asserts that it publishes.
fn publish(root: &Path) {
    let (code, stderr) = baseline(root);
    assert_eq!(code, 0, "the baseline publishes: {stderr}");
}

fn baseline_dir(root: &Path) -> PathBuf {
    root.join(".ridl").join("baseline")
}

/// The hash lines of the published `<UNIT>.catalogs`, newest first.
fn history_lines(root: &Path) -> Vec<String> {
    history_lines_of(root, UNIT)
}

/// The hash lines of the published `<unit>.catalogs`, newest first.
fn history_lines_of(root: &Path, unit: &str) -> Vec<String> {
    let path = baseline_dir(root).join(format!("{unit}.catalogs"));
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|err| panic!("read {}: {err}", path.display()));
    text.lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(str::to_string)
        .collect()
}

/// Builds `root` with `--emit catalog` into `out`, runs `ridl describe` on
/// `<unit>.catalog.binfb`, and returns the descriptor's `hash` as lowercase
/// hex.
fn describe_hash(root: &Path, out: &Path, unit: &str) -> String {
    let (code, _, stderr) = ridl(&[
        "build".as_ref(),
        root.as_os_str(),
        "--out-dir".as_ref(),
        out.as_os_str(),
        "--emit".as_ref(),
        "catalog".as_ref(),
    ]);
    assert_eq!(code, 0, "the catalog builds: {stderr}");
    let file = out.join(format!("{unit}.catalog.binfb"));
    let (code, stdout, stderr) = ridl(&["describe".as_ref(), file.as_os_str()]);
    assert_eq!(code, 0, "the descriptor is described: {stderr}");
    let json: serde_json::Value = serde_json::from_str(&stdout).expect("stdout is JSON");
    json["hash"]
        .as_array()
        .expect("the descriptor has a hash array")
        .iter()
        .map(|byte| format!("{:02x}", byte.as_u64().expect("a hash byte is a number")))
        .collect()
}

const BASE: &str = "package veh.cluster
type Speed: km/h [0.0..250.0 step 0.5]
type DoorState: integer [0..1]
interface VehicleStatus {
  signal currentSpeed: Speed @10ms
  event doorOpened: DoorState @[100ms..1s]
}
";

/// `BASE` with one event appended: a compatible change.
const APPENDED: &str = "package veh.cluster
type Speed: km/h [0.0..250.0 step 0.5]
type DoorState: integer [0..1]
interface VehicleStatus {
  signal currentSpeed: Speed @10ms
  event doorOpened: DoorState @[100ms..1s]
  event doorClosed: DoorState @[100ms..1s]
}
";

/// `BASE` with the signal's payload type changed: a breaking change.
const RETYPED: &str = "package veh.cluster
type Speed: km/h [0.0..250.0 step 0.5]
type DoorState: integer [0..1]
interface VehicleStatus {
  signal currentSpeed: DoorState @10ms
  event doorOpened: DoorState @[100ms..1s]
}
";

/// `BASE` with `doorOpened` deleted and no `reserved` tombstone: refused at
/// publication (RIDL-408).
const BARE_REMOVAL: &str = "package veh.cluster
type Speed: km/h [0.0..250.0 step 0.5]
type DoorState: integer [0..1]
interface VehicleStatus {
  signal currentSpeed: Speed @10ms
}
";

/// `BASE` with the event's payload a struct that names the standard type
/// `Timestamp`, so the catalog reaches a declaration of `ridl.std`.
const NAMES_A_STANDARD_TYPE: &str = "package veh.cluster
type Speed: km/h [0.0..250.0 step 0.5]
struct DoorReport {
  observedAt: Timestamp
  open: boolean
}
interface VehicleStatus {
  signal currentSpeed: Speed @10ms
  event doorOpened: DoorReport @[100ms..1s]
}
";

/// A package that declares types only, so its unit has no interface shape.
const TYPES_ONLY: &str = "package veh.cluster
type Speed: km/h [0.0..250.0 step 0.5]
";

#[test]
fn a_baseline_with_byte_order_marks_is_read_and_rewritten_without_them() {
    let dir = TempDir::new("byte-order-mark");
    let out = TempDir::new("byte-order-mark-out");
    let root = set_source(&dir, BASE);
    publish(&root);
    let hashes = history_lines(&root);
    let published = baseline_dir(&root);
    let snapshot = published.join("veh.cluster.ir.json");
    for path in [
        &snapshot,
        &published.join("context.json"),
        &published.join("veh.cluster.catalogs"),
    ] {
        let body = std::fs::read_to_string(path).unwrap();
        std::fs::write(path, format!("\u{feff}{body}")).unwrap();
    }
    let (code, _, stderr) = ridl(&["check".as_ref(), root.as_os_str()]);
    assert_eq!(code, 0, "{stderr}");
    for side in [&snapshot, &published] {
        let (code, stdout, stderr) = ridl(&["diff".as_ref(), side.as_os_str(), root.as_os_str()]);
        assert_eq!(code, 0, "{stderr}");
        assert_eq!(stdout.trim(), "identical");
    }
    set_source(&dir, APPENDED);
    build_catalog(&root, out.path());
    assert_eq!(compatible_of(out.path(), UNIT), hashes);
    publish(&root);
    assert_eq!(&history_lines(&root)[1..], hashes);
    for file in std::fs::read_dir(published).unwrap() {
        let text = std::fs::read_to_string(file.unwrap().path()).unwrap();
        assert!(!text.starts_with('\u{feff}'));
    }
}

#[test]
fn directory_diff_ignores_a_malformed_catalog_history() {
    let dir = TempDir::new("diff-history");
    let root = set_source(&dir, BASE);
    publish(&root);
    let published = baseline_dir(&root);
    std::fs::write(
        published.join("veh.cluster.catalogs"),
        "# header\nbad hash\n",
    )
    .unwrap();
    let (code, stdout, stderr) = ridl(&["diff".as_ref(), published.as_os_str(), root.as_os_str()]);
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(stdout.trim(), "identical");
}

#[test]
fn a_history_with_only_a_byte_order_mark_is_empty_for_build_and_baseline() {
    let dir = TempDir::new("empty-history");
    let out = TempDir::new("empty-history-out");
    let root = set_source(&dir, BASE);
    publish(&root);
    let history = baseline_dir(&root).join("veh.cluster.catalogs");
    std::fs::write(&history, "\u{feff}").unwrap();
    set_source(&dir, APPENDED);
    build_catalog(&root, out.path());
    assert!(compatible_of(out.path(), UNIT).is_empty());
    assert_eq!(std::fs::read_to_string(history).unwrap(), "\u{feff}");
    publish(&root);
    assert_eq!(
        history_lines(&root),
        [hex_of_bytes(&describe(out.path(), UNIT)["hash"])]
    );
}

#[cfg(unix)]
#[test]
fn repair_preserves_the_mode_of_a_snapshot_with_a_byte_order_mark() {
    use std::os::unix::fs::PermissionsExt;

    let dir = TempDir::new("repair-mode");
    let root = set_source(&dir, BASE);
    publish(&root);
    let path = baseline_dir(&root).join("veh.cluster.ir.json");
    let body = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, format!("\u{feff}{body}")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700)).unwrap();
    let (code, _, stderr) = ridl(&[
        "baseline".as_ref(),
        "--repair-context".as_ref(),
        root.as_os_str(),
    ]);
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(
        std::fs::metadata(path).unwrap().permissions().mode() & 0o777,
        0o700
    );
}

#[test]
fn repair_removes_only_the_leading_byte_order_mark_from_the_snapshot() {
    let dir = TempDir::new("repair-mark");
    let root = set_source(&dir, BASE);
    publish(&root);
    let path = baseline_dir(&root).join("veh.cluster.ir.json");
    let body = std::fs::read_to_string(&path)
        .unwrap()
        .replace('\n', "\r\n");
    let marked = format!("\u{feff}{body}");
    std::fs::write(&path, &marked).unwrap();
    let (code, _, stderr) = ridl(&[
        "baseline".as_ref(),
        "--repair-context".as_ref(),
        root.as_os_str(),
    ]);
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(std::fs::read_to_string(path).unwrap(), body);
    let backup = root.join(".ridl/baseline.previous.1/veh.cluster.ir.json");
    assert_eq!(std::fs::read_to_string(backup).unwrap(), marked);
}

#[test]
fn the_first_publication_records_the_catalog_hash() {
    let dir = TempDir::new("first");
    let out = TempDir::new("first-out");
    let root = set_source(&dir, BASE);
    publish(&root);
    assert_eq!(
        history_lines(&root),
        vec![describe_hash(&root, out.path(), UNIT)]
    );
}

#[test]
fn a_compatible_publication_carries_the_earlier_hash_over() {
    let dir = TempDir::new("compatible");
    let out = TempDir::new("compatible-out");
    let root = set_source(&dir, BASE);
    publish(&root);
    let old_hash = describe_hash(&root, out.path(), UNIT);
    set_source(&dir, APPENDED);
    publish(&root);
    let new_hash = describe_hash(&root, out.path(), UNIT);
    assert_ne!(new_hash, old_hash, "the appended event changes the catalog");
    assert_eq!(history_lines(&root), vec![new_hash, old_hash]);
}

#[test]
fn a_breaking_publication_restarts_the_chain() {
    let dir = TempDir::new("breaking");
    let out = TempDir::new("breaking-out");
    let root = set_source(&dir, BASE);
    publish(&root);
    set_source(&dir, RETYPED);
    publish(&root);
    let new_hash = describe_hash(&root, out.path(), UNIT);
    assert_eq!(history_lines(&root), vec![new_hash]);
}

#[test]
fn a_hash_is_never_written_twice() {
    let dir = TempDir::new("identical");
    let out = TempDir::new("identical-out");
    let root = set_source(&dir, BASE);
    publish(&root);
    let old_hash = describe_hash(&root, out.path(), UNIT);
    set_source(&dir, APPENDED);
    publish(&root);
    // Published again with no change: the verdict is identical, the earlier
    // hashes are carried, and the new hash, already first in the replaced
    // file, is not listed a second time.
    publish(&root);
    let new_hash = describe_hash(&root, out.path(), UNIT);
    assert_eq!(history_lines(&root), vec![new_hash, old_hash]);
}

#[test]
fn a_replaced_baseline_without_a_history_file_starts_a_chain() {
    let dir = TempDir::new("no-history");
    let out = TempDir::new("no-history-out");
    let root = set_source(&dir, BASE);
    publish(&root);
    std::fs::remove_file(baseline_dir(&root).join(format!("{UNIT}.catalogs")))
        .expect("remove the published history");
    set_source(&dir, APPENDED);
    publish(&root);
    let new_hash = describe_hash(&root, out.path(), UNIT);
    assert_eq!(history_lines(&root), vec![new_hash]);
}

#[test]
fn a_unit_without_a_shape_gets_no_file() {
    let dir = TempDir::new("no-shape");
    let root = set_source(&dir, TYPES_ONLY);
    publish(&root);
    let names: Vec<String> = std::fs::read_dir(baseline_dir(&root))
        .expect("the baseline directory exists")
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert!(
        names.iter().any(|name| name.ends_with(".ir.json")),
        "the snapshot is published: {names:?}"
    );
    assert!(
        !names.iter().any(|name| name.ends_with(".catalogs")),
        "no history file is published: {names:?}"
    );
}

#[test]
fn a_stale_catalogs_file_is_removed() {
    let dir = TempDir::new("stale");
    let root = set_source(&dir, BASE);
    publish(&root);
    let baseline = baseline_dir(&root);
    std::fs::write(
        baseline.join("gone.catalogs"),
        format!("{}\n", "00".repeat(32)),
    )
    .expect("write a stale history file");
    publish(&root);
    assert!(!baseline.join("gone.catalogs").exists());
    assert!(baseline.join(format!("{UNIT}.catalogs")).exists());
}

#[test]
fn a_refused_publication_writes_no_history() {
    let dir = TempDir::new("refused");
    let root = set_source(&dir, BASE);
    publish(&root);
    let path = baseline_dir(&root).join(format!("{UNIT}.catalogs"));
    let before = std::fs::read(&path).expect("read the published history");
    set_source(&dir, BARE_REMOVAL);
    let (code, stderr) = baseline(&root);
    assert_eq!(code, 1, "the bare removal is refused: {stderr}");
    assert!(stderr.contains("RIDL-408"), "{stderr}");
    assert_eq!(
        std::fs::read(&path).expect("read the history again"),
        before
    );
}

#[test]
fn an_unreadable_history_file_refuses_the_publication() {
    let dir = TempDir::new("unreadable");
    let root = set_source(&dir, BASE);
    publish(&root);
    let published = baseline_dir(&root);
    let snapshot = published.join(format!("{UNIT}.ir.json"));
    let snapshot_before = std::fs::read(&snapshot).expect("read the published snapshot");
    std::fs::write(published.join(format!("{UNIT}.catalogs")), "garbage\n")
        .expect("overwrite the published history");
    // A breaking change: the earlier hashes are not carried, and the file is
    // still read, so it still refuses the publication.
    set_source(&dir, RETYPED);
    let (code, stderr) = baseline(&root);
    assert_eq!(code, 2, "an unreadable history is an error: {stderr}");
    assert!(stderr.contains(".catalogs"), "{stderr}");
    assert_eq!(
        std::fs::read(&snapshot).expect("read the snapshot again"),
        snapshot_before,
        "the snapshot is not replaced"
    );
    assert!(
        !root.join(".ridl").join(".baseline.staging").exists(),
        "the staging directory is removed"
    );
}

/// A history path that is not a readable file (here a directory) is an error
/// other than a missing file: the build fails with exit 2, and the
/// publication is refused with exit 2 and the staging directory is removed.
#[test]
fn a_history_path_that_cannot_be_read_refuses_the_publication() {
    let dir = TempDir::new("history-is-a-directory");
    let out = TempDir::new("history-is-a-directory-out");
    let root = set_source(&dir, BASE);
    publish(&root);
    let history = baseline_dir(&root).join(format!("{UNIT}.catalogs"));
    std::fs::remove_file(&history).expect("remove the published history");
    std::fs::create_dir(&history).expect("put a directory in its place");
    set_source(&dir, APPENDED);
    let (code, stderr) = build(&root, out.path(), "catalog");
    assert_eq!(code, 2, "an unreadable history fails the build: {stderr}");
    assert!(
        !stderr.contains("could not be computed"),
        "the cause is reported once, by name: {stderr}"
    );
    assert!(
        stderr.contains(&history.display().to_string()),
        "stderr names the file: {stderr}"
    );
    let (code, stderr) = baseline(&root);
    assert_eq!(code, 2, "an unreadable history is an error: {stderr}");
    assert!(
        stderr.contains(&history.display().to_string()),
        "stderr names the file: {stderr}"
    );
    assert!(
        !root.join(".ridl").join(".baseline.staging").exists(),
        "the staging directory is removed"
    );
}

#[test]
fn a_catalog_that_names_a_standard_type_records_the_built_hash() {
    let dir = TempDir::new("std");
    let out = TempDir::new("std-out");
    let root = set_source(&dir, NAMES_A_STANDARD_TYPE);
    publish(&root);
    assert_eq!(
        history_lines(&root),
        vec![describe_hash(&root, out.path(), UNIT)]
    );
}

/// `NAMES_A_STANDARD_TYPE` with a second `Timestamp` field appended to the
/// struct: a compatible change to a type that reaches `ridl.std`.
const NAMES_A_STANDARD_TYPE_TWICE: &str = "package veh.cluster
type Speed: km/h [0.0..250.0 step 0.5]
struct DoorReport {
  observedAt: Timestamp
  open: boolean
  closedAt: Timestamp
}
interface VehicleStatus {
  signal currentSpeed: Speed @10ms
  event doorOpened: DoorReport @[100ms..1s]
}
";

/// A catalog that reaches `ridl.std` is compared and hashed with the
/// standard package in scope, at publication and at build time: the
/// published tree lists nothing, a compatible change lists the baseline, and
/// the chain is carried at the second publication.
#[test]
fn a_chain_that_reaches_a_standard_type_is_carried() {
    let dir = TempDir::new("std-chain");
    let first = TempDir::new("std-chain-first");
    let second = TempDir::new("std-chain-second");
    let published_tree = TempDir::new("std-chain-published");
    let changed_tree = TempDir::new("std-chain-changed");
    let republished_tree = TempDir::new("std-chain-republished");
    let root = set_source(&dir, NAMES_A_STANDARD_TYPE);
    publish(&root);
    let first_hash = describe_hash(&root, first.path(), UNIT);
    build_catalog(&root, published_tree.path());
    assert_eq!(
        compatible_of(published_tree.path(), UNIT),
        Vec::<String>::new(),
        "the published tree lists nothing"
    );
    set_source(&dir, NAMES_A_STANDARD_TYPE_TWICE);
    build_catalog(&root, changed_tree.path());
    assert_eq!(
        compatible_of(changed_tree.path(), UNIT),
        vec![first_hash.clone()],
        "the compatible change lists the baseline"
    );
    publish(&root);
    let second_hash = describe_hash(&root, second.path(), UNIT);
    assert_eq!(history_lines(&root), vec![second_hash, first_hash.clone()]);
    build_catalog(&root, republished_tree.path());
    assert_eq!(
        compatible_of(republished_tree.path(), UNIT),
        vec![first_hash]
    );
}

/// `BASE` with a type that no interface reaches.
const BASE_WITH_UNREACHED: &str = "package veh.cluster
type Speed: km/h [0.0..250.0 step 0.5]
type DoorState: integer [0..1]
type Unreached: integer [0..9]
interface VehicleStatus {
  signal currentSpeed: Speed @10ms
  event doorOpened: DoorState @[100ms..1s]
}
";

/// `APPENDED` with a type that no interface reaches.
const APPENDED_WITH_UNREACHED: &str = "package veh.cluster
type Speed: km/h [0.0..250.0 step 0.5]
type DoorState: integer [0..1]
type Unreached: integer [0..9]
interface VehicleStatus {
  signal currentSpeed: Speed @10ms
  event doorOpened: DoorState @[100ms..1s]
  event doorClosed: DoorState @[100ms..1s]
}
";

/// Removing a declaration no interface reaches is a breaking change of the
/// unit, but it leaves the catalog hash as published: the catalog did not
/// change, so the chain is carried at build time and at publication.
#[test]
fn an_unchanged_catalog_carries_the_chain_whatever_the_verdict() {
    let dir = TempDir::new("unchanged-catalog");
    let first = TempDir::new("unchanged-catalog-first");
    let second = TempDir::new("unchanged-catalog-second");
    let out = TempDir::new("unchanged-catalog-out");
    let root = set_source(&dir, BASE_WITH_UNREACHED);
    publish(&root);
    let first_hash = describe_hash(&root, first.path(), UNIT);
    set_source(&dir, APPENDED_WITH_UNREACHED);
    publish(&root);
    let second_hash = describe_hash(&root, second.path(), UNIT);

    set_source(&dir, APPENDED);
    build_catalog(&root, out.path());
    assert_eq!(
        hex_of_bytes(&describe(out.path(), UNIT)["hash"]),
        second_hash,
        "the removal leaves the catalog hash as published"
    );
    assert_eq!(
        compatible_of(out.path(), UNIT),
        vec![first_hash.clone()],
        "the build carries the chain"
    );
    publish(&root);
    assert_eq!(
        history_lines(&root),
        vec![second_hash, first_hash],
        "the publication carries the chain"
    );
}

/// An opening that leaves the catalog hash as published carries the chain.
#[test]
fn opening_an_enum_that_no_interface_reaches_carries_the_chain() {
    let dir = TempDir::new("unreached-opening");
    let with = |source: &str, keyword: &str| format!("{source}{keyword}enum Mode {{ A = 1 }}\n");
    let root = set_source(&dir, &with(BASE, ""));
    publish(&root);
    set_source(&dir, &with(APPENDED, ""));
    publish(&root);
    let before = history_lines(&root);
    assert_eq!(before.len(), 2);
    set_source(&dir, &with(APPENDED, "open "));
    publish(&root);
    assert_eq!(history_lines(&root), before);
}

/// A two-unit workspace: `veh.cluster` with `cluster_source` and `veh.body`
/// with `body_source`.
fn write_two_units(dir: &TempDir, cluster_source: &str, body_source: &str) -> PathBuf {
    dir.write(
        "ridl.toml",
        "[workspace]\nmembers = [\"cluster\", \"body\"]\n",
    );
    dir.write("cluster/ridl.toml", MANIFEST);
    dir.write("cluster/cluster.ridl", cluster_source);
    dir.write(
        "body/ridl.toml",
        "[package]\nname = \"veh.body\"\nversion = \"1.0.0\"\n",
    );
    dir.write("body/body.ridl", body_source);
    let root = dir.path().to_path_buf();
    lock(&root);
    root
}

const BODY: &str = "package veh.body
type Level: integer [0..100]
interface Lights {
  signal level: Level @10ms
}
";

/// `BODY` with one signal appended: a compatible change.
const BODY_APPENDED: &str = "package veh.body
type Level: integer [0..100]
interface Lights {
  signal level: Level @10ms
  signal dimmed: Level @10ms
}
";

/// Each unit is judged by its own verdict: a breaking change in one unit
/// restarts that unit's chain and leaves the other unit's chain carried, at
/// build time and at publication.
#[test]
fn a_break_in_one_unit_leaves_the_other_chain_carried() {
    let dir = TempDir::new("two-units");
    let before = TempDir::new("two-units-before");
    let out = TempDir::new("two-units-out");
    let after = TempDir::new("two-units-after");
    let root = write_two_units(&dir, BASE, BODY);
    publish(&root);
    let body_hash = describe_hash(&root, before.path(), "veh.body");

    write_two_units(&dir, RETYPED, BODY_APPENDED);
    build_catalog(&root, out.path());
    assert_eq!(
        compatible_of(out.path(), UNIT),
        Vec::<String>::new(),
        "the broken unit lists nothing"
    );
    assert_eq!(
        compatible_of(out.path(), "veh.body"),
        vec![body_hash.clone()],
        "the compatible unit lists its baseline"
    );

    publish(&root);
    let cluster_hash = describe_hash(&root, after.path(), UNIT);
    let new_body_hash = hex_of_bytes(&describe(after.path(), "veh.body")["hash"]);
    assert_eq!(history_lines(&root), vec![cluster_hash]);
    assert_eq!(
        history_lines_of(&root, "veh.body"),
        vec![new_body_hash, body_hash]
    );
}

#[test]
fn a_history_of_a_unit_with_no_published_snapshot_is_not_carried() {
    let dir = TempDir::new("unpublished-unit");
    let out = TempDir::new("unpublished-unit-out");
    dir.write(
        "common/ridl.toml",
        "[package]\nname = \"veh.common\"\nversion = \"1.0.0\"\n",
    );
    dir.write(
        "common/common.typl",
        "package veh.common\ntype Speed: km/h [0.0..250.0 step 0.5]\n",
    );
    dir.write("ridl.toml", "[workspace]\nmembers = [\"common\"]\n");
    let root = dir.path().to_path_buf();
    publish(&root);
    // A history left under the name of a unit the published baseline does
    // not hold.
    let marker = "ab".repeat(32);
    std::fs::write(
        baseline_dir(&root).join(format!("{UNIT}.catalogs")),
        format!("{marker}\n"),
    )
    .expect("write the leftover history");

    // The unit is added: every change is an addition, a compatible verdict.
    dir.write(
        "ridl.toml",
        "[workspace]\nmembers = [\"common\", \"cluster\"]\n",
    );
    dir.write("cluster/ridl.toml", MANIFEST);
    dir.write("cluster/cluster.ridl", BASE);
    let (code, _, stderr) = ridl(&["lock".as_ref(), root.as_os_str()]);
    assert_eq!(code, 0, "the added unit's lock is allocated: {stderr}");
    publish(&root);

    let hash = describe_hash(&root, out.path(), UNIT);
    assert_eq!(history_lines(&root), vec![hash]);
}

/// A history left under the name of a unit the published baseline holds no
/// snapshot of is never carried, so it is not read: a malformed one does not
/// refuse the publication.
#[test]
fn a_malformed_history_of_a_unit_with_no_published_snapshot_is_not_read() {
    let dir = TempDir::new("unpublished-unit-malformed");
    let out = TempDir::new("unpublished-unit-malformed-out");
    dir.write(
        "common/ridl.toml",
        "[package]\nname = \"veh.common\"\nversion = \"1.0.0\"\n",
    );
    dir.write(
        "common/common.typl",
        "package veh.common\ntype Speed: km/h [0.0..250.0 step 0.5]\n",
    );
    dir.write("ridl.toml", "[workspace]\nmembers = [\"common\"]\n");
    let root = dir.path().to_path_buf();
    publish(&root);
    std::fs::write(
        baseline_dir(&root).join(format!("{UNIT}.catalogs")),
        "garbage\n",
    )
    .expect("write the malformed leftover history");

    dir.write(
        "ridl.toml",
        "[workspace]\nmembers = [\"common\", \"cluster\"]\n",
    );
    dir.write("cluster/ridl.toml", MANIFEST);
    dir.write("cluster/cluster.ridl", BASE);
    lock(&root);
    publish(&root);

    let hash = describe_hash(&root, out.path(), UNIT);
    assert_eq!(history_lines(&root), vec![hash]);
}

// ==========================================================================
// What `ridl build` writes from the chain
// ==========================================================================

/// Runs `ridl build` on `root` into `out` with `--emit <emits>`, returning
/// `(exit_code, stderr)`.
fn build(root: &Path, out: &Path, emits: &str) -> (i32, String) {
    let (code, _, stderr) = ridl(&[
        "build".as_ref(),
        root.as_os_str(),
        "--out-dir".as_ref(),
        out.as_os_str(),
        "--emit".as_ref(),
        emits.as_ref(),
    ]);
    (code, stderr)
}

/// Runs `ridl build --emit catalog` on `root` into `out` and asserts that it
/// exits 0.
fn build_catalog(root: &Path, out: &Path) {
    let (code, stderr) = build(root, out, "catalog");
    assert_eq!(code, 0, "the catalog builds: {stderr}");
}

/// `ridl describe` of `out/<unit>.catalog.binfb`.
fn describe(out: &Path, unit: &str) -> serde_json::Value {
    let file = out.join(format!("{unit}.catalog.binfb"));
    let (code, stdout, stderr) = ridl(&["describe".as_ref(), file.as_os_str()]);
    assert_eq!(code, 0, "the descriptor is described: {stderr}");
    serde_json::from_str(&stdout).expect("stdout is JSON")
}

fn hex_of_bytes(bytes: &serde_json::Value) -> String {
    bytes
        .as_array()
        .expect("a hash is an array of bytes")
        .iter()
        .map(|byte| format!("{:02x}", byte.as_u64().expect("a hash byte is a number")))
        .collect()
}

/// The `compatible` hashes of the descriptor `out/<unit>.catalog.binfb`, as
/// lowercase hex, in the descriptor's order.
fn compatible_of(out: &Path, unit: &str) -> Vec<String> {
    describe(out, unit)["compatible"]
        .as_array()
        .expect("the descriptor has a compatible array")
        .iter()
        .map(hex_of_bytes)
        .collect()
}

/// The `catalog.compatible` hashes of the codegen model `out/<pkg>.codegen.json`,
/// as lowercase hex, in the model's order. The model serializes a byte
/// string as standard base64.
fn model_compatible_of(out: &Path, pkg: &str) -> Vec<String> {
    let path = out.join(format!("{pkg}.codegen.json"));
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|err| panic!("read {}: {err}", path.display()));
    let json: serde_json::Value = serde_json::from_str(&text).expect("the model is JSON");
    json["catalog"]["compatible"]
        .as_array()
        .expect("the model's catalog has a compatible array")
        .iter()
        .map(|hash| base64_to_hex(hash.as_str().expect("a model hash is a base64 string")))
        .collect()
}

/// Decodes standard base64 with `=` padding into lowercase hex.
fn base64_to_hex(text: &str) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut bytes = Vec::new();
    let mut buffer: u32 = 0;
    let mut bits = 0;
    for symbol in text.bytes().filter(|symbol| *symbol != b'=') {
        let value = ALPHABET
            .iter()
            .position(|candidate| *candidate == symbol)
            .expect("a base64 symbol") as u32;
        buffer = (buffer << 6) | value;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            bytes.push(((buffer >> bits) & 0xff) as u8);
        }
    }
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[test]
fn a_build_after_a_compatible_change_lists_the_baseline_hash() {
    let dir = TempDir::new("build-compatible");
    let before = TempDir::new("build-compatible-before");
    let out = TempDir::new("build-compatible-out");
    let root = set_source(&dir, BASE);
    publish(&root);
    let baseline_hash = describe_hash(&root, before.path(), UNIT);
    set_source(&dir, APPENDED);
    let (code, stderr) = build(&root, out.path(), "catalog,codegen-model");
    assert_eq!(code, 0, "the build succeeds: {stderr}");
    assert_eq!(compatible_of(out.path(), UNIT), vec![baseline_hash.clone()]);
    assert_eq!(model_compatible_of(out.path(), UNIT), vec![baseline_hash]);
}

#[test]
fn a_build_after_a_breaking_change_lists_nothing() {
    let dir = TempDir::new("build-breaking");
    let out = TempDir::new("build-breaking-out");
    let root = set_source(&dir, BASE);
    publish(&root);
    set_source(&dir, APPENDED);
    publish(&root);
    assert_eq!(history_lines(&root).len(), 2, "the chain holds two hashes");
    set_source(&dir, RETYPED);
    build_catalog(&root, out.path());
    assert_eq!(compatible_of(out.path(), UNIT), Vec::<String>::new());
}

#[test]
fn a_build_with_no_baseline_lists_nothing() {
    let dir = TempDir::new("build-no-baseline");
    let out = TempDir::new("build-no-baseline-out");
    let root = set_source(&dir, BASE);
    build_catalog(&root, out.path());
    assert_eq!(compatible_of(out.path(), UNIT), Vec::<String>::new());
}

#[test]
fn an_empty_baseline_directory_is_no_baseline() {
    let dir = TempDir::new("build-empty-baseline");
    let out = TempDir::new("build-empty-baseline-out");
    let root = set_source(&dir, BASE);
    std::fs::create_dir_all(baseline_dir(&root)).expect("create the empty baseline directory");
    let (code, stderr) = build(&root, out.path(), "catalog");
    assert_eq!(code, 0, "an empty directory is no baseline: {stderr}");
    assert_eq!(compatible_of(out.path(), UNIT), Vec::<String>::new());
}

/// A directory with no snapshot is no baseline, so a history file in it is
/// not read: there is no earlier baseline for the hashes to name.
#[test]
fn a_history_file_without_a_snapshot_is_not_read() {
    let dir = TempDir::new("build-history-no-snapshot");
    let out = TempDir::new("build-history-no-snapshot-out");
    let root = set_source(&dir, BASE);
    std::fs::create_dir_all(baseline_dir(&root)).expect("create the baseline directory");
    std::fs::write(
        baseline_dir(&root).join(format!("{UNIT}.catalogs")),
        format!("{}\n", "ab".repeat(32)),
    )
    .expect("write the stray history");
    let (code, stderr) = build(&root, out.path(), "catalog");
    assert_eq!(
        code, 0,
        "a directory with no snapshot is no baseline: {stderr}"
    );
    assert_eq!(compatible_of(out.path(), UNIT), Vec::<String>::new());
}

#[test]
fn the_current_hash_is_never_listed() {
    let dir = TempDir::new("build-current");
    let before = TempDir::new("build-current-before");
    let out = TempDir::new("build-current-out");
    let root = set_source(&dir, BASE);
    publish(&root);
    let older_hash = describe_hash(&root, before.path(), UNIT);
    set_source(&dir, APPENDED);
    publish(&root);
    // The tree is the published baseline: the file's first hash is the
    // current one, and the list holds the earlier one only.
    build_catalog(&root, out.path());
    assert_eq!(compatible_of(out.path(), UNIT), vec![older_hash]);
}

#[test]
fn a_baseline_that_cannot_be_loaded_fails_the_build() {
    let dir = TempDir::new("build-unloadable");
    let out = TempDir::new("build-unloadable-out");
    let root = set_source(&dir, BASE);
    publish(&root);
    let snapshot = baseline_dir(&root).join(format!("{UNIT}.ir.json"));
    std::fs::write(&snapshot, "{").expect("damage the snapshot");
    let (code, stderr) = build(&root, out.path(), "catalog");
    assert_eq!(code, 2, "stderr:\n{stderr}");
    assert!(
        stderr.contains(&snapshot.display().to_string()),
        "stderr names the snapshot:\n{stderr}"
    );
}

#[test]
fn a_malformed_history_file_fails_the_build() {
    let dir = TempDir::new("build-malformed-history");
    let out = TempDir::new("build-malformed-history-out");
    let root = set_source(&dir, BASE);
    publish(&root);
    let history = baseline_dir(&root).join(format!("{UNIT}.catalogs"));
    std::fs::write(&history, "garbage\n").expect("damage the history");
    let (code, stderr) = build(&root, out.path(), "catalog");
    assert_eq!(code, 2, "stderr:\n{stderr}");
    assert!(
        stderr.contains(&history.display().to_string())
            && stderr.contains("line 1")
            && stderr.contains("start the unit's chain again"),
        "stderr names the file, the line and the repair:\n{stderr}"
    );
}

/// The list is carried, never hashed: the same tree built with a chain
/// behind it and with none has the same catalog hash.
#[test]
fn the_compatible_list_does_not_feed_the_hash() {
    let dir = TempDir::new("build-hash-independent");
    let with_chain = TempDir::new("build-hash-independent-with");
    let without_chain = TempDir::new("build-hash-independent-without");
    let root = set_source(&dir, BASE);
    publish(&root);
    set_source(&dir, APPENDED);
    build_catalog(&root, with_chain.path());
    assert_eq!(
        compatible_of(with_chain.path(), UNIT).len(),
        1,
        "the first build lists the baseline"
    );
    std::fs::remove_dir_all(baseline_dir(&root)).expect("remove the baseline");
    build_catalog(&root, without_chain.path());
    assert_eq!(
        compatible_of(without_chain.path(), UNIT),
        Vec::<String>::new()
    );
    assert_eq!(
        hex_of_bytes(&describe(with_chain.path(), UNIT)["hash"]),
        hex_of_bytes(&describe(without_chain.path(), UNIT)["hash"])
    );
}

/// An IR dump carries no list, so the build does not read the baseline: a
/// damaged one fails a catalog build and not an `ir-json` one.
#[test]
fn an_ir_dump_build_reads_no_baseline() {
    let dir = TempDir::new("build-ir-dump");
    let out = TempDir::new("build-ir-dump-out");
    let root = set_source(&dir, BASE);
    publish(&root);
    std::fs::write(baseline_dir(&root).join(format!("{UNIT}.ir.json")), "{")
        .expect("damage the snapshot");
    let (code, stderr) = build(&root, out.path(), "ir-json");
    assert_eq!(code, 0, "stderr:\n{stderr}");
}

/// `APPENDED` with a second event appended: a compatible change on top of a
/// compatible change.
const APPENDED_TWICE: &str = "package veh.cluster
type Speed: km/h [0.0..250.0 step 0.5]
type DoorState: integer [0..1]
interface VehicleStatus {
  signal currentSpeed: Speed @10ms
  event doorOpened: DoorState @[100ms..1s]
  event doorClosed: DoorState @[100ms..1s]
  event doorLocked: DoorState @[100ms..1s]
}
";

/// Runs `ridl lock` on `root` and asserts that it allocates.
fn lock(root: &Path) {
    let (code, _, stderr) = ridl(&["lock".as_ref(), root.as_os_str()]);
    assert_eq!(code, 0, "the lock is allocated: {stderr}");
}

/// A history file for a unit the baseline holds no snapshot of is not read
/// at build time either: the baseline holds other units, so it is a
/// baseline, and the stray file still names no earlier baseline of this unit.
#[test]
fn a_stray_history_for_a_unit_with_no_snapshot_is_not_listed() {
    let dir = TempDir::new("build-stray-history");
    let out = TempDir::new("build-stray-history-out");
    dir.write(
        "common/ridl.toml",
        "[package]\nname = \"veh.common\"\nversion = \"1.0.0\"\n",
    );
    dir.write(
        "common/common.typl",
        "package veh.common\ntype Speed: km/h [0.0..250.0 step 0.5]\n",
    );
    dir.write("ridl.toml", "[workspace]\nmembers = [\"common\"]\n");
    let root = dir.path().to_path_buf();
    publish(&root);
    std::fs::write(
        baseline_dir(&root).join(format!("{UNIT}.catalogs")),
        format!("{}\n", "ab".repeat(32)),
    )
    .expect("write the stray history");

    // The unit is added: every change is an addition, a compatible verdict.
    dir.write(
        "ridl.toml",
        "[workspace]\nmembers = [\"common\", \"cluster\"]\n",
    );
    dir.write("cluster/ridl.toml", MANIFEST);
    dir.write("cluster/cluster.ridl", BASE);
    lock(&root);
    build_catalog(&root, out.path());
    assert_eq!(compatible_of(out.path(), UNIT), Vec::<String>::new());
}

/// The list is keyed by unit, not by package: a sub-package of the unit gets
/// the unit's list in its codegen model, and another shaped unit with no
/// history gets an empty list in its descriptor and its model.
#[test]
fn the_list_is_keyed_by_unit() {
    let dir = TempDir::new("build-keyed-by-unit");
    let before = TempDir::new("build-keyed-by-unit-before");
    let out = TempDir::new("build-keyed-by-unit-out");
    dir.write(
        "ridl.toml",
        "[workspace]\nmembers = [\"cluster\", \"body\"]\n",
    );
    dir.write("cluster/ridl.toml", MANIFEST);
    dir.write("cluster/cluster.ridl", BASE);
    dir.write(
        "cluster/doors/doors.ridl",
        "package veh.cluster.doors
type Count: integer [0..4]
interface Doors {
  signal open: Count @100ms
}
",
    );
    dir.write(
        "body/ridl.toml",
        "[package]\nname = \"veh.body\"\nversion = \"1.0.0\"\n",
    );
    dir.write(
        "body/body.ridl",
        "package veh.body
type Level: integer [0..100]
interface Lights {
  signal level: Level @10ms
}
",
    );
    let root = dir.path().to_path_buf();
    lock(&root);
    publish(&root);
    let cluster_hash = describe_hash(&root, before.path(), UNIT);
    // The second unit keeps its snapshot and loses its history.
    std::fs::remove_file(baseline_dir(&root).join("veh.body.catalogs"))
        .expect("remove the second unit's history");

    dir.write("cluster/cluster.ridl", APPENDED);
    let (code, stderr) = build(&root, out.path(), "catalog,codegen-model");
    assert_eq!(code, 0, "the build succeeds: {stderr}");
    assert_eq!(
        compatible_of(out.path(), UNIT),
        vec![cluster_hash.clone()],
        "the unit's descriptor"
    );
    assert_eq!(
        compatible_of(out.path(), "veh.body"),
        Vec::<String>::new(),
        "the other unit's descriptor"
    );
    assert_eq!(
        model_compatible_of(out.path(), UNIT),
        vec![cluster_hash.clone()],
        "the unit's package"
    );
    assert_eq!(
        model_compatible_of(out.path(), "veh.cluster.doors"),
        vec![cluster_hash],
        "the unit's sub-package"
    );
    assert_eq!(
        model_compatible_of(out.path(), "veh.body"),
        Vec::<String>::new(),
        "the other unit's package"
    );
}

/// A chain of three lists the two earlier hashes newest first, the order of
/// the history file, in the descriptor and in the codegen model.
#[test]
fn a_list_of_several_hashes_is_newest_first() {
    let dir = TempDir::new("build-chain-of-three");
    let first = TempDir::new("build-chain-of-three-first");
    let second = TempDir::new("build-chain-of-three-second");
    let out = TempDir::new("build-chain-of-three-out");
    let root = set_source(&dir, BASE);
    publish(&root);
    let first_hash = describe_hash(&root, first.path(), UNIT);
    set_source(&dir, APPENDED);
    publish(&root);
    let second_hash = describe_hash(&root, second.path(), UNIT);
    set_source(&dir, APPENDED_TWICE);
    publish(&root);
    let (code, stderr) = build(&root, out.path(), "catalog,codegen-model");
    assert_eq!(code, 0, "the build succeeds: {stderr}");
    let expected = vec![second_hash, first_hash];
    assert_eq!(compatible_of(out.path(), UNIT), expected, "the descriptor");
    assert_eq!(
        model_compatible_of(out.path(), UNIT),
        expected,
        "the codegen model"
    );
}

/// A plugin generates code, so a build with a plugin and an IR dump alone
/// carries the list and reads the baseline: a damaged one fails that build
/// with exit 2 before the plugin is resolved, where a build with no plugin
/// does not read it.
#[test]
fn a_build_with_a_plugin_reads_the_baseline() {
    let dir = TempDir::new("build-plugin-gate");
    let out = TempDir::new("build-plugin-gate-out");
    let root = set_source(&dir, BASE);
    publish(&root);
    let snapshot = baseline_dir(&root).join(format!("{UNIT}.ir.json"));
    std::fs::write(&snapshot, "{").expect("damage the snapshot");
    let (code, _, stderr) = ridl(&[
        "build".as_ref(),
        root.as_os_str(),
        "--out-dir".as_ref(),
        out.path().as_os_str(),
        "--emit".as_ref(),
        "ir-json".as_ref(),
        "--plugin".as_ref(),
        "no-such-language-for-this-test".as_ref(),
    ]);
    assert_eq!(code, 2, "stderr:\n{stderr}");
    assert!(
        stderr.contains(&snapshot.display().to_string()),
        "stderr names the snapshot:\n{stderr}"
    );
}

/// A build with an error diagnostic reports the diagnostic and exits 1, as
/// it does with no baseline: the published chain is not an error source.
#[test]
fn a_build_with_a_source_error_reports_the_error() {
    let dir = TempDir::new("build-source-error");
    let out = TempDir::new("build-source-error-out");
    let root = set_source(&dir, BASE);
    publish(&root);
    dir.write(
        "cluster.ridl",
        "package veh.cluster
type Speed: km/h [0.0..250.0 step 0.5]
interface VehicleStatus {
  signal currentSpeed: Missing @10ms
}
",
    );
    let (code, stderr) = build(&root, out.path(), "catalog");
    assert_eq!(code, 1, "stderr:\n{stderr}");
    assert!(
        stderr.contains("Missing"),
        "stderr names the error:\n{stderr}"
    );
}

/// The error gate comes before the chain is read: a build with an error
/// diagnostic exits 1 even when the published history file is malformed,
/// which would otherwise fail the build with exit 2.
#[test]
fn a_build_with_a_source_error_does_not_read_the_history() {
    let dir = TempDir::new("build-source-error-malformed");
    let out = TempDir::new("build-source-error-malformed-out");
    let root = set_source(&dir, BASE);
    publish(&root);
    let history = baseline_dir(&root).join(format!("{UNIT}.catalogs"));
    std::fs::write(&history, "garbage\n").expect("damage the history");
    dir.write(
        "cluster.ridl",
        "package veh.cluster
type Speed: km/h [0.0..250.0 step 0.5]
interface VehicleStatus {
  signal currentSpeed: Missing @10ms
}
",
    );
    let (code, stderr) = build(&root, out.path(), "catalog");
    assert_eq!(code, 1, "stderr:\n{stderr}");
    assert!(
        stderr.contains("Missing"),
        "stderr names the error:\n{stderr}"
    );
    assert!(
        !stderr.contains(".catalogs"),
        "stderr does not name the history file:\n{stderr}"
    );
}

/// Only the first hash of the history carries the chain whatever the
/// verdict. A tree whose catalog hash is an older hash of the history, here
/// the source returned to `BASE` after `APPENDED` was published, is a
/// breaking change from the baseline, so its list is empty.
#[test]
fn only_the_head_of_the_history_carries_the_chain() {
    let dir = TempDir::new("build-older-hash");
    let first = TempDir::new("build-older-hash-first");
    let out = TempDir::new("build-older-hash-out");
    let root = set_source(&dir, BASE);
    publish(&root);
    let base_hash = describe_hash(&root, first.path(), UNIT);
    set_source(&dir, APPENDED);
    publish(&root);
    assert_eq!(history_lines(&root).len(), 2, "the chain holds two hashes");
    set_source(&dir, BASE);
    build_catalog(&root, out.path());
    assert_eq!(
        hex_of_bytes(&describe(out.path(), UNIT)["hash"]),
        base_hash,
        "the tree has the older hash of the history"
    );
    assert_eq!(compatible_of(out.path(), UNIT), Vec::<String>::new());
}

/// A struct with one required field: the payload of `STRUCT_WITH_OPTIONAL`
/// before its optional field is added.
const STRUCT_BASE: &str = "package veh.cluster
struct DoorReport {
  open: boolean
}
interface VehicleStatus {
  event doorOpened: DoorReport @[100ms..1s]
}
";

/// `STRUCT_BASE` with an optional field appended to the struct: a compatible
/// change. Removing the field again is a breaking change that no publication
/// check refuses.
const STRUCT_WITH_OPTIONAL: &str = "package veh.cluster
struct DoorReport {
  open: boolean
  ajar: boolean?
}
interface VehicleStatus {
  event doorOpened: DoorReport @[100ms..1s]
}
";

/// At publication too, only the first hash of the history carries the chain
/// whatever the verdict. Removing the optional field returns the catalog to
/// an older hash of the history, and the removal is breaking, so the chain
/// starts again from that hash alone.
#[test]
fn a_publication_back_to_an_older_hash_restarts_the_chain() {
    let dir = TempDir::new("publish-older-hash");
    let first = TempDir::new("publish-older-hash-first");
    let second = TempDir::new("publish-older-hash-second");
    let root = set_source(&dir, STRUCT_BASE);
    publish(&root);
    let first_hash = describe_hash(&root, first.path(), UNIT);
    set_source(&dir, STRUCT_WITH_OPTIONAL);
    publish(&root);
    let second_hash = describe_hash(&root, second.path(), UNIT);
    assert_eq!(
        history_lines(&root),
        vec![second_hash, first_hash.clone()],
        "the optional field is a compatible change"
    );
    set_source(&dir, STRUCT_BASE);
    publish(&root);
    assert_eq!(history_lines(&root), vec![first_hash]);
}

/// With neither history file there is no history to carry, so a build
/// does not load the snapshots: a snapshot that cannot be parsed does not
/// fail it.
#[test]
fn a_baseline_with_no_history_file_is_not_loaded_by_a_build() {
    let dir = TempDir::new("build-no-history");
    let out = TempDir::new("build-no-history-out");
    let root = set_source(&dir, BASE);
    publish(&root);
    let baseline = baseline_dir(&root);
    for suffix in ["catalogs", "interfaces"] {
        std::fs::remove_file(baseline.join(format!("{UNIT}.{suffix}"))).expect("remove a history");
    }
    std::fs::write(baseline.join(format!("{UNIT}.ir.json")), "{").expect("damage the snapshot");
    let (code, stderr) = build(&root, out.path(), "catalog");
    assert_eq!(code, 0, "the build never loads the snapshot: {stderr}");
    assert_eq!(compatible_of(out.path(), UNIT), Vec::<String>::new());
}

/// A workspace that names `[imports]` gets a note that a unit's list covers
/// the workspace's own packages only, when there is a history to carry. The
/// remote unit is generated but gets no catalog of its own.
#[test]
fn a_workspace_with_imports_gets_a_note_beside_the_list() {
    let dir = TempDir::new("build-imports-note");
    let out = TempDir::new("build-imports-note-out");
    let home = TempDir::new("build-imports-note-home");
    let root = set_source(&dir, BASE);
    publish(&root);
    let (code, stderr) = frozen_catalog_build(&root, out.path(), home.path());
    assert_eq!(code, 0, "no imports, no failure: {stderr}");
    assert!(
        !stderr.contains("[imports]"),
        "no note without imports: {stderr}"
    );
    let _stub = pin_remote_unit(&dir, &root, home.path());
    let (code, stderr) = frozen_catalog_build(&root, out.path(), home.path());
    assert_eq!(code, 0, "the unit is read from the cache: {stderr}");
    assert!(
        stderr.contains("note: the workspace names `[imports]`"),
        "the note is printed: {stderr}"
    );
    assert!(
        out.path().join(format!("{UNIT}.catalog.binfb")).is_file(),
        "the workspace's own unit gets a catalog"
    );
    assert!(
        !out.path().join("veh.common.catalog.binfb").exists(),
        "the remote unit gets none"
    );
}

/// Pins `veh.common` to a local stub in the manifest of `root`, beside the
/// fixture's `[package]`, and fetches the unit once with a non-frozen
/// `ridl check` whose cache is `home/.ridl/cache`, so that a frozen build
/// after it reads the cache. The stub is returned so that it outlives the
/// test's builds.
fn pin_remote_unit(dir: &TempDir, root: &Path, home: &Path) -> Stub {
    let stub = Stub::serving(unit_tar(COMMON_UNIT));
    dir.write(
        "ridl.toml",
        &format!(
            "{MANIFEST}\n[imports]\n\"veh.common\" = \"{}\"\n",
            stub.url()
        ),
    );
    let (code, _, stderr) = remote_support::ridl(root, home, &["check"]);
    assert_eq!(code, 0, "the unit is fetched and pinned: {stderr}");
    assert_eq!(stub.hits(), 1, "one fetch");
    stub
}

/// Runs a frozen `ridl build --emit catalog` on `root`, with the cache under
/// `home`, returning `(exit_code, stderr)`.
fn frozen_catalog_build(root: &Path, out: &Path, home: &Path) -> (i32, String) {
    let (code, _, stderr) = remote_support::ridl(
        root,
        home,
        &[
            "build",
            root.to_str().unwrap(),
            "--out-dir",
            out.to_str().unwrap(),
            "--emit",
            "catalog",
            "--frozen",
        ],
    );
    (code, stderr)
}

/// The note is printed once a list is computed, so a baseline that cannot be
/// loaded fails the build before it.
#[test]
fn a_workspace_with_imports_and_an_unloadable_baseline_gets_no_note() {
    let dir = TempDir::new("build-imports-bad-baseline");
    let out = TempDir::new("build-imports-bad-baseline-out");
    let home = TempDir::new("build-imports-bad-baseline-home");
    let root = set_source(&dir, BASE);
    publish(&root);
    let _stub = pin_remote_unit(&dir, &root, home.path());
    std::fs::write(baseline_dir(&root).join(format!("{UNIT}.ir.json")), "{")
        .expect("damage the snapshot");
    let (code, stderr) = frozen_catalog_build(&root, out.path(), home.path());
    assert_eq!(code, 2, "the baseline fails the build: {stderr}");
    assert!(!stderr.contains("note: the workspace names"), "{stderr}");
}

/// A unit with no published package gets no list, so no list is computed and
/// there is no note. The pinned URL has no `ridl.lock` entry, so the frozen
/// build fails on MANI-103, offline, with no note either way.
#[test]
fn a_workspace_with_imports_and_no_list_gets_no_note() {
    let dir = TempDir::new("build-imports-no-list");
    let out = TempDir::new("build-imports-no-list-out");
    let home = TempDir::new("build-imports-no-list-home");
    let root = set_source(&dir, BASE);
    publish(&root);
    dir.write(
        "ridl.toml",
        "[package]\nname = \"veh.other\"\nversion = \"1.0.0\"\n\n[imports]\n\"other.dep\" = \"https://registry.example.com/other/dep@v1.0.0\"\n",
    );
    dir.write("cluster.ridl", &BASE.replace("veh.cluster", "veh.other"));
    let (code, stderr) = frozen_catalog_build(&root, out.path(), home.path());
    assert_eq!(
        code, 1,
        "the missing lockfile entry fails the build: {stderr}"
    );
    assert!(stderr.contains("MANI-103"), "{stderr}");
    assert!(!stderr.contains("note: the workspace names"), "{stderr}");
}

/// The compatible catalogs are computed before any lint level is applied, so a
/// baseline that cannot be loaded is reported (exit 2) even when the
/// workspace also draws a lint at `deny`, which alone would exit 1.
#[test]
fn a_baseline_that_cannot_be_loaded_is_reported_before_a_deny_level_applies() {
    let dir = TempDir::new("build-deny-after-baseline");
    let out = TempDir::new("build-deny-after-baseline-out");
    // A signal with no timing draws `missing-timing`.
    let root = set_source(&dir, &BASE.replace(" @10ms", ""));
    dir.write(
        "ridl.toml",
        &format!("{MANIFEST}\n[lints]\nmissing-timing = \"deny\"\n"),
    );
    let (code, stderr) = build(&root, out.path(), "catalog");
    assert_eq!(code, 1, "the lint at deny alone exits 1: {stderr}");
    assert!(stderr.contains("RIDL-100"), "{stderr}");

    dir.write(
        &format!(".ridl/baseline/{UNIT}.ir.json"),
        "this is not an IR snapshot",
    );
    dir.write(
        &format!(".ridl/baseline/{UNIT}.catalogs"),
        &format!("{}\n", "ab".repeat(32)),
    );
    let (code, stderr) = build(&root, out.path(), "catalog");
    assert_eq!(code, 2, "the baseline error wins over the lint: {stderr}");
    assert!(stderr.contains("ir.json"), "{stderr}");
    assert!(!stderr.contains("RIDL-100"), "{stderr}");
}

/// (driftsys/ridl#808) A published history whose first hash is not the hash
/// recomputed from the published snapshots does not describe those snapshots,
/// so the chain restarts instead of carrying hashes that may reach past a
/// breaking change. The verdict here is identical, which used to carry the
/// whole file.
#[test]
fn a_publication_restarts_a_chain_whose_head_does_not_match_the_snapshots() {
    let dir = TempDir::new("head-mismatch-publish");
    let out = TempDir::new("head-mismatch-publish-out");
    let root = set_source(&dir, BASE);
    publish(&root);
    let hash = describe_hash(&root, out.path(), UNIT);
    // A hand edit: a head that no published snapshot produces, with an
    // earlier hash behind it.
    std::fs::write(
        baseline_dir(&root).join(format!("{UNIT}.catalogs")),
        format!("{}\n{}\n", "ab".repeat(32), "cd".repeat(32)),
    )
    .expect("overwrite the published history");

    publish(&root);

    assert_eq!(
        history_lines(&root),
        vec![hash],
        "the chain restarts from the one new hash"
    );
}

/// (driftsys/ridl#808) The same rule on the build side: a published history
/// whose first hash is not the hash recomputed from the published snapshots
/// carries nothing into the catalog descriptor and the codegen model.
#[test]
fn a_build_lists_nothing_when_the_chain_head_does_not_match_the_snapshots() {
    let dir = TempDir::new("head-mismatch-build");
    let out = TempDir::new("head-mismatch-build-out");
    let root = set_source(&dir, BASE);
    publish(&root);
    std::fs::write(
        baseline_dir(&root).join(format!("{UNIT}.catalogs")),
        format!("{}\n{}\n", "ab".repeat(32), "cd".repeat(32)),
    )
    .expect("overwrite the published history");

    set_source(&dir, APPENDED);
    let (code, stderr) = build(&root, out.path(), "catalog,codegen-model");

    assert_eq!(code, 0, "the build succeeds: {stderr}");
    assert!(
        compatible_of(out.path(), UNIT).is_empty(),
        "the descriptor lists nothing: {:?}",
        compatible_of(out.path(), UNIT)
    );
    assert!(
        model_compatible_of(out.path(), UNIT).is_empty(),
        "the model lists nothing"
    );
}

/// (driftsys/ridl#808) A `ridl build` whose workspace names `[imports]` and
/// whose unit list comes out empty still gets the note, so an empty list is
/// explained rather than silent. The list is emptied here by a head that does
/// not describe the published snapshots.
#[test]
fn a_build_with_imports_and_an_empty_list_still_gets_the_note() {
    let dir = TempDir::new("imports-empty-list");
    let out = TempDir::new("imports-empty-list-out");
    let home = TempDir::new("imports-empty-list-home");
    let root = set_source(&dir, BASE);
    publish(&root);
    std::fs::write(
        baseline_dir(&root).join(format!("{UNIT}.catalogs")),
        format!("{}\n", "ab".repeat(32)),
    )
    .expect("overwrite the published history");
    let _stub = pin_remote_unit(&dir, &root, home.path());

    let (code, stderr) = frozen_catalog_build(&root, out.path(), home.path());

    assert_eq!(code, 0, "{stderr}");
    assert!(
        stderr.contains("note: the workspace names `[imports]`"),
        "the empty list is explained: {stderr}"
    );
}

// ==========================================================================
// History judgments cover every encoding
// ==========================================================================

/// `MANIFEST` with a `rust` backend table that lists `podbuf`.
const PODBUF_MANIFEST: &str = "[package]\nname = \"veh.cluster\"\nversion = \"1.0.0\"\n\n\
                               [backend.rust]\nencodings = [\"podbuf\"]\n";

/// `Reading` held inline by `Bounds`, the payload of the interface's signal.
const INLINE_BASE: &str = "package veh.cluster
type Level: integer [0..100]
type Wide: integer [0..9223372036854775807]
struct Reading {
  value: Level
}
struct Bounds {
  range: Reading
  limit: Level
}
interface Sensors {
  signal bounds: Bounds @10ms
}
";

/// `INLINE_BASE` with an eight-byte field appended to `Reading`: the field
/// does not fit inside the old head, so it is a podbuf break
/// (`podbuf_inline_append`) and compatible under every other encoding.
const INLINE_GROWN: &str = "package veh.cluster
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
interface Sensors {
  signal bounds: Bounds @10ms
}
";

/// `INLINE_BASE` with a one-byte field appended to `Reading`: the field fits
/// in the pad bytes of the old head, so it is compatible under podbuf too.
const INLINE_IN_PADS: &str = "package veh.cluster
type Level: integer [0..100]
type Wide: integer [0..9223372036854775807]
struct Reading {
  value: Level
  quality: Level
}
struct Bounds {
  range: Reading
  limit: Level
}
interface Sensors {
  signal bounds: Bounds @10ms
}
";

/// Writes `manifest` and `source` as the workspace and records its interface
/// numbers with plain `ridl lock`.
fn set_workspace(dir: &TempDir, manifest: &str, source: &str) -> PathBuf {
    dir.write("ridl.toml", manifest);
    dir.write("cluster.ridl", source);
    let root = dir.path().to_path_buf();
    let (code, _, stderr) = ridl(&["lock".as_ref(), root.as_os_str()]);
    assert_eq!(code, 0, "the fixture's lock is allocated: {stderr}");
    root
}

/// Publishes `INLINE_BASE` under `manifest`, changes the source to `edited`,
/// and returns `(baseline_hash, built_compatible, published_history,
/// new_hash)`: the hash published first, the `compatible` list `ridl build`
/// writes for the edit, the history `ridl baseline` then publishes, and the
/// hash of the edit.
fn judge_edit(
    label: &str,
    manifest: &str,
    edited: &str,
) -> (String, Vec<String>, Vec<String>, String) {
    let dir = TempDir::new(label);
    let first = TempDir::new(&format!("{label}-first"));
    let out = TempDir::new(&format!("{label}-out"));
    let root = set_workspace(&dir, manifest, INLINE_BASE);
    publish(&root);
    let baseline_hash = describe_hash(&root, first.path(), UNIT);
    set_workspace(&dir, manifest, edited);
    build_catalog(&root, out.path());
    let built = compatible_of(out.path(), UNIT);
    let new_hash = hex_of_bytes(&describe(out.path(), UNIT)["hash"]);
    assert_ne!(new_hash, baseline_hash, "the edit changes the catalog");
    publish(&root);
    (baseline_hash, built, history_lines(&root), new_hash)
}

/// Under `[backend.rust] encodings = ["podbuf"]`, a field appended to a struct
/// held inline that does not fit inside the old head is a podbuf break, so
/// `ridl build` lists no earlier catalog and `ridl baseline` restarts the
/// chain.
#[test]
fn a_podbuf_break_ends_the_history_when_the_manifest_lists_podbuf() {
    let (_, built, history, new_hash) = judge_edit("podbuf-break", PODBUF_MANIFEST, INLINE_GROWN);
    assert_eq!(built, Vec::<String>::new(), "ridl build lists nothing");
    assert_eq!(history, vec![new_hash], "ridl baseline restarts the chain");
}

/// History judges the break regardless of the manifest.
#[test]
fn the_same_append_ends_the_history_without_podbuf() {
    let (_, built, history, new_hash) = judge_edit("no-podbuf", MANIFEST, INLINE_GROWN);
    assert!(built.is_empty());
    assert_eq!(history, vec![new_hash]);
}

/// Under podbuf, an appended field that fits in the pad bytes of the old head
/// is not a podbuf break, so both commands carry the chain.
#[test]
fn an_append_that_fits_in_the_pads_carries_the_history_under_podbuf() {
    let (baseline_hash, built, history, new_hash) =
        judge_edit("podbuf-pads", PODBUF_MANIFEST, INLINE_IN_PADS);
    assert_eq!(
        built,
        vec![baseline_hash.clone()],
        "ridl build carries the chain"
    );
    assert_eq!(
        history,
        vec![new_hash, baseline_hash],
        "ridl baseline carries the chain"
    );
}

/// `MANIFEST` with three backend tables, `podbuf` listed only in the middle
/// one in name order (`a`, `c`, `rust`).
const PODBUF_IN_MIDDLE_TABLE_MANIFEST: &str = "[package]\nname = \"veh.cluster\"\nversion = \"1.0.0\"\n\n\
                                               [backend.a]\nencodings = [\"proto3\"]\n\n\
                                               [backend.c]\nencodings = [\"podbuf\"]\n\n\
                                               [backend.rust]\nencodings = [\"flatbuffers\"]\n";

/// `MANIFEST` with one backend table that lists `flatbuffers` only.
const FLATBUFFERS_MANIFEST: &str = "[package]\nname = \"veh.cluster\"\nversion = \"1.0.0\"\n\n\
                                    [backend.rust]\nencodings = [\"flatbuffers\"]\n";

/// A podbuf break ends history even with several backend tables.
#[test]
fn podbuf_in_any_backend_table_ends_the_history() {
    let (_, built, history, new_hash) = judge_edit(
        "podbuf-middle-table",
        PODBUF_IN_MIDDLE_TABLE_MANIFEST,
        INLINE_GROWN,
    );
    assert_eq!(built, Vec::<String>::new(), "ridl build lists nothing");
    assert_eq!(history, vec![new_hash], "ridl baseline restarts the chain");
}

/// History judges the break regardless of the manifest.
#[test]
fn a_table_without_podbuf_still_ends_the_history() {
    let (_, built, history, new_hash) =
        judge_edit("flatbuffers-only", FLATBUFFERS_MANIFEST, INLINE_GROWN);
    assert!(built.is_empty());
    assert_eq!(history, vec![new_hash]);
}

/// A manifest change that lists podbuf does not hide a podbuf break.
#[test]
fn the_step_from_a_baseline_published_before_podbuf_is_judged_under_podbuf() {
    let dir = TempDir::new("before-podbuf");
    let out = TempDir::new("before-podbuf-out");
    let root = set_workspace(&dir, MANIFEST, INLINE_BASE);
    publish(&root);
    set_workspace(&dir, PODBUF_MANIFEST, INLINE_GROWN);
    build_catalog(&root, out.path());
    assert_eq!(
        compatible_of(out.path(), UNIT),
        Vec::<String>::new(),
        "ridl build lists nothing"
    );
    let new_hash = hex_of_bytes(&describe(out.path(), UNIT)["hash"]);
    publish(&root);
    assert_eq!(
        history_lines(&root),
        vec![new_hash],
        "ridl baseline restarts the chain"
    );
}

/// `INLINE_GROWN` with one event appended to the interface: compatible under
/// every encoding.
const INLINE_GROWN_APPENDED: &str = "package veh.cluster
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
interface Sensors {
  signal bounds: Bounds @10ms
  event alarm: Level @[100ms..1s]
}
";

/// A podbuf break ends the history even before podbuf is listed.
#[test]
fn hashes_before_a_podbuf_break_are_discarded_even_without_podbuf_listed() {
    let dir = TempDir::new("carried-before-podbuf");
    let first = TempDir::new("carried-before-podbuf-first");
    let second = TempDir::new("carried-before-podbuf-second");
    let out = TempDir::new("carried-before-podbuf-out");
    let root = set_workspace(&dir, MANIFEST, INLINE_BASE);
    publish(&root);
    let base_hash = describe_hash(&root, first.path(), UNIT);
    set_workspace(&dir, MANIFEST, INLINE_GROWN);
    publish(&root);
    let grown_hash = describe_hash(&root, second.path(), UNIT);
    assert_ne!(base_hash, grown_hash);
    assert_eq!(history_lines(&root), std::slice::from_ref(&grown_hash));
    set_workspace(&dir, PODBUF_MANIFEST, INLINE_GROWN_APPENDED);
    build_catalog(&root, out.path());
    assert_eq!(
        compatible_of(out.path(), UNIT),
        std::slice::from_ref(&grown_hash),
        "only the hash after the break is carried"
    );
    let new_hash = hex_of_bytes(&describe(out.path(), UNIT)["hash"]);
    publish(&root);
    assert_eq!(history_lines(&root), vec![new_hash, grown_hash]);
}

/// A two-unit workspace whose root manifest lists `podbuf`: `veh.cluster`
/// with `cluster_source` and `veh.body` with `body_source`.
fn write_two_units_podbuf(dir: &TempDir, cluster_source: &str, body_source: &str) -> PathBuf {
    dir.write(
        "ridl.toml",
        "[workspace]\nmembers = [\"cluster\", \"body\"]\n\n\
         [backend.rust]\nencodings = [\"podbuf\"]\n",
    );
    dir.write("cluster/ridl.toml", MANIFEST);
    dir.write("cluster/cluster.ridl", cluster_source);
    dir.write(
        "body/ridl.toml",
        "[package]\nname = \"veh.body\"\nversion = \"1.0.0\"\n",
    );
    dir.write("body/body.ridl", body_source);
    let root = dir.path().to_path_buf();
    lock(&root);
    root
}

/// A podbuf break is attributed to its unit: it ends the history of
/// `veh.cluster` and leaves the chain of `veh.body`, changed compatibly,
/// carried, at build time and at publication.
#[test]
fn a_podbuf_break_in_one_unit_leaves_the_other_chain_carried() {
    let dir = TempDir::new("podbuf-two-units");
    let before = TempDir::new("podbuf-two-units-before");
    let out = TempDir::new("podbuf-two-units-out");
    let root = write_two_units_podbuf(&dir, INLINE_BASE, BODY);
    publish(&root);
    let body_hash = describe_hash(&root, before.path(), "veh.body");
    write_two_units_podbuf(&dir, INLINE_GROWN, BODY_APPENDED);
    build_catalog(&root, out.path());
    assert_eq!(compatible_of(out.path(), UNIT), Vec::<String>::new());
    assert_eq!(
        compatible_of(out.path(), "veh.body"),
        vec![body_hash.clone()]
    );
    let cluster_hash = hex_of_bytes(&describe(out.path(), UNIT)["hash"]);
    let new_body_hash = hex_of_bytes(&describe(out.path(), "veh.body")["hash"]);
    publish(&root);
    assert_eq!(
        history_lines_of(&root, UNIT),
        vec![cluster_hash],
        "the chain restarts from the new hash"
    );
    assert_eq!(
        history_lines_of(&root, "veh.body"),
        vec![new_body_hash, body_hash]
    );
}

/// A podbuf break ends the history when a source file is the entry.
#[test]
fn a_file_entry_ends_history_on_a_podbuf_break() {
    let dir = TempDir::new("podbuf-file-entry");
    let out = TempDir::new("podbuf-file-entry-out");
    let root = set_workspace(&dir, PODBUF_MANIFEST, INLINE_BASE);
    publish(&root);
    set_workspace(&dir, PODBUF_MANIFEST, INLINE_GROWN);
    let file = root.join("cluster.ridl");
    build_catalog(&file, out.path());
    assert_eq!(
        compatible_of(out.path(), UNIT),
        Vec::<String>::new(),
        "ridl build <file> lists nothing"
    );
    let new_hash = hex_of_bytes(&describe(out.path(), UNIT)["hash"]);
    publish(&file);
    assert_eq!(
        history_lines(&root),
        vec![new_hash],
        "ridl baseline <file> restarts the chain"
    );
}

/// A workspace whose root manifest lists `podbuf` and whose one member,
/// `cluster`, holds `source`. A member's manifest cannot hold a backend table
/// (MANI-016), so the encodings come from the root manifest only.
fn write_podbuf_workspace(dir: &TempDir, source: &str) -> PathBuf {
    dir.write(
        "ridl.toml",
        "[workspace]\nmembers = [\"cluster\"]\n\n[backend.rust]\nencodings = [\"podbuf\"]\n",
    );
    dir.write("cluster/ridl.toml", MANIFEST);
    dir.write("cluster/cluster.ridl", source);
    let root = dir.path().to_path_buf();
    lock(&root);
    root
}

/// A podbuf break ends the history when the entry is a workspace member.
#[test]
fn a_member_entry_ends_history_on_a_podbuf_break() {
    let dir = TempDir::new("podbuf-member");
    let first = TempDir::new("podbuf-member-first");
    let out = TempDir::new("podbuf-member-out");
    let root = write_podbuf_workspace(&dir, INLINE_BASE);
    let member = root.join("cluster");
    publish(&member);
    let baseline_hash = describe_hash(&member, first.path(), UNIT);
    write_podbuf_workspace(&dir, INLINE_GROWN);
    build_catalog(&member, out.path());
    let new_hash = hex_of_bytes(&describe(out.path(), UNIT)["hash"]);
    assert_ne!(new_hash, baseline_hash, "the edit changes the catalog");
    assert_eq!(
        compatible_of(out.path(), UNIT),
        Vec::<String>::new(),
        "ridl build <member> lists nothing"
    );
    publish(&member);
    assert_eq!(
        history_lines(&root),
        vec![new_hash],
        "ridl baseline <member> restarts the chain"
    );
}

const REMOTE_INLINE_OLD: &str = "package veh.common
type Word: integer [0..9223372036854775807]
struct Reading { value: Word }
";
const REMOTE_INLINE_GROWN: &str = "package veh.common
type Word: integer [0..9223372036854775807]
struct Reading { value: Word extra: Word }
";
const REMOTE_INLINE_CONSUMER: &str = "package veh.cluster
import veh.common.Reading
struct Envelope { reading: Reading }
interface VehicleStatus { signal reading: Envelope @10ms }
";

fn remote_inline_stub(source: &str) -> Stub {
    Stub::serving(unit_tar(&[
        (
            "ridl.toml",
            "[package]\nname = \"veh.common\"\nversion = \"1.0.0\"\n",
        ),
        ("common.typl", source),
    ]))
}

fn remote_inline_workspace(dir: &TempDir, home: &Path, url: &str) -> PathBuf {
    dir.write("ridl.toml", &format!(
        "[workspace]\nmembers = [\"cluster\", \"body\"]\n[imports]\n\"veh.common\" = \"{url}\"\n[backend.rust]\nencodings = [\"podbuf\"]\n"
    ));
    dir.write("cluster/ridl.toml", MANIFEST);
    dir.write("cluster/cluster.ridl", REMOTE_INLINE_CONSUMER);
    dir.write(
        "body/ridl.toml",
        "[package]\nname = \"veh.body\"\nversion = \"1.0.0\"\n",
    );
    dir.write("body/body.ridl", BODY);
    let root = dir.path().to_path_buf();
    let (code, _, stderr) = remote_support::ridl(&root, home, &["check"]);
    assert_eq!(code, 0, "pin fixture imports: {stderr}");
    let (code, _, stderr) = remote_support::ridl(&root, home, &["lock"]);
    assert_eq!(code, 0, "allocate fixture locks: {stderr}");
    root
}

fn remote_command(root: &Path, home: &Path, args: &[&str]) -> String {
    let (code, _, stderr) = remote_support::ridl(root, home, args);
    assert_eq!(code, 0, "{args:?}: {stderr}");
    stderr
}

#[test]
fn remote_inline_pin_growth_ends_only_affected_catalog_chain() {
    let dir = TempDir::new("remote-inline-growth");
    let home = TempDir::new("remote-inline-growth-home");
    let out = TempDir::new("remote-inline-growth-out");
    let old = remote_inline_stub(REMOTE_INLINE_OLD);
    let root = remote_inline_workspace(&dir, home.path(), old.url());
    remote_command(&root, home.path(), &["baseline"]);
    // A preceding compatible step proves that a pin-only break clears history.
    dir.write("body/body.ridl", BODY_APPENDED);
    remote_command(&root, home.path(), &["lock"]);
    remote_command(&root, home.path(), &["baseline"]);
    let body_history = history_lines_of(&root, "veh.body");
    assert_eq!(body_history.len(), 2);
    let prior = baseline_inventory(&root);
    let grown = remote_inline_stub(REMOTE_INLINE_GROWN);
    remote_inline_workspace(&dir, home.path(), grown.url());
    dir.write("body/body.ridl", BODY_APPENDED);
    remote_command(
        &root,
        home.path(),
        &[
            "build",
            "--emit",
            "catalog",
            "--out-dir",
            out.path().to_str().unwrap(),
        ],
    );
    assert!(
        compatible_of(out.path(), UNIT).is_empty(),
        "the inline consumer loses compatibility"
    );
    assert_eq!(compatible_of(out.path(), "veh.body"), body_history[1..]);
    let current = hex_of_bytes(&describe(out.path(), UNIT)["hash"]);
    remote_command(&root, home.path(), &["baseline"]);
    assert_eq!(
        history_lines_of(&root, UNIT),
        vec![current],
        "the chain starts with the emitted canonical hash"
    );
    assert_eq!(history_lines_of(&root, "veh.body"), body_history);
    assert_eq!(
        directory_inventory(&root.join(".ridl/baseline.previous.1")),
        prior,
        "a proved break preserves every previous baseline byte"
    );
    assert_eq!(
        std::fs::read(baseline_dir(&root).join("veh.cluster.ir.json")).unwrap(),
        std::fs::read(root.join(".ridl/baseline.previous.1/veh.cluster.ir.json")).unwrap(),
        "a remote-only change leaves the local declarations identical"
    );
}

/// Reachability must cross remote context to find another local consumer's break.
#[test]
fn remote_local_remote_pin_growth_ends_reaching_catalog_chains() {
    let dir = TempDir::new("remote-local-remote-growth");
    let home = TempDir::new("remote-local-remote-growth-home");
    let out = TempDir::new("remote-local-remote-growth-out");
    let deep = |grown| {
        Stub::serving(unit_tar(&[
            (
                "ridl.toml",
                "[package]\nname = \"deep\"\nversion = \"1.0.0\"\n",
            ),
            (
                "deep.typl",
                if grown {
                    "package deep\ntype Word: integer [0..9223372036854775807]\nstruct Inner { value: Word extra: Word }\n"
                } else {
                    "package deep\ntype Word: integer [0..9223372036854775807]\nstruct Inner { value: Word }\n"
                },
            ),
        ]))
    };
    let old = deep(false);
    let dep = Stub::serving(unit_tar(&[
        (
            "ridl.toml",
            "[package]\nname = \"dep\"\nversion = \"1.0.0\"\n",
        ),
        (
            "dep.typl",
            "package dep\nimport b.Held\ntype Word: integer [0..9223372036854775807]\nstruct Outer { held: Held tail: Word }\n",
        ),
    ]));
    let manifest = format!(
        "[workspace]\nmembers = [\"a\", \"b\", \"other\"]\n[imports]\n\"dep\" = \"{}\"\n\"deep\" = \"{}\"\n[backend.rust]\nencodings = [\"podbuf\"]\n",
        dep.url(),
        old.url()
    );
    dir.write("ridl.toml", &manifest);
    for unit in ["a", "b", "other"] {
        dir.write(
            &format!("{unit}/ridl.toml"),
            &format!("[package]\nname = \"{unit}\"\nversion = \"1.0.0\"\n"),
        );
    }
    let a = "package a\nimport dep.Outer\ninterface Api { signal reading: Outer @10ms }\n";
    let other = "package other\ntype Word: integer [0..100]\ninterface Api { signal reading: Word @10ms }\n";
    dir.write("a/a.ridl", a);
    dir.write("b/b.ridl", "package b\nimport deep.Inner\nstruct Held { inner: Inner }\ninterface Api { signal reading: Held @10ms }\n");
    dir.write("other/other.ridl", other);
    let root = dir.path();
    remote_command(root, home.path(), &["check"]);
    remote_command(root, home.path(), &["lock"]);
    remote_command(root, home.path(), &["baseline"]);
    // Give both the reaching unit and the unrelated unit carried hashes.
    dir.write(
        "a/a.ridl",
        &a.replace("@10ms }", "@10ms signal next: Outer @10ms }"),
    );
    dir.write(
        "other/other.ridl",
        &other.replace("@10ms }", "@10ms signal next: Word @10ms }"),
    );
    remote_command(root, home.path(), &["lock"]);
    remote_command(root, home.path(), &["baseline"]);
    let a_history = history_lines_of(root, "a");
    let other_history = history_lines_of(root, "other");
    assert_eq!(a_history.len(), 2);
    assert_eq!(other_history.len(), 2);
    let prior = baseline_inventory(root);
    let grown = deep(true);
    dir.write("ridl.toml", &manifest.replace(old.url(), grown.url()));
    remote_command(root, home.path(), &["check"]);
    remote_command(
        root,
        home.path(),
        &[
            "build",
            "--emit",
            "catalog",
            "--out-dir",
            out.path().to_str().unwrap(),
        ],
    );
    for unit in ["a", "b"] {
        assert!(
            compatible_of(out.path(), unit).is_empty(),
            "{unit} loses compatibility across the remote-to-local path"
        );
    }
    assert_eq!(compatible_of(out.path(), "other"), other_history[1..]);
    let a_hash = hex_of_bytes(&describe(out.path(), "a")["hash"]);
    let b_hash = hex_of_bytes(&describe(out.path(), "b")["hash"]);
    assert_ne!(
        a_hash, a_history[0],
        "the deepest pin changes the complete catalog"
    );
    remote_command(root, home.path(), &["baseline"]);
    assert_eq!(history_lines_of(root, "a"), vec![a_hash]);
    assert_eq!(history_lines_of(root, "b"), vec![b_hash]);
    assert_eq!(history_lines_of(root, "other"), other_history);
    assert_eq!(
        directory_inventory(&root.join(".ridl/baseline.previous.1")),
        prior
    );
    for unit in ["a", "b", "other"] {
        let snapshot = format!("{unit}.ir.json");
        assert_eq!(
            std::fs::read(baseline_dir(root).join(&snapshot)).unwrap(),
            std::fs::read(root.join(".ridl/baseline.previous.1").join(snapshot)).unwrap(),
            "only the deepest remote pin changes"
        );
    }
    for unit in ["dep", "deep"] {
        assert!(!baseline_dir(root).join(format!("{unit}.ir.json")).exists());
        assert!(!baseline_dir(root).join(format!("{unit}.catalogs")).exists());
        assert!(!out.path().join(format!("{unit}.catalog.binfb")).exists());
    }
}

fn directory_inventory(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| {
            let path = entry.unwrap().path();
            (
                path.file_name().unwrap().to_str().unwrap().to_string(),
                std::fs::read(path).unwrap(),
            )
        })
        .collect();
    files.sort();
    files
}
fn baseline_inventory(root: &Path) -> Vec<(String, Vec<u8>)> {
    directory_inventory(&baseline_dir(root))
}

#[test]
fn unchanged_remote_context_carries_history_with_emitted_canonical_hashes() {
    let dir = TempDir::new("remote-context-unchanged");
    let home = TempDir::new("remote-context-unchanged-home");
    let out = TempDir::new("remote-context-unchanged-out");
    let stub = remote_inline_stub(REMOTE_INLINE_OLD);
    let root = remote_inline_workspace(&dir, home.path(), stub.url());
    remote_command(&root, home.path(), &["baseline"]);
    remote_command(
        &root,
        home.path(),
        &[
            "build",
            "--emit",
            "catalog",
            "--out-dir",
            out.path().to_str().unwrap(),
        ],
    );
    let first = hex_of_bytes(&describe(out.path(), UNIT)["hash"]);
    assert_eq!(history_lines(&root), vec![first.clone()]);
    dir.write(
        "cluster/cluster.ridl",
        &REMOTE_INLINE_CONSUMER.replace(
            "signal reading: Envelope @10ms",
            "signal reading: Envelope @10ms signal next: Envelope @10ms",
        ),
    );
    remote_command(&root, home.path(), &["lock"]);
    remote_command(
        &root,
        home.path(),
        &[
            "build",
            "--emit",
            "catalog",
            "--out-dir",
            out.path().to_str().unwrap(),
        ],
    );
    let current = hex_of_bytes(&describe(out.path(), UNIT)["hash"]);
    assert_eq!(compatible_of(out.path(), UNIT), vec![first.clone()]);
    remote_command(&root, home.path(), &["baseline"]);
    let history = vec![current, first.clone()];
    assert_eq!(history_lines(&root), history);
    let context = ridlc::baseline_context::read_context(
        &baseline_dir(&root),
        &ridlc::load_diff_side(
            &mut ridl_core::RidlDatabase::default(),
            &baseline_dir(&root),
            &[],
        )
        .unwrap()
        .packages,
    )
    .unwrap()
    .unwrap();
    assert_eq!(context.remote_units.len(), 1);
    remote_command(&root, home.path(), &["baseline"]);
    assert_eq!(
        history_lines(&root),
        history,
        "unchanged enriched republishing keeps history"
    );
    remote_command(
        &root,
        home.path(),
        &[
            "build",
            "--emit",
            "catalog",
            "--out-dir",
            out.path().to_str().unwrap(),
        ],
    );
    assert_eq!(compatible_of(out.path(), UNIT), vec![first]);
}

#[test]
fn legacy_inline_context_warns_only_for_affected_unit_and_refuses_publication() {
    let dir = TempDir::new("legacy-inline-context");
    let home = TempDir::new("legacy-inline-context-home");
    let out = TempDir::new("legacy-inline-context-out");
    let stub = remote_inline_stub(REMOTE_INLINE_OLD);
    let root = remote_inline_workspace(&dir, home.path(), stub.url());
    remote_command(&root, home.path(), &["baseline"]);
    dir.write("body/body.ridl", BODY_APPENDED);
    remote_command(&root, home.path(), &["lock"]);
    remote_command(&root, home.path(), &["baseline"]);
    let body_history = history_lines_of(&root, "veh.body");
    std::fs::remove_file(baseline_dir(&root).join("context.json")).unwrap();
    let prior = baseline_inventory(&root);
    let stderr = remote_command(
        &root,
        home.path(),
        &[
            "build",
            "--emit",
            "catalog",
            "--out-dir",
            out.path().to_str().unwrap(),
        ],
    );
    assert!(
        stderr.contains("warning:")
            && stderr.contains("unit `veh.cluster`")
            && stderr.contains("--repair-context")
            && stderr.contains("--reset-history"),
        "{stderr}"
    );
    assert!(
        !stderr.contains("unit `veh.body`"),
        "unaffected units get no warning: {stderr}"
    );
    assert!(compatible_of(out.path(), UNIT).is_empty());
    assert_eq!(compatible_of(out.path(), "veh.body"), body_history[1..]);
    let (code, _, stderr) = remote_support::ridl(&root, home.path(), &["baseline"]);
    assert_eq!(
        code, 2,
        "unknown evidence requires explicit recovery: {stderr}"
    );
    assert!(
        stderr.contains("--repair-context") && stderr.contains("--reset-history"),
        "{stderr}"
    );
    assert_eq!(
        baseline_inventory(&root),
        prior,
        "refusal changes no baseline byte"
    );
    assert!(!root.join(".ridl/baseline.previous.1").exists());
}

#[test]
fn remote_context_is_published_even_for_units_without_interfaces() {
    let dir = TempDir::new("remote-context-no-interface");
    let home = TempDir::new("remote-context-no-interface-home");
    let stub = remote_inline_stub(REMOTE_INLINE_OLD);
    dir.write(
        "ridl.toml",
        &format!(
            "{MANIFEST}\n[imports]\n\"veh.common\" = \"{}\"\n",
            stub.url()
        ),
    );
    dir.write(
        "types.typl",
        "package veh.cluster\nimport veh.common.Reading\nstruct Envelope { reading: Reading }\n",
    );
    let root = dir.path();
    remote_command(root, home.path(), &["baseline"]);
    let side = ridlc::load_diff_side(
        &mut ridl_core::RidlDatabase::default(),
        &baseline_dir(root),
        &[],
    )
    .unwrap();
    assert_eq!(side.remote_context.unwrap().packages.len(), 1);
    assert!(!baseline_dir(root).join("veh.cluster.catalogs").exists());
    remote_command(root, home.path(), &["baseline"]);
}

#[test]
fn remote_pin_append_that_fits_padding_carries_the_actual_prior_emitted_hash() {
    let dir = TempDir::new("remote-pin-padding");
    let home = TempDir::new("remote-pin-padding-home");
    let out = TempDir::new("remote-pin-padding-out");
    let old_source = REMOTE_INLINE_OLD.replace("9223372036854775807", "4294967295");
    let new_source = REMOTE_INLINE_GROWN.replace("9223372036854775807", "4294967295");
    let old = remote_inline_stub(&old_source);
    let root = remote_inline_workspace(&dir, home.path(), old.url());
    remote_command(&root, home.path(), &["baseline"]);
    remote_command(
        &root,
        home.path(),
        &[
            "build",
            "--emit",
            "catalog",
            "--out-dir",
            out.path().to_str().unwrap(),
        ],
    );
    let first = hex_of_bytes(&describe(out.path(), UNIT)["hash"]);
    assert_eq!(history_lines(&root), vec![first.clone()]);
    let new = remote_inline_stub(&new_source);
    remote_inline_workspace(&dir, home.path(), new.url());
    remote_command(
        &root,
        home.path(),
        &[
            "build",
            "--emit",
            "catalog",
            "--out-dir",
            out.path().to_str().unwrap(),
        ],
    );
    let current = hex_of_bytes(&describe(out.path(), UNIT)["hash"]);
    assert_ne!(current, first, "the canonical remote declarations changed");
    assert_eq!(
        compatible_of(out.path(), UNIT),
        vec![first.clone()],
        "equal aligned head size carries the actual old catalog hash"
    );
    remote_command(&root, home.path(), &["baseline"]);
    assert_eq!(history_lines(&root), vec![current, first]);
}

#[test]
fn proved_remote_inline_break_overrides_an_unchanged_catalog_hash() {
    let dir = TempDir::new("remote-break-unchanged-hash");
    let home = TempDir::new("remote-break-unchanged-hash-home");
    let out = TempDir::new("remote-break-unchanged-hash-out");
    let old = remote_inline_stub(REMOTE_INLINE_OLD);
    let root = remote_inline_workspace(&dir, home.path(), old.url());
    let source = |base: &str| {
        format!(
            "{}\nstruct Spare {{ reading: Reading }}\n",
            base.replace(
                "package veh.cluster",
                "package veh.cluster\nimport veh.common.Reading"
            )
        )
    };
    dir.write("cluster/cluster.ridl", &source(BASE));
    remote_command(&root, home.path(), &["baseline"]);
    dir.write("cluster/cluster.ridl", &source(APPENDED));
    remote_command(&root, home.path(), &["baseline"]);
    let history = history_lines(&root);
    assert_eq!(history.len(), 2);
    let grown = remote_inline_stub(REMOTE_INLINE_GROWN);
    remote_inline_workspace(&dir, home.path(), grown.url());
    dir.write("cluster/cluster.ridl", &source(APPENDED));
    remote_command(
        &root,
        home.path(),
        &[
            "build",
            "--emit",
            "catalog",
            "--out-dir",
            out.path().to_str().unwrap(),
        ],
    );
    assert_eq!(
        hex_of_bytes(&describe(out.path(), UNIT)["hash"]),
        history[0],
        "the changed remote is reached only by an unexposed struct"
    );
    assert!(
        compatible_of(out.path(), UNIT).is_empty(),
        "the proved per-unit podbuf break takes precedence over unchanged hash carry"
    );
    remote_command(&root, home.path(), &["baseline"]);
    assert_eq!(history_lines(&root), history[..1]);
}

#[test]
fn legacy_type_only_podbuf_unit_requires_explicit_context_recovery() {
    let dir = TempDir::new("legacy-type-only-podbuf");
    let home = TempDir::new("legacy-type-only-podbuf-home");
    let stub = remote_inline_stub(REMOTE_INLINE_OLD);
    dir.write(
        "ridl.toml",
        &format!(
            "{PODBUF_MANIFEST}\n[imports]\n\"veh.common\" = \"{}\"\n",
            stub.url()
        ),
    );
    dir.write(
        "types.typl",
        "package veh.cluster\nimport veh.common.Reading\nstruct Envelope { reading: Reading }\n",
    );
    let root = dir.path();
    remote_command(root, home.path(), &["baseline"]);
    assert!(
        baseline_dir(root).join("context.json").is_file(),
        "first publication with complete current evidence is allowed"
    );
    assert!(
        !baseline_dir(root).join("veh.cluster.catalogs").exists(),
        "a type-only unit has no catalog history"
    );
    std::fs::remove_file(baseline_dir(root).join("context.json")).unwrap();
    let prior = baseline_inventory(root);
    let (code, _, stderr) = remote_support::ridl(root, home.path(), &["baseline"]);
    assert_eq!(
        code, 2,
        "type-only consumers still require historical remote context: {stderr}"
    );
    assert!(
        stderr.contains("unit `veh.cluster`")
            && stderr.contains("--repair-context")
            && stderr.contains("--reset-history"),
        "{stderr}"
    );
    assert_eq!(
        baseline_inventory(root),
        prior,
        "refusal preserves every prior baseline byte"
    );
    assert!(!root.join(".ridl/baseline.previous.1").exists());
}

fn constraint_history(received: bool) {
    let dir = TempDir::new("constraint-history");
    let before = TempDir::new("constraint-before");
    let after = TempDir::new("constraint-after");
    let interaction = if received {
        "signal read: S @10ms"
    } else {
        "command send(v: S)"
    };
    let source =
        format!("package veh.cluster\ntype S: integer [0..100]\ninterface I {{ {interaction} }}\n");
    let root = set_source(&dir, &source);
    publish(&root);
    let old_hash = describe_hash(&root, before.path(), UNIT);
    let prior = baseline_inventory(&root);
    set_source(&dir, &source.replace("100", "200"));
    let (code, stdout, stderr) = ridl(&[
        "check".as_ref(),
        root.as_os_str(),
        "--baseline".as_ref(),
        root.join(".ridl/baseline").as_os_str(),
    ]);
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    assert!(!stderr.contains("RIDL-407"), "{stderr}");
    let new_hash = describe_hash(&root, after.path(), UNIT);
    assert_ne!(old_hash, new_hash);
    let expected = if received {
        vec![]
    } else {
        vec![old_hash.clone()]
    };
    assert_eq!(compatible_of(after.path(), UNIT), expected);
    let (code, stderr) = baseline(&root);
    assert_eq!(code, 0, "{stderr}");
    assert!(!stderr.contains("RIDL-408"), "{stderr}");
    let expected = if received {
        vec![new_hash]
    } else {
        vec![new_hash, old_hash]
    };
    assert_eq!(history_lines(&root), expected);
    let backup = root.join(".ridl/baseline.previous.1");
    if received {
        assert_eq!(
            directory_inventory(&backup),
            prior,
            "a breaking verdict preserves the prior baseline"
        );
    } else {
        assert!(
            !backup.exists(),
            "a compatible publication needs no retained backup"
        );
    }
}

#[test]
fn widened_received_constraint_restarts_history_without_ordinal_diagnostics() {
    constraint_history(true);
}

#[test]
fn widened_send_only_constraint_keeps_history() {
    constraint_history(false);
}

#[test]
fn unreached_widening_keeps_history_through_the_unchanged_hash() {
    let dir = TempDir::new("unreached-widening");
    let before = TempDir::new("unreached-before");
    let after = TempDir::new("unreached-after");
    let source = "package veh.cluster\ntype S: integer [0..100]\ninterface I { command first() }\n";
    let root = set_source(&dir, source);
    publish(&root);
    let first_hash = describe_hash(&root, before.path(), UNIT);
    let source = source.replace("command first()", "command first() command second()");
    set_source(&dir, &source);
    publish(&root);
    let old_hash = describe_hash(&root, before.path(), UNIT);
    assert_ne!(first_hash, old_hash);
    assert_eq!(
        history_lines(&root),
        vec![old_hash.clone(), first_hash.clone()]
    );
    let baseline_path = baseline_dir(&root);
    set_source(&dir, &source.replace("100", "200"));
    let (code, stdout, stderr) = ridl(&[
        "diff".as_ref(),
        baseline_path.as_os_str(),
        root.as_os_str(),
        "--format".as_ref(),
        "json".as_ref(),
    ]);
    assert_eq!(code, 1, "{stdout}\n{stderr}");
    let report: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(report["changes"][0]["category"], "constraint_changed");
    let new_hash = describe_hash(&root, after.path(), UNIT);
    assert_eq!(new_hash, old_hash);
    assert_eq!(compatible_of(after.path(), UNIT), vec![first_hash.clone()]);
    publish(&root);
    assert_eq!(history_lines(&root), vec![old_hash, first_hash]);
}

fn vendored_scalar_pin(dir: &TempDir, max: u32) {
    vendored_pin(dir, &format!("type S: integer [0..{max}]\n"));
}

/// The workspace manifest, the vendored `dep` package holding `declarations`,
/// and the lockfile that pins it.
fn vendored_pin(dir: &TempDir, declarations: &str) {
    dir.write("ridl.toml", "[package]\nname = \"veh.cluster\"\nversion = \"1.0.0\"\n[imports]\ndep = \"https://example.invalid/dep.tar\"\n");
    dir.write(
        "vendor/dep/ridl.toml",
        "[package]\nname = \"dep\"\nversion = \"1.0.0\"\n",
    );
    dir.write(
        "vendor/dep/types.typl",
        &format!("package dep\n{declarations}"),
    );
    let tree = ridl_core::tree_hash(&dir.path().join("vendor/dep")).unwrap();
    ridl_core::lock::write_lockfile(
        &dir.path().join("ridl.lock"),
        &ridl_core::lock::Lockfile {
            entries: [(
                "https://example.invalid/dep.tar".into(),
                ridl_core::lock::LockEntry {
                    sha256: tree.clone(),
                    tree: Some(tree),
                },
            )]
            .into_iter()
            .collect(),
        },
    )
    .unwrap();
}

#[test]
fn remote_pin_widening_received_by_a_signal_empties_history() {
    remote_pin_constraint_history(true);
}

#[test]
fn remote_pin_send_only_widening_keeps_history() {
    remote_pin_constraint_history(false);
}

fn remote_pin_constraint_history(received: bool) {
    let dir = TempDir::new("remote-scalar-history");
    let home = TempDir::new("remote-scalar-home");
    let out = TempDir::new("remote-scalar-out");
    vendored_scalar_pin(&dir, 100);
    dir.write(
        "cluster.ridl",
        if received {
            "package veh.cluster\nimport dep.S\ninterface I { signal read: S @10ms }\n"
        } else {
            "package veh.cluster\nimport dep.S\ninterface I { command send(v: S) }\n"
        },
    );
    let root = dir.path();
    remote_command(root, home.path(), &["lock"]);
    remote_command(root, home.path(), &["baseline"]);
    let old_hash = history_lines_of(root, UNIT)[0].clone();
    let old_snapshot = std::fs::read(baseline_dir(root).join("veh.cluster.ir.json")).unwrap();
    vendored_scalar_pin(&dir, 200);
    remote_command(
        root,
        home.path(),
        &[
            "build",
            "--emit",
            "catalog",
            "--out-dir",
            out.path().to_str().unwrap(),
        ],
    );
    let new_hash = hex_of_bytes(&describe(out.path(), UNIT)["hash"]);
    assert_ne!(new_hash, old_hash);
    let expected = if received {
        vec![]
    } else {
        vec![old_hash.clone()]
    };
    assert_eq!(compatible_of(out.path(), UNIT), expected);
    remote_command(root, home.path(), &["baseline"]);
    let expected = if received {
        vec![new_hash]
    } else {
        vec![new_hash, old_hash]
    };
    assert_eq!(history_lines_of(root, UNIT), expected);
    assert_eq!(
        std::fs::read(baseline_dir(root).join("veh.cluster.ir.json")).unwrap(),
        old_snapshot,
        "only the remote pin changed"
    );
}

#[test]
fn remote_pin_closing_an_open_enum_empties_history() {
    let dir = TempDir::new("remote-closed-history");
    let home = TempDir::new("remote-closed-home");
    let out = TempDir::new("remote-closed-out");
    vendored_pin(&dir, "open enum Mode {\n  A = 0\n}\n");
    dir.write(
        "cluster.ridl",
        "package veh.cluster\nimport dep.Mode\ninterface I { signal read: Mode @10ms }\n",
    );
    let root = dir.path();
    remote_command(root, home.path(), &["lock"]);
    remote_command(root, home.path(), &["baseline"]);
    let old_hash = history_lines_of(root, UNIT)[0].clone();
    vendored_pin(&dir, "enum Mode {\n  A = 0\n}\n");
    remote_command(
        root,
        home.path(),
        &[
            "build",
            "--emit",
            "catalog",
            "--out-dir",
            out.path().to_str().unwrap(),
        ],
    );
    let new_hash = hex_of_bytes(&describe(out.path(), UNIT)["hash"]);
    assert_ne!(new_hash, old_hash);
    assert_eq!(compatible_of(out.path(), UNIT), Vec::<String>::new());
    remote_command(root, home.path(), &["baseline"]);
    assert_eq!(history_lines_of(root, UNIT), vec![new_hash]);
}

#[test]
fn remote_pin_closing_an_open_enum_under_a_renamed_interface_empties_history() {
    let dir = TempDir::new("remote-renamed-history");
    let home = TempDir::new("remote-renamed-home");
    let out = TempDir::new("remote-renamed-out");
    let source = |name: &str| {
        format!(
            "package veh.cluster\nimport dep.Mode\ninterface {name} {{ signal read: Mode @10ms }}\n"
        )
    };
    vendored_pin(&dir, "open enum Mode {\n  A = 0\n}\n");
    dir.write("cluster.ridl", &source("Old"));
    let root = dir.path();
    remote_command(root, home.path(), &["lock"]);
    remote_command(root, home.path(), &["baseline"]);
    let old_hash = history_lines_of(root, UNIT)[0].clone();
    vendored_pin(&dir, "enum Mode {\n  A = 0\n}\n");
    dir.write("cluster.ridl", &source("New"));
    remote_command(root, home.path(), &["lock", "--rename", "Old=New"]);
    remote_command(
        root,
        home.path(),
        &[
            "build",
            "--emit",
            "catalog",
            "--out-dir",
            out.path().to_str().unwrap(),
        ],
    );
    let new_hash = hex_of_bytes(&describe(out.path(), UNIT)["hash"]);
    assert_ne!(new_hash, old_hash);
    assert_eq!(compatible_of(out.path(), UNIT), Vec::<String>::new());
    remote_command(root, home.path(), &["baseline"]);
    assert_eq!(history_lines_of(root, UNIT), vec![new_hash]);
}

/// An interface retired and declared again under its name is a new interface:
/// a remote change that only the retired one used draws no line, so the
/// comparison passes and the history is carried.
#[test]
fn remote_pin_closing_an_enum_of_a_retired_and_redeclared_interface_carries_history() {
    let dir = TempDir::new("remote-retired-history");
    let home = TempDir::new("remote-retired-home");
    let out = TempDir::new("remote-retired-out");
    let source = |name: &str| {
        format!(
            "package veh.cluster\nimport dep.Mode\ninterface {name} {{ signal read: Mode @10ms }}\n"
        )
    };
    vendored_pin(&dir, "open enum Mode {\n  A = 0\n}\n");
    dir.write("cluster.ridl", &source("Old"));
    let root = dir.path();
    remote_command(root, home.path(), &["lock"]);
    remote_command(root, home.path(), &["baseline"]);
    let old_hash = history_lines_of(root, UNIT)[0].clone();
    dir.write("cluster.ridl", "package veh.cluster\n");
    remote_command(root, home.path(), &["lock", "--retire", "Old"]);
    vendored_pin(&dir, "enum Mode {\n  A = 0\n}\n");
    dir.write("cluster.ridl", &source("Old"));
    remote_command(root, home.path(), &["lock"]);
    let baseline = baseline_dir(root);
    let diff = remote_command_output(
        root,
        home.path(),
        &["diff", baseline.to_str().unwrap(), root.to_str().unwrap()],
    );
    assert!(diff.starts_with("compatible"), "{diff}");
    remote_command(
        root,
        home.path(),
        &[
            "build",
            "--emit",
            "catalog",
            "--out-dir",
            out.path().to_str().unwrap(),
        ],
    );
    assert_eq!(compatible_of(out.path(), UNIT), vec![old_hash.clone()]);
    let new_hash = hex_of_bytes(&describe(out.path(), UNIT)["hash"]);
    remote_command(root, home.path(), &["baseline"]);
    assert_eq!(history_lines_of(root, UNIT), vec![new_hash, old_hash]);
}

/// A change inside a remote type that no encoding rule reads ends the history,
/// and `ridl diff` reports it at the consumer path.
#[test]
fn remote_pin_member_changes_exit_one_and_empty_history() {
    for (label, declaration, before, after, line) in [
        (
            "struct-field",
            "T",
            "struct T {\n  a: integer [0..1]\n  b: integer [0..1]\n}\n",
            "struct T {\n  a: integer [0..1]\n}\n",
            "decl_removed veh.cluster/I/read: dep.T/b -> (removed)",
        ),
        (
            "enum-value",
            "T",
            "enum T {\n  A = 0\n  B = 1\n}\n",
            "enum T {\n  A = 0\n  B = 2\n}\n",
            "member_reordered veh.cluster/I/read: dep.T/B: value 1 -> dep.T/B: value 2",
        ),
        (
            "union-arm",
            "T",
            "struct S {\n  v: integer [0..1]\n}\nunion T {\n  a: S\n  b: S\n}\n",
            "struct S {\n  v: integer [0..1]\n}\nunion T {\n  a: S\n}\n",
            "decl_removed veh.cluster/I/read: dep.T/b -> (removed)",
        ),
    ] {
        let dir = TempDir::new(&format!("remote-{label}"));
        let home = TempDir::new(&format!("remote-{label}-home"));
        let out = TempDir::new(&format!("remote-{label}-out"));
        vendored_pin(&dir, before);
        dir.write(
            "cluster.ridl",
            &format!(
                "package veh.cluster\nimport dep.{declaration}\ninterface I {{ signal read: {declaration} @10ms }}\n"
            ),
        );
        let root = dir.path();
        remote_command(root, home.path(), &["lock"]);
        remote_command(root, home.path(), &["baseline"]);
        vendored_pin(&dir, after);
        let baseline = baseline_dir(root);
        let (code, stdout, stderr) = remote_support::ridl(
            root,
            home.path(),
            &["diff", baseline.to_str().unwrap(), root.to_str().unwrap()],
        );
        assert_eq!(code, 1, "{label}: {stdout}\n{stderr}");
        assert!(stdout.contains(line), "{label}: {stdout}");
        remote_command(
            root,
            home.path(),
            &[
                "build",
                "--emit",
                "catalog",
                "--out-dir",
                out.path().to_str().unwrap(),
            ],
        );
        assert_eq!(
            compatible_of(out.path(), UNIT),
            Vec::<String>::new(),
            "{label}"
        );
    }
}

/// `ridl` with a `HOME` of its own, returning stdout of a run that exits 0.
fn remote_command_output(root: &Path, home: &Path, args: &[&str]) -> String {
    let (code, stdout, stderr) = remote_support::ridl(root, home, args);
    assert_eq!(code, 0, "{args:?}: {stdout}\n{stderr}");
    stdout
}

/// An open enum set whose highest flag is bit 7, held by the payload of the
/// interface's signal: its FlatBuffers integer is one byte wide.
const FLAGS_BIT_7: &str = "package veh.cluster
open enumset Flags {
  A = 0
  B = 7
}
struct Status {
  flags: Flags
}
interface Sensors {
  signal status: Status @10ms
}
";

/// `FLAGS_BIT_7` with a flag appended at bit 8: the FlatBuffers integer grows
/// from one byte to two, and so does the podbuf integer.
const FLAGS_BIT_8: &str = "package veh.cluster
open enumset Flags {
  A = 0
  B = 7
  C = 8
}
struct Status {
  flags: Flags
}
interface Sensors {
  signal status: Status @10ms
}
";

/// Publishes `FLAGS_BIT_7` under `manifest`, appends the flag at bit 8, and
/// returns `(baseline_hash, built_compatible, published_history, new_hash)`
/// as `judge_edit` does.
fn judge_flags_append(label: &str, manifest: &str) -> (String, Vec<String>, Vec<String>, String) {
    let dir = TempDir::new(label);
    let first = TempDir::new(&format!("{label}-first"));
    let out = TempDir::new(&format!("{label}-out"));
    let root = set_workspace(&dir, manifest, FLAGS_BIT_7);
    publish(&root);
    let baseline_hash = describe_hash(&root, first.path(), UNIT);
    set_workspace(&dir, manifest, FLAGS_BIT_8);
    build_catalog(&root, out.path());
    let built = compatible_of(out.path(), UNIT);
    let new_hash = hex_of_bytes(&describe(out.path(), UNIT)["hash"]);
    assert_ne!(new_hash, baseline_hash, "the edit changes the catalog");
    publish(&root);
    (baseline_hash, built, history_lines(&root), new_hash)
}

/// Under `[backend.rust] encodings = ["flatbuffers"]`, an open enum set
/// reachable from a unit that is appended from bit 7 to bit 8 widens the
/// FlatBuffers and podbuf integers, so `ridl build` lists no earlier catalog and
/// `ridl baseline` restarts the chain.
#[test]
fn an_enum_set_width_change_ends_the_history_when_the_manifest_lists_flatbuffers() {
    let (_, built, history, new_hash) =
        judge_flags_append("flatbuffers-width", FLATBUFFERS_MANIFEST);
    assert_eq!(built, Vec::<String>::new(), "ridl build lists nothing");
    assert_eq!(history, vec![new_hash], "ridl baseline restarts the chain");
}

/// History judges the break regardless of the manifest.
#[test]
fn the_same_enum_set_append_ends_the_history_when_the_manifest_lists_no_encoding() {
    let (_, built, history, new_hash) = judge_flags_append("no-flatbuffers-width", MANIFEST);
    assert!(built.is_empty());
    assert_eq!(history, vec![new_hash]);
}

/// A remote declaration that a query returns directly grows to a wider integer.
/// It is held inline nowhere, so only a width rule can report it: podbuf for the
/// enum and the union, FlatBuffers and podbuf for the enum set.
#[test]
fn a_remote_width_change_ends_the_history() {
    let arms = |count: usize| {
        let arms: String = (0..count).map(|i| format!("  a{i}: Unit\n")).collect();
        format!("struct Unit {{ }}\nunion Remote {{\n{arms}}}\n")
    };
    for (name, before, after) in [
        (
            "enumset",
            "open enumset Remote {\n  A = 0\n  B = 7\n}\n".to_string(),
            "open enumset Remote {\n  A = 0\n  B = 7\n  C = 8\n}\n".to_string(),
        ),
        (
            "enum",
            "open enum Remote {\n  A = 0\n}\n".to_string(),
            "open enum Remote {\n  A = 0\n  B = 256\n}\n".to_string(),
        ),
        ("union", arms(200), arms(300)),
    ] {
        let dir = TempDir::new(&format!("remote-width-{name}"));
        let home = TempDir::new(&format!("remote-width-{name}-home"));
        let root = dir.path();
        let write = |declaration: &str| {
            vendored_pin(&dir, declaration);
            dir.write(
                "cluster.ridl",
                "package veh.cluster\nimport dep.Remote\ninterface I { query read(): Remote }\n",
            );
        };
        write(&before);
        remote_command(root, home.path(), &["lock"]);
        remote_command(root, home.path(), &["baseline"]);
        let old = history_lines(root);
        write(&after);
        remote_command(root, home.path(), &["baseline"]);
        let new = history_lines(root);
        assert_eq!(new.len(), 1, "{name}");
        assert_ne!(new, old, "{name}");
    }
}

fn opening_restarts_history(kind: &str, first_value: u32, second_value: u32, remote: bool) {
    let dir = TempDir::new("opening-history");
    let home = TempDir::new("opening-home");
    let out = TempDir::new("opening-out");
    let root = dir.path();
    let closed = format!("{kind} Mode {{\n  A = {first_value}\n}}\n");
    let opened = format!("open {closed}");
    let appended = format!("open {kind} Mode {{\n  A = {first_value}\n  B = {second_value}\n}}\n");
    let write = |declaration: &str| {
        if remote {
            vendored_pin(&dir, declaration);
            dir.write(
                "cluster.ridl",
                "package veh.cluster\nimport dep.Mode\ninterface I { query read(): Mode }\n",
            );
        } else {
            dir.write("ridl.toml", MANIFEST);
            dir.write(
                "cluster.ridl",
                &format!(
                    "package veh.cluster\n{declaration}interface I {{ query read(): Mode }}\n"
                ),
            );
        }
    };
    write(&closed);
    remote_command(root, home.path(), &["lock"]);
    remote_command(root, home.path(), &["baseline"]);
    let old_hash = history_lines(root)[0].clone();
    write(&opened);
    let diff = remote_command_output(root, home.path(), &["diff", ".ridl/baseline", "."]);
    if remote {
        assert_eq!(diff.trim(), "identical");
    } else {
        assert!(diff.contains("enum_opened"), "{diff}");
    }
    let build = || {
        remote_command(
            root,
            home.path(),
            &[
                "build",
                "--emit",
                "catalog",
                "--out-dir",
                out.path().to_str().unwrap(),
            ],
        )
    };
    build();
    let opened_hash = hex_of_bytes(&describe(out.path(), UNIT)["hash"]);
    assert_ne!(old_hash, opened_hash);
    assert!(compatible_of(out.path(), UNIT).is_empty());
    remote_command(root, home.path(), &["baseline"]);
    assert_eq!(history_lines(root), std::slice::from_ref(&opened_hash));
    assert!(
        !root.join(".ridl/baseline.previous.1").exists(),
        "a compatible change preserves no prior baseline"
    );
    write(&appended);
    build();
    let appended_hash = hex_of_bytes(&describe(out.path(), UNIT)["hash"]);
    assert_ne!(opened_hash, appended_hash);
    assert_eq!(
        compatible_of(out.path(), UNIT),
        std::slice::from_ref(&opened_hash)
    );
    remote_command(root, home.path(), &["baseline"]);
    assert_eq!(history_lines(root), [appended_hash, opened_hash.clone()]);
    build();
    assert_eq!(compatible_of(out.path(), UNIT), [opened_hash]);
}

#[test]
fn opening_an_enum_restarts_history_before_an_append() {
    opening_restarts_history("enum", 1, 2, false);
}

#[test]
fn opening_an_enum_set_restarts_history_before_an_append() {
    opening_restarts_history("enumset", 0, 1, false);
}

#[test]
fn opening_a_remote_enum_restarts_history_before_an_append() {
    opening_restarts_history("enum", 1, 2, true);
}

#[test]
fn opening_a_remote_enum_set_restarts_history_before_an_append() {
    opening_restarts_history("enumset", 0, 1, true);
}

/// Lowering a nested count retires an instance number, and raising the count
/// again gives the same instance a new number. Each step is compatible, but a
/// consumer built before the first step addresses the retired number.
#[test]
fn lowering_a_nested_count_restarts_history_before_it_is_raised_again() {
    let dir = TempDir::new("nested-count-history");
    let out = TempDir::new("nested-count-history-out");
    let root = dir.path();
    dir.write("ridl.toml", MANIFEST);
    let write = |count: u32| {
        dir.write(
            "cluster.ridl",
            &format!(
                "package veh.cluster\ninterface Seat {{ command c() }}\ninterface Car {{ s : [Seat; {count}] }}\n"
            ),
        );
    };
    write(3);
    lock(root);
    publish(root);
    write(2);
    let (code, _, stderr) = ridl(&[
        "lock".as_ref(),
        root.as_os_str(),
        "--retire".as_ref(),
        "Car.s.2".as_ref(),
    ]);
    assert_eq!(code, 0, "the instance is retired: {stderr}");
    build_catalog(root, out.path());
    assert!(compatible_of(out.path(), UNIT).is_empty());
    publish(root);
    let lowered = history_lines(root);
    assert_eq!(lowered.len(), 1);
    write(3);
    lock(root);
    build_catalog(root, out.path());
    assert_eq!(compatible_of(out.path(), UNIT), lowered);
    publish(root);
    let raised = history_lines(root);
    assert_eq!(raised.len(), 2);
    assert_eq!(raised[1..], lowered);
}

#[test]
fn unmarked_history_trusts_only_the_head() {
    let dir = TempDir::new("legacy-history");
    let out = TempDir::new("legacy-history-out");
    let root = set_source(&dir, BASE);
    publish(&root);
    set_source(&dir, APPENDED);
    publish(&root);
    let path = baseline_dir(&root).join(format!("{UNIT}.catalogs"));
    let hashes = history_lines(&root);
    assert_eq!(hashes.len(), 2);
    std::fs::write(&path, format!("# old history\n{}\n", hashes.join("\n"))).unwrap();
    build_catalog(&root, out.path());
    assert!(compatible_of(out.path(), UNIT).is_empty());
    set_source(&dir, APPENDED_TWICE);
    build_catalog(&root, out.path());
    assert_eq!(compatible_of(out.path(), UNIT), &hashes[..1]);
    let new_hash = hex_of_bytes(&describe(out.path(), UNIT)["hash"]);
    publish(&root);
    assert_eq!(history_lines(&root), [new_hash, hashes[0].clone()]);
    build_catalog(&root, out.path());
    assert_eq!(compatible_of(out.path(), UNIT), &hashes[..1]);
}

#[test]
fn an_opening_restarts_the_reaching_unit_only() {
    let dir = TempDir::new("opening-attribution");
    let out = TempDir::new("opening-attribution-out");
    let strict = "package veh.cluster\nenum Mode { A = 1 }\n";
    let body =
        "package veh.body\nimport veh.cluster.Mode\ninterface Lights { query read(): Mode }\n";
    let root = write_two_units(&dir, strict, body);
    dir.write(
        "ridl.toml",
        "[workspace]\nmembers = [\"cluster\", \"body\", \"other\"]\n",
    );
    dir.write("other/ridl.toml", "[package]\nname = \"veh.other\"\n");
    dir.write("other/other.ridl", &BODY.replace("veh.body", "veh.other"));
    lock(&root);
    publish(&root);
    let old_body = history_lines_of(&root, "veh.body")[0].clone();
    let old_other = history_lines_of(&root, "veh.other")[0].clone();
    dir.write("cluster/cluster.ridl", &strict.replace("enum", "open enum"));
    dir.write(
        "other/other.ridl",
        &BODY_APPENDED.replace("veh.body", "veh.other"),
    );
    lock(&root);
    build_catalog(&root, out.path());
    let new_body = hex_of_bytes(&describe(out.path(), "veh.body")["hash"]);
    let new_other = hex_of_bytes(&describe(out.path(), "veh.other")["hash"]);
    assert_ne!(old_body, new_body);
    assert_ne!(old_other, new_other);
    assert!(compatible_of(out.path(), "veh.body").is_empty());
    assert_eq!(
        compatible_of(out.path(), "veh.other"),
        std::slice::from_ref(&old_other)
    );
    publish(&root);
    assert_eq!(history_lines_of(&root, "veh.body"), [new_body]);
    assert_eq!(history_lines_of(&root, "veh.other"), [new_other, old_other]);
}

/// The standard error of a catalog build and of a publication that follows it.
fn history_notes(root: &Path, out: &Path) -> [String; 2] {
    let (code, built) = build(root, out, "catalog");
    assert_eq!(code, 0, "{built}");
    let (code, published) = baseline(root);
    assert_eq!(code, 0, "{published}");
    [built, published]
}

const DROPPED_NOTE: &str = "note: unit `veh.cluster`: dropped 1 earlier catalog hash";
const RESTART_NOTE: &str = "note: unit `veh.cluster`: the history of compatible catalogs restarts";

/// Dropping the older hashes of an unmarked file is reported, once: the file
/// that the publication writes has the marker.
#[test]
fn dropping_unmarked_hashes_is_reported() {
    let dir = TempDir::new("unmarked-note");
    let out = TempDir::new("unmarked-note-out");
    let root = set_source(&dir, BASE);
    publish(&root);
    set_source(&dir, APPENDED);
    publish(&root);
    let path = baseline_dir(&root).join(format!("{UNIT}.catalogs"));
    std::fs::write(&path, format!("{}\n", history_lines(&root).join("\n"))).unwrap();
    for stderr in history_notes(&root, out.path()) {
        assert!(stderr.contains(DROPPED_NOTE), "{stderr}");
        assert!(!stderr.contains(RESTART_NOTE), "{stderr}");
    }
    for stderr in history_notes(&root, out.path()) {
        assert!(!stderr.contains(DROPPED_NOTE), "{stderr}");
    }
}

/// An unmarked file with one hash loses nothing, so nothing is reported.
#[test]
fn an_unmarked_file_with_one_hash_draws_no_note() {
    let dir = TempDir::new("unmarked-single-note");
    let out = TempDir::new("unmarked-single-note-out");
    let root = set_source(&dir, BASE);
    publish(&root);
    let path = baseline_dir(&root).join(format!("{UNIT}.catalogs"));
    std::fs::write(&path, format!("{}\n", history_lines(&root).join("\n"))).unwrap();
    for stderr in history_notes(&root, out.path()) {
        assert!(!stderr.contains("note: unit"), "{stderr}");
    }
}

/// A compatible change that restarts the history is reported, because no
/// breaking verdict announces it. A composing change and a breaking change
/// draw no such note.
#[test]
fn only_a_restart_on_a_compatible_change_is_reported() {
    let source = |declaration: &str, interface: &str| {
        format!("package veh.cluster\n{declaration}\ninterface I {{ {interface} }}\n")
    };
    let closed = "enum Mode { A = 1 }";
    let read = "query read(): Mode";
    for (name, declaration, interface, expected) in [
        ("opened", "open enum Mode { A = 1 }", read, true),
        (
            "appended",
            closed,
            "query read(): Mode\n query more(): Mode",
            false,
        ),
        ("broken", "enum Mode { A = 2 }", read, false),
        ("both", "open enum Mode { A = 2 }", read, false),
    ] {
        let dir = TempDir::new(&format!("restart-note-{name}"));
        let out = TempDir::new(&format!("restart-note-{name}-out"));
        let root = set_source(&dir, &source(closed, read));
        publish(&root);
        set_source(&dir, &source(declaration, interface));
        for stderr in history_notes(&root, out.path()) {
            assert_eq!(stderr.contains(RESTART_NOTE), expected, "{name}: {stderr}");
            assert!(
                !stderr.contains("lacks the resolved names"),
                "{name}: {stderr}"
            );
        }
    }
}

/// The descriptor and the codegen model of one build carry the same interface
/// hash when the interface reaches a type of a remote package, and a change of
/// that type moves it.
#[test]
fn the_interface_hash_of_a_remote_type_is_the_same_in_both_outputs() {
    let dir = TempDir::new("interface-hash-remote");
    let home = TempDir::new("interface-hash-remote-home");
    let out = TempDir::new("interface-hash-remote-out");
    let root = dir.path();
    let build = |max: u32| {
        vendored_pin(&dir, &format!("type S: integer [0..{max}]\n"));
        dir.write(
            "cluster.ridl",
            "package veh.cluster\nimport dep.S\ninterface I { signal read: S @10ms }\n",
        );
        remote_command(root, home.path(), &["lock"]);
        remote_command(
            root,
            home.path(),
            &[
                "build",
                "--emit",
                "catalog,codegen-model",
                "--out-dir",
                out.path().to_str().unwrap(),
            ],
        );
        let descriptor = hex_of_bytes(&describe(out.path(), UNIT)["interfaces"][0]["hash"]);
        let model = std::fs::read_to_string(out.path().join(format!("{UNIT}.codegen.json")))
            .expect("the codegen model is written");
        let model: serde_json::Value = serde_json::from_str(&model).expect("the model is JSON");
        let hash = model["interfaces"][0]["hash"].as_str().expect("a hash");
        assert_eq!(base64_to_hex(hash), descriptor);
        descriptor
    };
    assert_ne!(build(10), build(20));
}

#[test]
fn legacy_clause_history() {
    let dir = TempDir::new("legacy-clause");
    let source = "package veh.cluster\ntype Count: integer [0..100]\nconst limit: Count = 10\ninterface Api { command set(level: Count) [require level <= limit] @[..50ms] }";
    let root = set_source(&dir, source);
    publish(&root);
    let snapshot = baseline_dir(&root).join("veh.cluster.ir.json");
    let mut package = ridl_ir::v2::load_ir_json(&snapshot).unwrap();
    let mut value = serde_json::to_value(&package).unwrap();
    let clause = value
        .pointer_mut("/interfaces/0/interactions/0/commandDef/contracts/0")
        .unwrap();
    clause.as_object_mut().unwrap().remove("tree");
    package = ridl_ir::v2::from_json(&value.to_string()).unwrap();
    let context =
        ridlc::baseline_context::capture_context(&[&package], &[], &Default::default()).unwrap();
    let restore = || {
        std::fs::write(&snapshot, ridl_ir::v2::to_json_pretty(&package).unwrap()).unwrap();
        ridlc::baseline_context::write_context(&baseline_dir(&root), &context).unwrap();
    };
    restore();
    let first = history_lines(&root);
    let history = baseline_dir(&root).join("veh.cluster.catalogs");
    let text = std::fs::read_to_string(&history).unwrap();
    std::fs::write(&history, format!("{text}{}\n", "ab".repeat(32))).unwrap();
    let previous = history_lines(&root);
    publish(&root);
    assert_eq!(history_lines(&root), previous);
    restore();
    set_source(&dir, &source.replace(" }", " signal limit: Count @10ms }"));
    let (code, stderr) = baseline(&root);
    assert_eq!(code, 0, "{stderr}");
    assert!(
        !stderr.contains("the history of compatible catalogs restarts"),
        "a breaking change draws no note: {stderr}"
    );
    let lines = history_lines(&root);
    assert_eq!(lines.len(), 1);
    assert_ne!(lines, first);
}

/// An unchanged source whose clause names an imported constant: the older
/// snapshot does not show what the name meant, so both commands say so and
/// drop the earlier catalogs, with exit 0.
#[test]
fn an_older_snapshot_with_an_imported_constant_restarts_the_history() {
    let dir = TempDir::new("legacy-import");
    let out = TempDir::new("legacy-import-out");
    let source = "package veh.cluster\nimport veh.cluster.base.LIMIT\nimport veh.cluster.base.Count\ninterface Api { command set(level: Count) [require level <= LIMIT] @[..50ms] }";
    dir.write(
        "base/base.ridl",
        "package veh.cluster.base\ntype Count: integer [0..100]\nconst LIMIT: Count = 10\n",
    );
    let root = set_source(&dir, source);
    publish(&root);
    // The snapshots and the history as the release before clause trees wrote them.
    let packages: Vec<_> = ["veh.cluster", "veh.cluster.base"]
        .into_iter()
        .map(|name| {
            let snapshot = baseline_dir(&root).join(format!("{name}.ir.json"));
            let mut package = ridl_ir::v2::load_ir_json(&snapshot).unwrap();
            for interface in &mut package.interfaces {
                let Some(ridl_ir::v2::decl::Kind::CommandDef(set)) =
                    &mut interface.interactions[0].kind
                else {
                    panic!("the fixture has one command")
                };
                set.contracts[0].tree = None;
            }
            std::fs::write(snapshot, ridl_ir::v2::to_json_pretty(&package).unwrap()).unwrap();
            package
        })
        .collect();
    let packages: Vec<_> = packages.iter().collect();
    let context =
        ridlc::baseline_context::capture_context(&packages, &[], &Default::default()).unwrap();
    ridlc::baseline_context::write_context(&baseline_dir(&root), &context).unwrap();
    let head: String = ridl_ir::catalog_hash::catalog_hash(UNIT, &packages)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let earlier = "ab".repeat(32);
    std::fs::write(
        baseline_dir(&root).join(format!("{UNIT}.catalogs")),
        format!("# history rules: 1\n{head}\n{earlier}\n"),
    )
    .unwrap();
    for stderr in history_notes(&root, out.path()) {
        assert!(stderr.contains("lacks the resolved names"), "{stderr}");
    }
    let compatible = &describe(out.path(), UNIT)["compatible"];
    assert_eq!(compatible.as_array().map(Vec::len), Some(0), "{compatible}");
    let lines = history_lines(&root);
    assert_eq!(lines.len(), 1);
    assert_ne!(lines, [head]);
}

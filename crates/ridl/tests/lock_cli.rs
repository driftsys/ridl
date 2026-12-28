//! Integration tests for `ridl lock` (lock design §5): plain allocation,
//! `--rename` and `--retire`, one test per exit-code clause of the design's
//! §5 row and per `ridl lock` cell of its §4 table, each against the built
//! binary — the way ADR-0010 decision 1's cells are verified. Every test that
//! must write nothing asserts the lock file byte-identical afterwards.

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
            "ridl-lock-{label}-{}-{}",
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

const MANIFEST: &str = "[package]\nname = \"veh.hvac\"\nversion = \"1.0.0\"\n";
const HMI_MANIFEST: &str = "[package]\nname = \"veh.hmi\"\nversion = \"1.0.0\"\n";
const HMI_SESSION: &str = "package veh.hmi
type Level: integer [0..9]
interface Session { signal s : Level @[100ms..1s] }
";
const HMI_SPEED: &str = "package veh.hmi.cluster
import veh.hmi.Level
interface Speed { signal v : Level @[100ms..1s] }
";
const DOOR_MANIFEST: &str = "[package]\nname = \"veh.door\"\nversion = \"1.0.0\"\n";
const HEADER: &str = "# interfaces.lock — written by ridl lock; do not edit by hand.\n";

/// Two interfaces whose file order (`Zone`, `Cabin`) is not the byte order
/// of their names, so the allocation order shows.
const ZONE_AND_CABIN: &str = "package veh.hvac
type State: integer [0..1]
interface Zone { signal z : State @[100ms..1s] }
interface Cabin { signal c : State @[100ms..1s] }
";

/// `Cabin` alone.
const CABIN: &str = "package veh.hvac
type State: integer [0..1]
interface Cabin { signal c : State @[100ms..1s] }
";

/// `Cabin` and a service with an inline shape.
const CABIN_AND_REAR: &str = "package veh.hvac
type State: integer [0..1]
interface Cabin { signal c : State @[100ms..1s] }
service Rear { signal r : State @[100ms..1s] }
";

/// `Cabin` beside a type whose bounds are inverted — TYPL-104, a compile
/// error that is not RIDL-409.
const CABIN_WITH_AN_ERROR: &str = "package veh.hvac
type State: integer [0..1]
type Bad: integer [10..0]
interface Cabin { signal c : State @[100ms..1s] }
";

/// A second member for the workspace fixtures.
const DOOR: &str = "package veh.door
type Latch: integer [0..1]
interface Door { signal d : Latch @[100ms..1s] }
";

/// The second member with a compile error (TYPL-104).
const DOOR_WITH_AN_ERROR: &str = "package veh.door
type Latch: integer [10..0]
interface Door { signal d : Latch @[100ms..1s] }
";

/// Lays out a one-package workspace holding `source` and returns its root.
fn package_workspace(dir: &TempDir, source: &str) -> PathBuf {
    dir.write("ridl.toml", MANIFEST);
    dir.write("hvac.ridl", source);
    dir.path().to_path_buf()
}

/// Lays out a two-member workspace (`hvac`, then `door`) and returns its root.
fn two_member_workspace(dir: &TempDir, hvac: &str, door: &str) -> PathBuf {
    dir.write("ridl.toml", "[workspace]\nmembers = [\"hvac\", \"door\"]\n");
    dir.write("hvac/ridl.toml", MANIFEST);
    dir.write("hvac/hvac.ridl", hvac);
    dir.write("door/ridl.toml", DOOR_MANIFEST);
    dir.write("door/door.ridl", door);
    dir.path().to_path_buf()
}

/// Lays out one unit `veh.hmi` whose root package holds `root_source` and
/// whose subpackage `veh.hmi.cluster` holds `sub_source`, and returns its root.
fn unit_with_subpackage(dir: &TempDir, root_source: &str, sub_source: &str) -> PathBuf {
    dir.write("ridl.toml", HMI_MANIFEST);
    dir.write("hmi.ridl", root_source);
    dir.write("cluster/speed.ridl", sub_source);
    dir.path().to_path_buf()
}

/// The text of `<root>/interfaces.lock`.
fn read_lock(root: &Path) -> String {
    std::fs::read_to_string(root.join("interfaces.lock")).expect("the lock file exists")
}

/// `ridl lock <root> [flags]`.
fn lock(root: &Path, flags: &[&str]) -> (i32, String, String) {
    let mut args: Vec<&std::ffi::OsStr> = vec!["lock".as_ref(), root.as_os_str()];
    args.extend(
        flags
            .iter()
            .map(|flag| -> &std::ffi::OsStr { flag.as_ref() }),
    );
    ridl(&args)
}

/// `ridl check <root>`'s exit code and stderr.
fn check(root: &Path) -> (i32, String) {
    let (code, _, stderr) = ridl(&["check".as_ref(), root.as_os_str()]);
    (code, stderr)
}

// --- §5 exit 0: the file is written, or there is nothing to change ---------

/// A lock that starts with one byte order mark is read as the same lock
/// without it. `ridl lock` leaves the file as it is when there is nothing to
/// write, and writes it without the mark when it rewrites it.
#[test]
fn a_lock_with_a_byte_order_mark_is_read_and_rewritten_without_it() {
    let dir = TempDir::new("byte-order-mark");
    dir.write("ridl.toml", MANIFEST);
    dir.write("a.ridl", "package veh.hvac\ninterface Zone {}\n");
    let marked = format!("\u{feff}{HEADER}next 2\nZone 1\n");
    let lock_path = dir.write("interfaces.lock", &marked);
    let args = ["lock".as_ref(), dir.path().as_os_str()];

    let (code, stdout, stderr) = ridl(&args);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert_eq!(stdout, "");
    assert_eq!(std::fs::read_to_string(&lock_path).expect("read"), marked);

    dir.write(
        "a.ridl",
        "package veh.hvac\ninterface Zone {}\ninterface Cabin {}\n",
    );
    let (code, stdout, stderr) = ridl(&args);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert_eq!(stdout, "allocated Cabin 2\n");
    assert_eq!(
        std::fs::read_to_string(&lock_path).expect("read"),
        format!("{HEADER}next 3\nZone 1\nCabin 2\n")
    );
}

/// §4 row 1, `ridl lock` column: plain `ridl lock` allocates every
/// declaration with no entry, in byte order of the name from `next` — the
/// numbers the checker showed as provisional — and writes the file. A second
/// run finds nothing to change.
#[test]
fn plain_lock_allocates_every_provisional_interface_and_exits_zero() {
    let dir = TempDir::new("allocate");
    let root = package_workspace(&dir, ZONE_AND_CABIN);
    assert!(!root.join("interfaces.lock").exists());

    let (code, stdout, stderr) = lock(&root, &[]);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert_eq!(stdout, "allocated Cabin 1\nallocated Zone 2\n");
    assert_eq!(
        read_lock(&root),
        format!("{HEADER}next 3\nCabin 1\nZone 2\n")
    );

    let (code, stderr) = check(&root);
    assert_eq!(code, 0, "the package checks clean with its lock: {stderr}");

    let (code, stdout, stderr) = lock(&root, &[]);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert_eq!(stdout, "", "nothing to allocate on the second run");
    assert_eq!(
        read_lock(&root),
        format!("{HEADER}next 3\nCabin 1\nZone 2\n")
    );
}

/// §5 exit 0, "there is nothing to change": a lock that already holds every
/// declaration is left byte for byte as it is — the writer is not run over
/// it, so a hand-formatted file (entries out of number order, a comment) is
/// not rewritten.
#[test]
fn plain_lock_with_nothing_to_change_exits_zero_and_writes_nothing() {
    let dir = TempDir::new("nothing");
    let root = package_workspace(&dir, ZONE_AND_CABIN);
    let text = format!("{HEADER}# kept as written\nnext 3\nZone 2\nCabin 1\n");
    dir.write("interfaces.lock", &text);

    let (code, stdout, stderr) = lock(&root, &[]);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert_eq!(stdout, "");
    assert_eq!(read_lock(&root), text, "byte-identical");
}

/// Design §2: a package with no interfaces never gets a lock file.
#[test]
fn a_package_with_no_interfaces_gets_no_lock_file() {
    let dir = TempDir::new("no-interfaces");
    let root = package_workspace(&dir, "package veh.hvac\ntype State: integer [0..1]\n");

    let (code, stdout, stderr) = lock(&root, &[]);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert_eq!(stdout, "");
    assert!(!root.join("interfaces.lock").exists(), "no file is created");
}

// --- §5 exit 1: a diagnostic error over the source, nothing written --------

/// §5 exit 1 and §4 row 2, `ridl lock` column: plain `ridl lock` over a live
/// entry with no declaration is RIDL-409, exit 1, and nothing is written —
/// a retire is a recorded departure, never inferred.
#[test]
fn plain_lock_refuses_an_orphan_entry_with_ridl_409_and_writes_nothing() {
    let dir = TempDir::new("orphan");
    let root = package_workspace(&dir, ZONE_AND_CABIN);
    let text = format!("{HEADER}next 3\nCabin 1\nLegacy 2\n");
    dir.write("interfaces.lock", &text);

    let (code, stdout, stderr) = lock(&root, &[]);
    assert_eq!(code, 1, "stderr:\n{stderr}");
    assert_eq!(stdout, "");
    assert!(stderr.contains("error[RIDL-409]"), "stderr:\n{stderr}");
    assert!(stderr.contains("--retire Legacy"), "stderr:\n{stderr}");
    assert_eq!(
        read_lock(&root),
        text,
        "byte-identical: `Zone` was not allocated"
    );
}

/// §5 exit 1: a malformed lock file — conflict markers included — is
/// RIDL-410, exit 1, and nothing is written.
#[test]
fn a_malformed_lock_is_ridl_410_and_nothing_is_written() {
    let dir = TempDir::new("malformed");
    let root = package_workspace(&dir, ZONE_AND_CABIN);
    let text = format!("{HEADER}next 3\n<<<<<<< HEAD\nCabin 1\n=======\nZone 1\n>>>>>>> feature\n");
    dir.write("interfaces.lock", &text);

    let (code, stdout, stderr) = lock(&root, &[]);
    assert_eq!(code, 1, "stderr:\n{stderr}");
    assert_eq!(stdout, "");
    assert!(stderr.contains("error[RIDL-410]"), "stderr:\n{stderr}");
    assert_eq!(read_lock(&root), text, "byte-identical");
}

/// PD-6: `ridl lock` over a workspace compiles every package first. A
/// compile error in one member exits 1 and writes no member's file — the
/// clean member is not allocated either.
#[test]
fn a_compile_error_in_one_package_writes_no_package_file() {
    let dir = TempDir::new("one-bad-member");
    let root = two_member_workspace(&dir, ZONE_AND_CABIN, DOOR_WITH_AN_ERROR);

    let (code, stdout, stderr) = lock(&root, &[]);
    assert_eq!(code, 1, "stderr:\n{stderr}");
    assert_eq!(stdout, "");
    assert!(stderr.contains("error[TYPL-104]"), "stderr:\n{stderr}");
    assert!(
        !root.join("hvac/interfaces.lock").exists(),
        "the clean member's file is not written"
    );
    assert!(!root.join("door/interfaces.lock").exists());
}

/// §5 text: `--rename` and `--retire` run with RIDL-409 present, but any
/// other compile error still exits 1, and nothing is written.
#[test]
fn rename_with_another_compile_error_exits_one() {
    let dir = TempDir::new("retire-with-error");
    let root = package_workspace(&dir, CABIN_WITH_AN_ERROR);
    let text = format!("{HEADER}next 3\nCabin 1\nLegacy 2\n");
    dir.write("interfaces.lock", &text);

    let (code, stdout, stderr) = lock(&root, &["--retire", "Legacy"]);
    assert_eq!(code, 1, "stderr:\n{stderr}");
    assert_eq!(stdout, "");
    assert!(stderr.contains("error[TYPL-104]"), "stderr:\n{stderr}");
    assert_eq!(read_lock(&root), text, "byte-identical");
}

// --- §5 exit 2: the tool could not answer ----------------------------------

/// §5 exit 2: the path is missing.
#[test]
fn a_missing_path_exits_two() {
    let dir = TempDir::new("missing");
    let missing = dir.path().join("nowhere");
    let (code, stdout, stderr) = lock(&missing, &[]);
    assert_eq!(code, 2, "stderr:\n{stderr}");
    assert_eq!(stdout, "");
    assert!(stderr.contains("does not exist"), "stderr:\n{stderr}");
}

/// §5 exit 2, "a bad flag": a `--rename` that is not `OLD=NEW`, or a key
/// that is not a lock key, is refused before anything is compiled or written.
#[test]
fn a_flag_that_does_not_parse_exits_two() {
    let dir = TempDir::new("bad-flag");
    let root = package_workspace(&dir, ZONE_AND_CABIN);
    let text = format!("{HEADER}next 3\nCabin 1\nLegacy 2\n");
    dir.write("interfaces.lock", &text);

    let (code, _, stderr) = lock(&root, &["--rename", "Legacy"]);
    assert_eq!(code, 2, "stderr:\n{stderr}");
    assert!(stderr.contains("takes OLD=NEW"), "stderr:\n{stderr}");

    let (code, _, stderr) = lock(&root, &["--rename", "Legacy=zo-ne"]);
    assert_eq!(code, 2, "stderr:\n{stderr}");
    assert!(stderr.contains("is not a lock key"), "stderr:\n{stderr}");

    let (code, _, stderr) = lock(&root, &["--retire", "service:"]);
    assert_eq!(code, 2, "stderr:\n{stderr}");
    assert!(stderr.contains("is not a lock key"), "stderr:\n{stderr}");

    assert_eq!(read_lock(&root), text, "byte-identical");
}

/// §5 exit 2: `--rename` naming no live entry.
#[test]
fn rename_naming_no_live_entry_exits_two() {
    let dir = TempDir::new("rename-absent");
    let root = package_workspace(&dir, ZONE_AND_CABIN);
    let text = format!("{HEADER}next 3\nCabin 1\nOld 2 retired\n");
    dir.write("interfaces.lock", &text);

    let (code, stdout, stderr) = lock(&root, &["--rename", "Legacy=Zone"]);
    assert_eq!(code, 2, "stderr:\n{stderr}");
    assert_eq!(stdout, "");
    assert!(
        stderr.contains("no live entry `Legacy`"),
        "stderr:\n{stderr}"
    );

    let (code, _, stderr) = lock(&root, &["--rename", "Old=Zone"]);
    assert_eq!(code, 2, "a retired entry is not live: {stderr}");
    assert!(stderr.contains("no live entry `Old`"), "stderr:\n{stderr}");
    assert_eq!(read_lock(&root), text, "byte-identical");
}

/// §5 exit 2: `--rename` to a `NEW` that is not a declaration without an
/// entry — a declaration that already has one, or no declaration at all.
#[test]
fn rename_to_a_name_that_is_not_an_unentered_declaration_exits_two() {
    let dir = TempDir::new("rename-bad-new");
    let root = package_workspace(&dir, ZONE_AND_CABIN);
    let text = format!("{HEADER}next 3\nCabin 1\nLegacy 2\n");
    dir.write("interfaces.lock", &text);

    let (code, stdout, stderr) = lock(&root, &["--rename", "Legacy=Cabin"]);
    assert_eq!(code, 2, "`Cabin` has its entry: {stderr}");
    assert_eq!(stdout, "");
    assert!(
        stderr.contains("`Cabin` is not a declaration without an entry"),
        "stderr:\n{stderr}"
    );

    let (code, _, stderr) = lock(&root, &["--rename", "Legacy=Nope"]);
    assert_eq!(code, 2, "`Nope` is not declared: {stderr}");
    assert!(
        stderr.contains("`Nope` is not a declaration without an entry"),
        "stderr:\n{stderr}"
    );
    assert_eq!(read_lock(&root), text, "byte-identical");
}

/// §5 exit 2: `--retire` naming a still-declared interface, or no live entry.
#[test]
fn retire_of_a_still_declared_interface_exits_two() {
    let dir = TempDir::new("retire-declared");
    let root = package_workspace(&dir, ZONE_AND_CABIN);
    let text = format!("{HEADER}next 3\nCabin 1\nZone 2\n");
    dir.write("interfaces.lock", &text);

    let (code, stdout, stderr) = lock(&root, &["--retire", "Cabin"]);
    assert_eq!(code, 2, "stderr:\n{stderr}");
    assert_eq!(stdout, "");
    assert!(
        stderr.contains("`Cabin` is still declared"),
        "stderr:\n{stderr}"
    );

    let (code, _, stderr) = lock(&root, &["--retire", "Absent"]);
    assert_eq!(code, 2, "stderr:\n{stderr}");
    assert!(
        stderr.contains("no live entry `Absent`"),
        "stderr:\n{stderr}"
    );
    assert_eq!(read_lock(&root), text, "byte-identical");
}

/// §5 exit 2 over a unit: `--retire cluster.Speed` while `Speed` is still
/// declared in the subpackage `cluster`, not in the unit's root package.
#[test]
fn retire_of_a_still_declared_subpackage_interface_exits_two() {
    let dir = TempDir::new("retire-declared-subpackage");
    let root = unit_with_subpackage(&dir, HMI_SESSION, HMI_SPEED);
    let text = format!("{HEADER}next 3\nSession 1\ncluster.Speed 2\n");
    dir.write("interfaces.lock", &text);

    let (code, stdout, stderr) = lock(&root, &["--retire", "cluster.Speed"]);
    assert_eq!(code, 2, "stderr:\n{stderr}");
    assert_eq!(stdout, "");
    assert!(
        stderr.contains("`cluster.Speed` is still declared"),
        "stderr:\n{stderr}"
    );
    assert_eq!(read_lock(&root), text, "byte-identical");
}

/// §5 exit 2: either flag over more than one unit. `PATH` must resolve to
/// exactly one unit; nothing is written.
#[test]
fn rename_over_more_than_one_unit_exits_two() {
    let dir = TempDir::new("two-units");
    let root = two_member_workspace(&dir, ZONE_AND_CABIN, DOOR);
    let hvac = format!("{HEADER}next 3\nCabin 1\nLegacy 2\n");
    dir.write("hvac/interfaces.lock", &hvac);

    let (code, stdout, stderr) = lock(&root, &["--rename", "Legacy=Zone"]);
    assert_eq!(code, 2, "stderr:\n{stderr}");
    assert_eq!(stdout, "");
    assert!(stderr.contains("holds 2 units"), "stderr:\n{stderr}");

    let (code, _, stderr) = lock(&root, &["--retire", "Legacy"]);
    assert_eq!(code, 2, "stderr:\n{stderr}");
    assert_eq!(read_lock(&root.join("hvac")), hvac, "byte-identical");
    assert!(!root.join("door/interfaces.lock").exists());

    // Named directly, the member is one unit and the edit runs.
    let (code, stdout, stderr) = lock(&root.join("hvac"), &["--rename", "Legacy=Zone"]);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert_eq!(stdout, "renamed Legacy Zone 2\n");
}

/// A member path loads the whole workspace, and plain `ridl lock` allocates
/// in that unit only: the sibling unit's lock is not written.
#[test]
fn lock_on_a_member_allocates_in_that_unit_only() {
    let dir = TempDir::new("member-allocate");
    let root = two_member_workspace(&dir, ZONE_AND_CABIN, DOOR);

    let (code, stdout, stderr) = lock(&root.join("hvac"), &[]);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert!(stdout.contains("allocated"), "stdout:\n{stdout}");
    assert!(root.join("hvac/interfaces.lock").exists());
    assert!(!root.join("door/interfaces.lock").exists());
}

/// Whether `chmod 0o555` actually denies this process a write.
///
/// uid 0 and `CAP_DAC_OVERRIDE` both bypass the permission bits, so a test
/// that makes a directory read-only has nothing to assert there. This probes
/// the property directly instead of reading the uid, so it is right for the
/// capability case as well as for root. A setup step that fails reports `true`
/// where it can return at all, and `TempDir::new` panics outright; either way a
/// temp directory the probe cannot use fails the test rather than silently
/// skipping it.
fn mode_555_denies_writes() -> bool {
    use std::os::unix::fs::PermissionsExt;

    let dir = TempDir::new("perm-probe");
    let sub = dir.path().join("sub");
    if std::fs::create_dir_all(&sub).is_err() {
        return true;
    }
    if std::fs::set_permissions(&sub, std::fs::Permissions::from_mode(0o555)).is_err() {
        return true;
    }
    let denied = std::fs::write(sub.join("probe"), b"x").is_err();
    let _ = std::fs::set_permissions(&sub, std::fs::Permissions::from_mode(0o755));
    denied
}

/// §5 exit 2: an I/O failure writing the file.
///
/// The test is a no-op where `chmod` does not restrict the running process —
/// uid 0, or any process holding `CAP_DAC_OVERRIDE` — because the write it
/// expects to fail succeeds and the assertions would be vacuous
/// (driftsys/ridl#430).
#[test]
fn an_unwritable_lock_file_exits_two() {
    use std::os::unix::fs::PermissionsExt;

    if !mode_555_denies_writes() {
        eprintln!(
            "skipped: chmod 0o555 does not deny this process a write, so the \
             lock file is writable (driftsys/ridl#430)"
        );
        return;
    }

    // Restores the directory's permissions on scope exit, panic or not, so a
    // failed assertion never leaves a read-only directory behind for the
    // `TempDir`'s own `Drop` to trip over.
    struct RestorePermissions(PathBuf);
    impl Drop for RestorePermissions {
        fn drop(&mut self) {
            let _ = std::fs::set_permissions(&self.0, std::fs::Permissions::from_mode(0o755));
        }
    }

    let dir = TempDir::new("unwritable");
    let root = package_workspace(&dir, ZONE_AND_CABIN);
    std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o555))
        .expect("chmod the package directory read-only");
    let _restore = RestorePermissions(root.clone());

    let (code, stdout, stderr) = lock(&root, &[]);
    assert_eq!(code, 2, "stderr:\n{stderr}");
    assert_eq!(stdout, "", "nothing is reported as allocated");
    assert!(stderr.contains("cannot write"), "stderr:\n{stderr}");
    assert!(stderr.contains("interfaces.lock"), "stderr:\n{stderr}");
}

// --- §4, the `ridl lock` column ---------------------------------------------

/// §4 row 2: `--retire Old` marks the line retired, keeps its number and
/// `next`, and runs with RIDL-409 present — it is that diagnostic's fix, so
/// the package checks clean afterwards.
#[test]
fn retire_marks_the_line_retired() {
    let dir = TempDir::new("retire");
    let root = package_workspace(&dir, CABIN);
    dir.write(
        "interfaces.lock",
        &format!("{HEADER}next 3\nCabin 1\nLegacy 2\n"),
    );
    let (code, stderr) = check(&root);
    assert_eq!(code, 1, "RIDL-409 before the retire: {stderr}");

    let (code, stdout, stderr) = lock(&root, &["--retire", "Legacy"]);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert_eq!(stdout, "retired Legacy 2\n");
    assert!(
        !stderr.contains("RIDL-409"),
        "the fixed diagnostic is not rendered: {stderr}"
    );
    assert_eq!(
        read_lock(&root),
        format!("{HEADER}next 3\nCabin 1\nLegacy 2 retired\n")
    );

    let (code, stderr) = check(&root);
    assert_eq!(code, 0, "the retire is recorded: {stderr}");
}

/// §4 row 3: `--rename Old=New` rewrites the line in place, keeps the
/// number and `next`, allocates nothing, and runs with RIDL-409 present.
#[test]
fn rename_rewrites_the_line_in_place() {
    let dir = TempDir::new("rename");
    let root = package_workspace(&dir, ZONE_AND_CABIN);
    dir.write(
        "interfaces.lock",
        &format!("{HEADER}next 3\nCabin 1\nLegacy 2\n"),
    );
    let (code, stderr) = check(&root);
    assert_eq!(code, 1, "RIDL-409 before the rename: {stderr}");

    let (code, stdout, stderr) = lock(&root, &["--rename", "Legacy=Zone"]);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert_eq!(stdout, "renamed Legacy Zone 2\n");
    assert_eq!(
        read_lock(&root),
        format!("{HEADER}next 3\nCabin 1\nZone 2\n"),
        "the line is rewritten; `next` does not move"
    );

    let (code, stderr) = check(&root);
    assert_eq!(code, 0, "the rename is recorded: {stderr}");
}

/// §4 row 6: a lock line deleted by hand. Plain `ridl lock` allocates a new
/// number to the kept declaration — `next` was never lowered, so the old
/// number is not reused.
#[test]
fn a_hand_deleted_line_gets_a_fresh_number() {
    let dir = TempDir::new("hand-deleted");
    let root = package_workspace(&dir, ZONE_AND_CABIN);
    // `Zone 2` was deleted by hand; `next 3` stands.
    dir.write("interfaces.lock", &format!("{HEADER}next 3\nCabin 1\n"));

    let (code, stdout, stderr) = lock(&root, &[]);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert_eq!(stdout, "allocated Zone 3\n");
    assert_eq!(
        read_lock(&root),
        format!("{HEADER}next 4\nCabin 1\nZone 3\n")
    );
}

/// PD-13: over more than one unit, each output line is prefixed with the
/// unit directory relative to `PATH` and a colon; each unit's own file is
/// written.
#[test]
fn workspace_output_prefixes_each_unit_path() {
    let dir = TempDir::new("workspace");
    let root = two_member_workspace(&dir, ZONE_AND_CABIN, DOOR);

    let (code, stdout, stderr) = lock(&root, &[]);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert_eq!(
        stdout,
        "hvac: allocated Cabin 1\nhvac: allocated Zone 2\ndoor: allocated Door 1\n"
    );
    assert_eq!(
        read_lock(&root.join("hvac")),
        format!("{HEADER}next 3\nCabin 1\nZone 2\n")
    );
    assert_eq!(
        read_lock(&root.join("door")),
        format!("{HEADER}next 2\nDoor 1\n")
    );
}

/// Design §3: a service's inline shape is allocated under the `service:`
/// key, in byte order with the interfaces.
#[test]
fn an_inline_shape_allocates_under_its_service_key() {
    let dir = TempDir::new("inline");
    let root = package_workspace(&dir, CABIN_AND_REAR);

    let (code, stdout, stderr) = lock(&root, &[]);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert_eq!(
        stdout,
        "allocated Cabin 1\nallocated service:veh.hvac.Rear 2\n"
    );
    assert_eq!(
        read_lock(&root),
        format!("{HEADER}next 3\nCabin 1\nservice:veh.hvac.Rear 2\n")
    );
    let (code, stderr) = check(&root);
    assert_eq!(code, 0, "stderr:\n{stderr}");
}

/// ADR-0034 decision 7: an inline shape's entry moves to the global name and
/// keeps its number.
#[test]
fn rename_moves_an_inline_shape_key_to_the_global_name() {
    let dir = TempDir::new("rename-service-key");
    let root = package_workspace(
        &dir,
        "package veh.hvac\ntype L: integer [0..1]\n\
         service Rear { signal t : L @[100ms..1s] }\n",
    );
    dir.write(
        "interfaces.lock",
        &format!("{HEADER}next 2\nservice:veh.hvac.rear 1\n"),
    );

    let (code, stdout, stderr) = lock(
        &root,
        &["--rename", "service:veh.hvac.rear=service:veh.hvac.Rear"],
    );
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert_eq!(
        stdout,
        "renamed service:veh.hvac.rear service:veh.hvac.Rear 1\n"
    );
    assert_eq!(
        read_lock(&root),
        format!("{HEADER}next 2\nservice:veh.hvac.Rear 1\n")
    );
    assert_eq!(check(&root).0, 0);
}

/// A unit holds one lock, at its manifest directory, whose keys are the
/// catalog names: a subpackage interface is `cluster.Speed`, and the
/// subpackage directory gets no file of its own.
#[test]
fn plain_lock_writes_one_file_at_the_unit_root_with_relative_keys() {
    let dir = TempDir::new("unit-root");
    let root = unit_with_subpackage(&dir, HMI_SESSION, HMI_SPEED);

    let (code, stdout, stderr) = lock(&root, &[]);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert_eq!(stdout, "allocated Session 1\nallocated cluster.Speed 2\n");
    assert_eq!(
        read_lock(&root),
        format!("{HEADER}next 3\nSession 1\ncluster.Speed 2\n")
    );
    assert!(!root.join("cluster/interfaces.lock").exists());

    let (code, stderr) = check(&root);
    assert_eq!(code, 0, "stderr:\n{stderr}");
}

/// The allocation order is the byte order of the name over the unit, not
/// the whole lock key: the inline service `Alpha` of the root is keyed
/// `service:veh.hmi.Alpha`, which sorts after `tango.Speed` by name and before
/// it by whole key.
#[test]
fn plain_lock_allocates_in_name_byte_order_not_whole_key_order() {
    let dir = TempDir::new("unit-byte-order-key");
    dir.write("ridl.toml", HMI_MANIFEST);
    dir.write(
        "hmi.ridl",
        "package veh.hmi\ntype Level: integer [0..9]\nservice Alpha { signal z : Level @[100ms..1s] }\n",
    );
    dir.write(
        "tango/speed.ridl",
        &HMI_SPEED.replace("veh.hmi.cluster", "veh.hmi.tango"),
    );
    let root = dir.path().to_path_buf();

    let (code, stdout, stderr) = lock(&root, &[]);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert_eq!(
        stdout,
        "allocated tango.Speed 1\nallocated service:veh.hmi.Alpha 2\n"
    );
    assert_eq!(
        read_lock(&root),
        format!("{HEADER}next 3\ntango.Speed 1\nservice:veh.hmi.Alpha 2\n")
    );
}

/// The allocation order is the byte order of the name over the unit, not
/// the package order: the root's inline service `Zone` sorts after
/// `cluster.Speed` by name, although its package `veh.hmi` sorts before
/// `veh.hmi.cluster`.
#[test]
fn plain_lock_allocates_in_name_byte_order_not_package_order() {
    let dir = TempDir::new("unit-byte-order-package");
    let root = unit_with_subpackage(
        &dir,
        "package veh.hmi\ntype Level: integer [0..9]\nservice Zone { signal z : Level @[100ms..1s] }\n",
        HMI_SPEED,
    );

    let (code, stdout, stderr) = lock(&root, &[]);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert_eq!(
        stdout,
        "allocated cluster.Speed 1\nallocated service:veh.hmi.Zone 2\n"
    );
    assert_eq!(
        read_lock(&root),
        format!("{HEADER}next 3\ncluster.Speed 1\nservice:veh.hmi.Zone 2\n")
    );
}

/// Moving an interface to another package of the unit is a rename the lock
/// records under its catalog names; the number stays.
#[test]
fn rename_across_packages_of_one_unit_keeps_the_number() {
    let dir = TempDir::new("unit-rename");
    let root = unit_with_subpackage(&dir, HMI_SESSION, HMI_SPEED);
    dir.write(
        "interfaces.lock",
        &format!("{HEADER}next 3\nSession 1\ncluster.Speed 2\n"),
    );
    std::fs::remove_file(root.join("cluster/speed.ridl")).expect("remove the old source");
    dir.write(
        "climate/climate.ridl",
        "package veh.hmi.climate
import veh.hmi.Level
interface Climate { signal t : Level @[100ms..1s] }
",
    );

    let (code, stdout, stderr) = lock(&root, &["--rename", "cluster.Speed=climate.Climate"]);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert_eq!(stdout, "renamed cluster.Speed climate.Climate 2\n");
    assert_eq!(
        read_lock(&root),
        format!("{HEADER}next 3\nSession 1\nclimate.Climate 2\n")
    );
    let (code, stderr) = check(&root);
    assert_eq!(code, 0, "stderr:\n{stderr}");
}

/// `--retire` over a workspace of two units names no one lock to edit.
#[test]
fn retire_over_a_workspace_of_two_units_exits_two() {
    let dir = TempDir::new("retire-two-units");
    let root = two_member_workspace(&dir, ZONE_AND_CABIN, DOOR);

    let (code, stdout, stderr) = lock(&root, &["--retire", "Hvac"]);
    assert_eq!(code, 2, "stderr:\n{stderr}");
    assert_eq!(stdout, "");
    assert!(
        stderr.contains("name the unit directory"),
        "stderr:\n{stderr}"
    );
    assert!(!root.join("hvac/interfaces.lock").exists());
    assert!(!root.join("door/interfaces.lock").exists());
}

/// Two directories of one unit, `a.b/` and `a/b/`, give the package `x.a.b`,
/// and each declares `service S`. The loader refuses the second directory
/// with MANI-023, so `ridl check` reports it and `ridl lock` exits 1 with the
/// same error and writes nothing, instead of allocating one key twice.
#[test]
fn two_directories_giving_one_package_name_are_refused_by_check_and_lock() {
    let dir = TempDir::new("one-name-two-dirs");
    dir.write(
        "ridl.toml",
        "[package]\nname = \"x\"\nversion = \"1.0.0\"\n",
    );
    dir.write(
        "x.typl",
        "package x\n\n/// T.\ntype Level: integer [0..10]\n",
    );
    dir.write(
        "a.b/s.ridl",
        "package x.a.b\n\nimport x.Level\n\n/// First.\nservice S {\n  /// A.\n  signal a: Level @[100ms..1s]\n}\n",
    );
    dir.write(
        "a/b/t.ridl",
        "package x.a.b\n\nimport x.Level\n\n/// Second.\nservice S {\n  /// B.\n  command b(v: Level) @[..50ms]\n}\n",
    );
    let root = dir.path().to_path_buf();

    let (code, _, stderr) = ridl(&["check".as_ref(), root.as_os_str()]);
    assert_eq!(code, 1, "stderr:\n{stderr}");
    assert!(stderr.contains("error[MANI-023]"), "stderr:\n{stderr}");

    let (code, stdout, stderr) = lock(&root, &[]);
    assert_eq!(code, 1, "stderr:\n{stderr}");
    assert_eq!(stdout, "");
    assert!(stderr.contains("error[MANI-023]"), "stderr:\n{stderr}");
    assert!(!stderr.contains("panicked"), "stderr:\n{stderr}");
    assert!(!root.join("interfaces.lock").exists());
}

// --- nested interface members (ADR-0037): instance keys ----------------------

/// `Widget` and a `Screen` that nests it by name and as a list of two.
const SCREEN_WITH_SLOTS: &str = "package veh.hvac
type State: integer [0..1]
interface Widget { signal w : State @[100ms..1s] }
interface Screen {
  slot0 : Widget
  slots : [Widget; 2]
}
";

/// `Widget` and a `Screen` that nests it as a list of three.
const SCREEN_WITH_THREE: &str = "package veh.hvac
type State: integer [0..1]
interface Widget { signal w : State @[100ms..1s] }
interface Screen {
  slots : [Widget; 3]
}
";

/// A lock for `Screen` with five indexes under `slots`.
const FIVE_SLOTS_LOCK: &str = "next 8
Screen 1
Screen.slots.0 2
Screen.slots.1 3
Screen.slots.2 4
Screen.slots.3 5
Screen.slots.4 6
Widget 7
";

/// Plain `ridl lock` allocates one entry per instance of a nested member,
/// the named form under `<outer>.<member>` and the indexed form under
/// `<outer>.<member>.<index>`, in the order the checker showed as provisional.
#[test]
fn lock_allocates_instance_keys() {
    let dir = TempDir::new("instance-allocate");
    let root = package_workspace(&dir, SCREEN_WITH_SLOTS);

    let (code, stdout, stderr) = lock(&root, &[]);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert_eq!(
        stdout,
        "allocated Screen 1\nallocated Screen.slot0 2\nallocated Screen.slots.0 3\n\
         allocated Screen.slots.1 4\nallocated Widget 5\n"
    );

    let (code, stderr) = check(&root);
    assert_eq!(code, 0, "the package checks clean with its lock: {stderr}");
}

/// A prefix `--retire` retires the entries under it whose declaration is
/// gone, and leaves the ones the source still declares.
#[test]
fn prefix_retire_retires_every_index_under_it() {
    let dir = TempDir::new("instance-prefix-retire");
    let root = package_workspace(&dir, SCREEN_WITH_THREE);
    dir.write("interfaces.lock", &format!("{HEADER}{FIVE_SLOTS_LOCK}"));
    let (code, stderr) = check(&root);
    assert_eq!(code, 1, "RIDL-409 before the retire: {stderr}");

    let (code, stdout, stderr) = lock(&root, &["--retire", "Screen.slots"]);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert_eq!(
        stdout,
        "retired Screen.slots.3 5\nretired Screen.slots.4 6\n"
    );
    assert_eq!(
        read_lock(&root),
        format!(
            "{HEADER}next 8\nScreen 1\nScreen.slots.0 2\nScreen.slots.1 3\nScreen.slots.2 4\n\
             Screen.slots.3 5 retired\nScreen.slots.4 6 retired\nWidget 7\n"
        )
    );

    let (code, stderr) = check(&root);
    assert_eq!(code, 0, "the retire is recorded: {stderr}");
}

/// A prefix `--rename` renames every index and keeps each number.
#[test]
fn prefix_rename_renames_every_index() {
    let dir = TempDir::new("instance-prefix-rename");
    let source = SCREEN_WITH_SLOTS
        .replace("  slot0 : Widget\n", "")
        .replace("slots :", "panels :");
    let root = package_workspace(&dir, &source);
    dir.write(
        "interfaces.lock",
        &format!("{HEADER}next 6\nScreen 1\nScreen.slots.0 2\nScreen.slots.1 3\nWidget 5\n"),
    );

    let (code, stdout, stderr) = lock(&root, &["--rename", "Screen.slots=Screen.panels"]);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert_eq!(
        stdout,
        "renamed Screen.slots.0 Screen.panels.0 2\nrenamed Screen.slots.1 Screen.panels.1 3\n"
    );
    assert_eq!(
        read_lock(&root),
        format!("{HEADER}next 6\nScreen 1\nScreen.panels.0 2\nScreen.panels.1 3\nWidget 5\n")
    );

    let (code, stderr) = check(&root);
    assert_eq!(code, 0, "the rename is recorded: {stderr}");
}

/// Renaming the outer interface carries its instance keys with it.
#[test]
fn renaming_the_outer_interface_carries_its_instance_keys() {
    let dir = TempDir::new("instance-outer-rename");
    let source = SCREEN_WITH_SLOTS.replace("Screen", "Display");
    let root = package_workspace(&dir, &source);
    dir.write(
        "interfaces.lock",
        &format!(
            "{HEADER}next 6\nScreen 1\nScreen.slot0 2\nScreen.slots.0 3\nScreen.slots.1 4\nWidget 5\n"
        ),
    );

    let (code, stdout, stderr) = lock(&root, &["--rename", "Screen=Display"]);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert_eq!(
        stdout,
        "renamed Screen Display 1\nrenamed Screen.slot0 Display.slot0 2\n\
         renamed Screen.slots.0 Display.slots.0 3\nrenamed Screen.slots.1 Display.slots.1 4\n"
    );

    let (code, stderr) = check(&root);
    assert_eq!(code, 0, "the rename is recorded: {stderr}");
}

/// Retiring an outer interface the source no longer declares carries no key
/// under it: `ridl lock` has no declaration that shows which keys are its
/// instances, so each live instance key refuses the edit until it is retired
/// with its own `--retire`. After that, the outer key retires alone.
#[test]
fn retiring_the_outer_interface_refuses_until_its_instance_keys_are_retired() {
    let dir = TempDir::new("instance-outer-retire");
    let root = package_workspace(&dir, CABIN);
    let text = format!("{HEADER}next 5\nCabin 1\nScreen 2\nScreen.slot0 3\nScreen.slots.0 4\n");
    dir.write("interfaces.lock", &text);

    let (code, stdout, stderr) = lock(&root, &["--retire", "Screen"]);
    assert_eq!(code, 2, "stderr:\n{stderr}");
    assert_eq!(stdout, "");
    assert!(
        stderr.contains("`Screen.slot0`, `Screen.slots.0` are under `Screen`")
            && stderr.contains("with its own `--retire`"),
        "stderr:\n{stderr}"
    );
    assert_eq!(read_lock(&root), text, "byte-identical");

    let (code, stdout, stderr) = lock(
        &root,
        &[
            "--retire",
            "Screen.slot0",
            "--retire",
            "Screen.slots",
            "--retire",
            "Screen",
        ],
    );
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert_eq!(
        stdout,
        "retired Screen.slot0 3\nretired Screen.slots.0 4\nretired Screen 2\n"
    );

    let (code, stderr) = check(&root);
    assert_eq!(code, 0, "the retire is recorded: {stderr}");
}

/// An orphaned key with the spelling of an instance key, such as
/// `Screen.legacy` of a lowercase `interface legacy` of a removed package
/// `veh.hvac.Screen`, is not retired with the outer key `Screen`: the
/// retire exits 2, names the key and writes nothing.
#[test]
fn retiring_the_outer_interface_refuses_an_orphaned_key_under_it() {
    let dir = TempDir::new("instance-outer-retire-orphan");
    let root = package_workspace(&dir, CABIN);
    let text = format!("{HEADER}next 4\nCabin 1\nScreen 2\nScreen.legacy 3\n");
    dir.write("interfaces.lock", &text);

    let (code, stdout, stderr) = lock(&root, &["--retire", "Screen"]);
    assert_eq!(code, 2, "stderr:\n{stderr}");
    assert_eq!(stdout, "");
    assert!(
        stderr.contains("--retire Screen: the live key `Screen.legacy` is under `Screen`")
            && stderr.contains("retire each such key first with its own `--retire`"),
        "stderr:\n{stderr}"
    );
    assert_eq!(read_lock(&root), text, "byte-identical");
}

/// An outer `--rename` carries only the keys whose new key the source
/// declares as an instance of the new outer interface. An orphaned key
/// `Screen.legacy` refuses the rename with exit 2, both when nothing declares
/// `Display.legacy` and when `Display.legacy` is the interface `legacy` of a
/// package `veh.hvac.Display` and not an instance of `Display`.
#[test]
fn renaming_the_outer_interface_refuses_an_orphaned_key_under_it() {
    let dir = TempDir::new("instance-outer-rename-orphan");
    let source = SCREEN_WITH_SLOTS.replace("Screen", "Display");
    let root = package_workspace(&dir, &source);
    let text = format!(
        "{HEADER}next 7\nScreen 1\nScreen.legacy 2\nScreen.slot0 3\nScreen.slots.0 4\n\
         Screen.slots.1 5\nWidget 6\n"
    );
    dir.write("interfaces.lock", &text);
    let refused = |stderr: &str| {
        stderr.contains("--rename Screen=Display: the live key `Screen.legacy` is under `Screen`")
            && stderr.contains("retire each such key first with its own `--retire`")
    };

    let (code, stdout, stderr) = lock(&root, &["--rename", "Screen=Display"]);
    assert_eq!(code, 2, "stderr:\n{stderr}");
    assert_eq!(stdout, "");
    assert!(refused(&stderr), "stderr:\n{stderr}");
    assert_eq!(read_lock(&root), text, "byte-identical");

    dir.write(
        "Display/legacy.ridl",
        "package veh.hvac.Display\ninterface legacy {}\n",
    );
    let (code, stdout, stderr) = lock(&root, &["--rename", "Screen=Display"]);
    assert_eq!(code, 2, "a declared shape is no instance: {stderr}");
    assert_eq!(stdout, "");
    assert!(refused(&stderr), "stderr:\n{stderr}");
    assert_eq!(read_lock(&root), text, "byte-identical");
}

/// An instance the source still declares cannot be retired.
#[test]
fn retiring_a_declared_instance_is_refused() {
    let dir = TempDir::new("instance-retire-declared");
    let root = package_workspace(&dir, SCREEN_WITH_SLOTS);
    let text = format!(
        "{HEADER}next 6\nScreen 1\nScreen.slot0 2\nScreen.slots.0 3\nScreen.slots.1 4\nWidget 5\n"
    );
    dir.write("interfaces.lock", &text);

    let (code, stdout, stderr) = lock(&root, &["--retire", "Screen.slot0"]);
    assert_eq!(code, 2, "stderr:\n{stderr}");
    assert_eq!(stdout, "");
    assert!(stderr.contains("is still declared"), "stderr:\n{stderr}");

    let (code, _, stderr) = lock(&root, &["--retire", "Screen.slots"]);
    assert_eq!(code, 2, "a prefix whose every entry is declared: {stderr}");
    assert!(stderr.contains("is still declared"), "stderr:\n{stderr}");
    assert_eq!(read_lock(&root), text, "byte-identical");
}

/// Retiring an outer key leaves live, and does not refuse over, a key that
/// shares the dotted prefix but has no instance key spelling, such as an
/// interface of a package named like the outer interface.
#[test]
fn retiring_the_outer_interface_leaves_other_keys_under_its_prefix_live() {
    let dir = TempDir::new("instance-outer-retire-prefix");
    let root = package_workspace(&dir, CABIN);
    dir.write(
        "interfaces.lock",
        &format!("{HEADER}next 4\nCabin 1\nScreen 2\nScreen.Legacy.extra 3\n"),
    );

    let (code, stdout, stderr) = lock(&root, &["--retire", "Screen"]);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert_eq!(stdout, "retired Screen 2\n");
    assert_eq!(
        read_lock(&root),
        format!("{HEADER}next 4\nCabin 1\nScreen 2 retired\nScreen.Legacy.extra 3\n")
    );
}

/// A declared shape key under a prefix stays where it is: `Screen.foo` is the
/// interface `foo` of the package `veh.hvac.Screen`, not an instance of
/// `Screen`, although its segment has the spelling of a member name.
#[test]
fn a_declared_shape_key_under_a_prefix_is_left_alone() {
    let dir = TempDir::new("instance-prefix-declared-shape");
    let root = package_workspace(&dir, CABIN);
    dir.write(
        "Screen/foo.ridl",
        "package veh.hvac.Screen\ninterface foo {}\n",
    );
    dir.write(
        "interfaces.lock",
        &format!("{HEADER}next 4\nCabin 1\nScreen 2\nScreen.foo 3\n"),
    );

    let (code, stdout, stderr) = lock(&root, &["--retire", "Screen"]);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert_eq!(stdout, "retired Screen 2\n");
    assert_eq!(
        read_lock(&root),
        format!("{HEADER}next 4\nCabin 1\nScreen 2 retired\nScreen.foo 3\n")
    );
}

/// `--rename` onto a key that already has an entry is refused, and nothing is
/// written.
#[test]
fn rename_onto_a_key_with_an_entry_is_refused() {
    let dir = TempDir::new("instance-rename-onto-entry");
    let source = SCREEN_WITH_SLOTS
        .replace("  slot0 : Widget\n", "")
        .replace("slots :", "panels :");
    let root = package_workspace(&dir, &source);
    let text = format!(
        "{HEADER}next 7\nScreen 1\nScreen.panels.0 2\nScreen.slots.0 3\nScreen.slots.1 4\nWidget 5\n"
    );
    dir.write("interfaces.lock", &text);

    let (code, _, stderr) = lock(&root, &["--rename", "Screen.slots=Screen.panels"]);
    assert_eq!(code, 2, "stderr:\n{stderr}");
    assert!(
        stderr.contains("not a declaration without an entry"),
        "stderr:\n{stderr}"
    );
    assert_eq!(read_lock(&root), text, "byte-identical");
}

/// A key under the outer key whose segment is not a member name (a nested
/// member name starts with a lowercase letter), or whose segment after the
/// member is not a decimal index, is not an instance key, so an outer edit
/// leaves it alone.
#[test]
fn an_outer_edit_leaves_a_key_with_an_uppercase_segment_alone() {
    let dir = TempDir::new("instance-outer-uppercase");
    let root = package_workspace(&dir, CABIN);
    dir.write(
        "interfaces.lock",
        &format!("{HEADER}next 5\nCabin 1\nScreen 2\nScreen.Legacy 3\nScreen.slot0.extra 4\n"),
    );

    let (code, stdout, stderr) = lock(&root, &["--retire", "Screen"]);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert_eq!(stdout, "retired Screen 2\n");
}

/// A refused outer `--rename` is cleared in two commands: the orphaned key is
/// retired first, then the rename runs. In one command the `--retire` does
/// not clear it, because every `--rename` is applied before any `--retire`.
#[test]
fn a_refused_outer_rename_runs_after_the_orphan_is_retired() {
    let dir = TempDir::new("instance-outer-rename-two-step");
    let source = SCREEN_WITH_SLOTS.replace("Screen", "Display");
    let root = package_workspace(&dir, &source);
    let text = format!(
        "{HEADER}next 7\nScreen 1\nScreen.legacy 2\nScreen.slot0 3\nScreen.slots.0 4\n\
         Screen.slots.1 5\nWidget 6\n"
    );
    dir.write("interfaces.lock", &text);

    let (code, stdout, stderr) = lock(
        &root,
        &["--retire", "Screen.legacy", "--rename", "Screen=Display"],
    );
    assert_eq!(code, 2, "stderr:\n{stderr}");
    assert_eq!(stdout, "");
    assert!(
        stderr.contains("--rename Screen=Display: the live key `Screen.legacy` is under `Screen`"),
        "stderr:\n{stderr}"
    );
    assert_eq!(read_lock(&root), text, "byte-identical");

    let (code, stdout, stderr) = lock(&root, &["--retire", "Screen.legacy"]);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert_eq!(stdout, "retired Screen.legacy 2\n");

    let (code, stdout, stderr) = lock(&root, &["--rename", "Screen=Display"]);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert_eq!(
        stdout,
        "renamed Screen Display 1\nrenamed Screen.slot0 Display.slot0 3\n\
         renamed Screen.slots.0 Display.slots.0 4\nrenamed Screen.slots.1 Display.slots.1 5\n"
    );
    let (code, stderr) = check(&root);
    assert_eq!(code, 0, "the rename is recorded: {stderr}");
}

/// A `service:` key edit carries the instance keys of the inline shape's
/// nested members, `service:<name>.<member>`, as an interface key edit does.
#[test]
fn renaming_a_service_key_carries_its_instance_keys() {
    let dir = TempDir::new("instance-service-rename");
    let root = package_workspace(
        &dir,
        "package veh.hvac
type State: integer [0..1]
interface Widget { signal w : State @[100ms..1s] }
service Doors {
  left : Widget
}
",
    );
    dir.write(
        "interfaces.lock",
        &format!(
            "{HEADER}next 4\nWidget 1\nservice:veh.hvac.doors 2\nservice:veh.hvac.doors.left 3\n"
        ),
    );

    let (code, stdout, stderr) = lock(
        &root,
        &["--rename", "service:veh.hvac.doors=service:veh.hvac.Doors"],
    );
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert_eq!(
        stdout,
        "renamed service:veh.hvac.doors service:veh.hvac.Doors 2\n\
         renamed service:veh.hvac.doors.left service:veh.hvac.Doors.left 3\n"
    );
    let (code, stderr) = check(&root);
    assert_eq!(code, 0, "the rename is recorded: {stderr}");
}

/// An inline shape that becomes a declared interface moves its instance keys
/// from the `service:` key kind to the interface key kind.
#[test]
fn renaming_an_inline_shape_to_an_interface_carries_its_instance_keys() {
    let dir = TempDir::new("instance-service-to-interface");
    let root = package_workspace(
        &dir,
        "package veh.hvac
type State: integer [0..1]
interface Widget { signal w : State @[100ms..1s] }
interface DoorShape {
  left : Widget
}
service Doors : DoorShape
",
    );
    dir.write(
        "interfaces.lock",
        &format!(
            "{HEADER}next 4\nWidget 1\nservice:veh.hvac.Doors 2\nservice:veh.hvac.Doors.left 3\n"
        ),
    );

    let (code, stdout, stderr) = lock(&root, &["--rename", "service:veh.hvac.Doors=DoorShape"]);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert_eq!(
        stdout,
        "renamed service:veh.hvac.Doors DoorShape 2\n\
         renamed service:veh.hvac.Doors.left DoorShape.left 3\n"
    );
    let (code, stderr) = check(&root);
    assert_eq!(code, 0, "the rename is recorded: {stderr}");
}

/// A declared interface that becomes an inline shape moves its instance keys
/// from the interface key kind to the `service:` key kind.
#[test]
fn renaming_an_interface_to_an_inline_shape_carries_its_instance_keys() {
    let dir = TempDir::new("instance-interface-to-service");
    let root = package_workspace(
        &dir,
        "package veh.hvac
type State: integer [0..1]
interface Widget { signal w : State @[100ms..1s] }
service Doors {
  left : Widget
}
",
    );
    dir.write(
        "interfaces.lock",
        &format!("{HEADER}next 4\nWidget 1\nDoorShape 2\nDoorShape.left 3\n"),
    );

    let (code, stdout, stderr) = lock(&root, &["--rename", "DoorShape=service:veh.hvac.Doors"]);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert_eq!(
        stdout,
        "renamed DoorShape service:veh.hvac.Doors 2\n\
         renamed DoorShape.left service:veh.hvac.Doors.left 3\n"
    );
    let (code, stderr) = check(&root);
    assert_eq!(code, 0, "the rename is recorded: {stderr}");
}

//! Integration tests for the baseline publication gate
//! (docs/archive/2026-09-13-baseline-gate-design.md, general form §6.3): `ridl
//! baseline` refusing to replace a published snapshot when the replacement
//! drops an interaction the snapshot still declares and the source does not
//! retire it with a `reserved` tombstone at its own ordinal, or declares a
//! live interaction under a name the snapshot retires (RIDL-408); and the
//! interface level of the same gate, the lock's (lock design §8): a
//! provisional interface number is refused (RIDL-411), and so is a published
//! number the fresh snapshot neither carries nor retires (RIDL-412).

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
            "ridl-baseline-{label}-{}-{}",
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

/// Lays out a one-package workspace holding `source`, records its interface
/// numbers with plain `ridl lock` — `ridl baseline` refuses a provisional
/// number (RIDL-411), so a fixture that publishes needs its lock first — and
/// returns its root.
fn package_workspace(dir: &TempDir, source: &str) -> PathBuf {
    dir.write("ridl.toml", MANIFEST);
    dir.write("cluster.ridl", source);
    let root = dir.path().to_path_buf();
    let (code, _, stderr) = ridl(&["lock".as_ref(), root.as_os_str()]);
    assert_eq!(code, 0, "the fixture's lock is allocated: {stderr}");
    root
}

/// Three events. The second is the one the later fixtures remove.
/// The shape mirrors `BASE` in `baseline_desk.rs:62` — a `type` declaration
/// rather than an enum, and a timing bound on every event — because that
/// fixture is known to compile.
const THREE: &str = "package veh.cluster
type DoorState: integer [0..1]
interface VehicleStatus {
  event doorOpened: DoorState @[100ms..1s]
  event doorClosed: DoorState @[100ms..1s]
  event doorLocked: DoorState @[100ms..1s]
}
";

/// `doorClosed` deleted outright. `doorLocked` slides onto ordinal 2.
const BARE_REMOVAL: &str = "package veh.cluster
type DoorState: integer [0..1]
interface VehicleStatus {
  event doorOpened: DoorState @[100ms..1s]
  event doorLocked: DoorState @[100ms..1s]
}
";

/// `doorClosed` retired in place. `doorLocked` keeps ordinal 3.
const TOMBSTONED_REMOVAL: &str = "package veh.cluster
type DoorState: integer [0..1]
interface VehicleStatus {
  event doorOpened: DoorState @[100ms..1s]
  reserved doorClosed
  event doorLocked: DoorState @[100ms..1s]
}
";

/// Four events, published as the baseline for the two-removal test below.
const FOUR: &str = "package veh.cluster
type DoorState: integer [0..1]
interface VehicleStatus {
  event doorOpened: DoorState @[100ms..1s]
  event doorClosed: DoorState @[100ms..1s]
  event doorLocked: DoorState @[100ms..1s]
  event doorAjar: DoorState @[100ms..1s]
}
";

/// `doorClosed` and `doorLocked` both deleted outright, neither with a
/// tombstone. Two refusals from one run, not one.
const TWO_BARE_REMOVALS: &str = "package veh.cluster
type DoorState: integer [0..1]
interface VehicleStatus {
  event doorOpened: DoorState @[100ms..1s]
  event doorAjar: DoorState @[100ms..1s]
}
";

/// `doorClosed` retired, but `reserved doorClosed` sits last rather than at
/// ordinal 2, the slot `doorClosed` held in `THREE`. `diff_interface` in
/// `ridl-diff`'s `walk.rs` emits this as `InteractionRemoved` with a
/// `change.after` carrying the tombstone's own ordinal (3), which is the one
/// `InteractionRemoved` emission that carries an `after` at all — the
/// structural signal the misplaced-tombstone wording is selected on.
const MISPLACED_TOMBSTONE: &str = "package veh.cluster
type DoorState: integer [0..1]
interface VehicleStatus {
  event doorOpened: DoorState @[100ms..1s]
  event doorLocked: DoorState @[100ms..1s]
  reserved doorClosed
}
";

/// `THREE` behind a tombstone for a name no event carries. Removing
/// `doorClosed` outright from this baseline must draw the bare-removal
/// wording: the published IR reserves `legacyTemp`, not `doorClosed`. The
/// tombstone comes first so that a lookup which stops at any tombstone,
/// whatever its name, meets it before the live `doorClosed`.
const THREE_WITH_ANOTHER_TOMBSTONE: &str = "package veh.cluster
type DoorState: integer [0..1]
interface VehicleStatus {
  reserved legacyTemp
  event doorOpened: DoorState @[100ms..1s]
  event doorClosed: DoorState @[100ms..1s]
  event doorLocked: DoorState @[100ms..1s]
}
";

/// `THREE_WITH_ANOTHER_TOMBSTONE` with `doorClosed` deleted outright.
const BARE_REMOVAL_WITH_ANOTHER_TOMBSTONE: &str = "package veh.cluster
type DoorState: integer [0..1]
interface VehicleStatus {
  reserved legacyTemp
  event doorOpened: DoorState @[100ms..1s]
  event doorLocked: DoorState @[100ms..1s]
}
";

/// A sibling interface, declared first, retires `doorClosed`; `VehicleStatus`
/// declares the same name live. The tombstone that decides the wording must
/// be looked up in the interface the diff path names, never in the first one.
const SIBLING_RESERVES_THE_NAME: &str = "package veh.cluster
type DoorState: integer [0..1]
interface Legacy {
  event ping: DoorState @[100ms..1s]
  reserved doorClosed
}
interface VehicleStatus {
  event doorOpened: DoorState @[100ms..1s]
  event doorClosed: DoorState @[100ms..1s]
  event doorLocked: DoorState @[100ms..1s]
}
";

/// `SIBLING_RESERVES_THE_NAME` with `doorClosed` deleted from `VehicleStatus`
/// outright; `Legacy` is unchanged.
const SIBLING_RESERVES_THE_NAME_REMOVED: &str = "package veh.cluster
type DoorState: integer [0..1]
interface Legacy {
  event ping: DoorState @[100ms..1s]
  reserved doorClosed
}
interface VehicleStatus {
  event doorOpened: DoorState @[100ms..1s]
  event doorLocked: DoorState @[100ms..1s]
}
";

/// An inline-form service whose body retires `doorClosed` at ordinal 2. Its
/// shape is reached through `Package::shapes`, not `Package::interfaces`.
const INLINE_SERVICE_TOMBSTONED: &str = "package veh.cluster
type DoorState: integer [0..1]
service Doors {
  event doorOpened: DoorState @[100ms..1s]
  reserved doorClosed
  event doorLocked: DoorState @[100ms..1s]
}
";

/// `INLINE_SERVICE_TOMBSTONED` with the tombstone dropped.
const INLINE_SERVICE_TOMBSTONE_DROPPED: &str = "package veh.cluster
type DoorState: integer [0..1]
service Doors {
  event doorOpened: DoorState @[100ms..1s]
  event doorLocked: DoorState @[100ms..1s]
}
";

/// `INLINE_SERVICE_TOMBSTONED` with the retired name `doorClosed` declared live
/// again, at the end of the inline body.
const INLINE_SERVICE_TOMBSTONE_REDECLARED: &str = "package veh.cluster
type DoorState: integer [0..1]
service Doors {
  event doorOpened: DoorState @[100ms..1s]
  event doorLocked: DoorState @[100ms..1s]
  event doorClosed: DoorState @[100ms..1s]
}
";

/// `doorClosed` declared live again, at the end, in a source whose baseline
/// (`TOMBSTONED_REMOVAL`) retires that name at ordinal 2. `diff_interface`
/// emits this as `ReservedNameRedeclared`, not `InteractionRemoved`: the
/// name is live on the new side, so the tombstone loop skips it.
const TOMBSTONE_REDECLARED: &str = "package veh.cluster
type DoorState: integer [0..1]
interface VehicleStatus {
  event doorOpened: DoorState @[100ms..1s]
  event doorLocked: DoorState @[100ms..1s]
  event doorClosed: DoorState @[100ms..1s]
}
";

/// `THREE` under the package name `veh.other`, with the manifest to match:
/// a republish of this workspace over a `veh.cluster` baseline writes a
/// fresh snapshot under a new file name and drops the stale one.
const RENAMED_MANIFEST: &str = "[package]\nname = \"veh.other\"\nversion = \"1.0.0\"\n";
const RENAMED_THREE: &str = "package veh.other
type DoorState: integer [0..1]
interface VehicleStatus {
  event doorOpened: DoorState @[100ms..1s]
  event doorClosed: DoorState @[100ms..1s]
  event doorLocked: DoorState @[100ms..1s]
}
";

/// `THREE` plus a second interface, `Lights`, whose lock entry the
/// interface-level tests allocate, delete by hand, or retire. Plain
/// `ridl lock` numbers a fresh workspace in byte order of the name:
/// `Lights 1`, `VehicleStatus 2`, `next 3`.
const THREE_AND_LIGHTS: &str = "package veh.cluster
type DoorState: integer [0..1]
interface VehicleStatus {
  event doorOpened: DoorState @[100ms..1s]
  event doorClosed: DoorState @[100ms..1s]
  event doorLocked: DoorState @[100ms..1s]
}
interface Lights {
  event lampOn: DoorState @[100ms..1s]
}
";

const LOCK_HEADER: &str = "# interfaces.lock — written by ridl lock; do not edit by hand.\n";

/// `THREE_AND_LIGHTS`'s lock with the `Lights 1` line deleted by hand: `next`
/// is not lowered, so the number is not reused.
const LOCK_WITHOUT_LIGHTS: &str = "next 3\nVehicleStatus 2\n";

/// `VehicleStatus` behind a service, so an rsdl `component` can `offer` it.
const SERVICE_SOURCE: &str = "package veh.cluster
type DoorState: integer [0..1]
interface VehicleStatus {
  event doorOpened: DoorState @[100ms..1s]
}
service Status : VehicleStatus
";

/// Two components, fully placed: `Cluster` offers `veh.cluster.Status`,
/// `Panel` requires `VehicleStatus`, and both are placed on a machine of
/// `Desk` (rsdl reference §9).
const PLACED_TOPOLOGY: &str = "package veh.cluster
component Cluster { offers veh.cluster.Status }
component Panel { requires VehicleStatus }
system Vehicle { Cluster, Panel }
deployment Desk for Vehicle {
  machine Top { Cluster }
  machine Front { Panel }
}
";

/// `PLACED_TOPOLOGY` with `Panel`'s machine line removed: `Panel.Unit` is
/// placed on no machine of `Desk`, RSDL-701 (rsdl reference §9).
const UNPLACED_TOPOLOGY: &str = "package veh.cluster
component Cluster { offers veh.cluster.Status }
component Panel { requires VehicleStatus }
system Vehicle { Cluster, Panel }
deployment Desk for Vehicle {
  machine Top { Cluster }
}
";

/// The published snapshot of `veh.cluster` under `<root>/.ridl/baseline`.
fn snapshot(root: &Path) -> PathBuf {
    root.join(".ridl")
        .join("baseline")
        .join("veh.cluster.ir.json")
}

/// Publishes the workspace at `root` and asserts the publication went
/// through.
fn publish(root: &Path) {
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);
    assert_eq!(code, 0, "the baseline is written: {stderr}");
}

/// The published baseline is the only record that a removed interaction's
/// ordinal was ever taken. Replacing it with a snapshot that drops the
/// interaction with no tombstone destroys that record, so publication refuses.
#[test]
fn baseline_refuses_to_publish_an_untombstoned_removal() {
    let dir = TempDir::new("gate-refuses");
    let root = package_workspace(&dir, THREE);
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);
    assert_eq!(code, 0, "the first baseline is written: {stderr}");

    dir.write("cluster.ridl", BARE_REMOVAL);
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);

    assert_eq!(
        code, 1,
        "a refused publication is a negative answer, not a tool failure:\n{stderr}",
    );
    assert!(
        stderr.contains("RIDL-408"),
        "the refusal carries its code:\n{stderr}",
    );
    assert!(
        stderr.contains("doorClosed"),
        "the message names the interaction that would be dropped:\n{stderr}",
    );
    assert!(
        stderr.contains("reserved doorClosed"),
        "the message names the line that would sanction the removal:\n{stderr}",
    );
    assert!(
        stderr.contains("is gone from the source"),
        "a bare removal draws the bare-removal wording, not the misplaced- or \
         dropped-tombstone one:\n{stderr}",
    );
    assert!(
        stderr.contains("still declares it in `VehicleStatus` (ordinal 2)"),
        "the bare-removal wording names the interface and the ordinal the baseline holds, as \
         the CLI reference shows:\n{stderr}",
    );
    assert_eq!(
        stderr.matches("RIDL-408").count(),
        1,
        "one refusal for the one removed interaction — `doorLocked` sliding into the freed \
         slot is the removal's consequence, not a second refusal:\n{stderr}",
    );
    assert!(
        stderr.contains("┌─") && stderr.contains("interface VehicleStatus {"),
        "the interaction is gone from the source, so the span falls back to the interface's \
         name:\n{stderr}",
    );
}

/// The refused run must leave the published record exactly as it was. An exit
/// code alone does not prove that: the refusal happens after a successful
/// compile, one step before the call that deletes the published files.
#[test]
fn a_refused_publication_leaves_the_baseline_byte_identical() {
    let dir = TempDir::new("gate-preserves");
    let root = package_workspace(&dir, THREE);
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);
    assert_eq!(code, 0, "the first baseline is written: {stderr}");

    let snapshot = root
        .join(".ridl")
        .join("baseline")
        .join("veh.cluster.ir.json");
    let before = std::fs::read(&snapshot).expect("the published snapshot is readable");

    dir.write("cluster.ridl", BARE_REMOVAL);
    let (code, _, _) = ridl(&["baseline".as_ref(), root.as_os_str()]);
    assert_eq!(code, 1, "the publication is refused");

    let after = std::fs::read(&snapshot).expect("the published snapshot survives the refusal");
    assert_eq!(before, after, "a refused publication rewrites nothing",);

    let staging = root.join(".ridl").join(".baseline.staging");
    assert!(
        !staging.exists(),
        "a refused publication removes the staging directory it built, not just the files it \
         declines to move: {}",
        staging.display(),
    );
}

/// P-B8 made the staging cleanup on an RSDL-7xx-only run load-bearing: such a
/// run writes every artifact (ADR-0022) — including the package staging
/// otherwise holds nothing to publish over — so `run_baseline` must still
/// publish nothing and discard the staging directory, exactly as a refused
/// publication does above.
#[test]
fn baseline_discards_staging_on_an_rsdl_error() {
    let dir = TempDir::new("rsdl-staging");
    dir.write("ridl.toml", MANIFEST);
    dir.write("cluster.ridl", SERVICE_SOURCE);
    dir.write("topology.rsdl", PLACED_TOPOLOGY);
    let root = dir.path().to_path_buf();
    let (code, _, stderr) = ridl(&["lock".as_ref(), root.as_os_str()]);
    assert_eq!(code, 0, "the fixture's lock is allocated: {stderr}");
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);
    assert_eq!(code, 0, "the first baseline is written: {stderr}");

    let snapshot = root
        .join(".ridl")
        .join("baseline")
        .join("veh.cluster.ir.json");
    let before = std::fs::read(&snapshot).expect("the published snapshot is readable");

    dir.write("topology.rsdl", UNPLACED_TOPOLOGY);
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);

    assert_eq!(
        code, 1,
        "an RSDL-7xx error is a negative answer, not a tool failure:\n{stderr}"
    );
    assert!(
        stderr.contains("RSDL-701"),
        "the placement error is reported:\n{stderr}"
    );
    let after = std::fs::read(&snapshot).expect("the published snapshot survives the error");
    assert_eq!(
        before, after,
        "an RSDL-7xx-only run publishes nothing, even though it writes every artifact",
    );
    let staging = root.join(".ridl").join(".baseline.staging");
    assert!(
        !staging.exists(),
        "the staging directory the RSDL-7xx run wrote into is discarded, not left: {}",
        staging.display(),
    );
}

/// A directory at a managed destination refuses publication before mutations.
/// Every prior snapshot and history remains unchanged, and the staged files
/// remain available at the reported path for diagnosis or recovery.
#[test]
fn a_failed_publication_keeps_the_stale_snapshot() {
    let dir = TempDir::new("gate-partial-publish");
    let root = package_workspace(&dir, THREE);
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);
    assert_eq!(code, 0, "the first baseline is written: {stderr}");
    let published = root.join(".ridl").join("baseline");
    // The manual snapshot mutation models a baseline without context evidence.
    std::fs::remove_file(published.join("context.json")).expect("make a legacy baseline");
    // The package is renamed below, which leaves its unit. The snapshot is
    // rewritten as a pre-lock one (number 0), so that the gate lets the
    // replacement reach the publication step this test is about.
    let stale = published.join("veh.cluster.ir.json");
    let text = std::fs::read_to_string(&stale).expect("the published snapshot is readable");
    std::fs::write(&stale, text.replace("\"number\": 1", "\"number\": 0"))
        .expect("rewrite the snapshot as a pre-lock one");

    dir.write("ridl.toml", RENAMED_MANIFEST);
    dir.write("cluster.ridl", RENAMED_THREE);
    std::fs::create_dir_all(published.join("veh.other.ir.json"))
        .expect("block the fresh snapshot's destination with a directory");

    let prior_snapshot = std::fs::read(&stale).unwrap();
    let prior_history = std::fs::read(published.join("veh.cluster.catalogs")).unwrap();
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);

    assert_eq!(
        code, 2,
        "a snapshot that cannot be moved into place is a tool failure:\n{stderr}",
    );
    assert!(
        stderr.contains("cannot publish the baseline"),
        "the failure is reported:\n{stderr}",
    );
    assert!(
        published.join("veh.cluster.ir.json").is_file(),
        "the stale snapshot survives a publication that failed before it was replaced; \
         without it the next run reads an empty directory as a first publication",
    );
    assert!(
        root.join(".ridl").join(".baseline.staging").exists(),
        "the staging directory remains available for recovery",
    );
    assert_eq!(std::fs::read(&stale).unwrap(), prior_snapshot);
    assert_eq!(
        std::fs::read(published.join("veh.cluster.catalogs")).unwrap(),
        prior_history
    );
}

/// The sanctioned retirement is the whole point of the tombstone, so it must
/// publish. `doorLocked` keeps ordinal 3 because the tombstone holds slot 2.
#[test]
fn baseline_publishes_a_tombstoned_removal() {
    let dir = TempDir::new("gate-admits-tombstone");
    let root = package_workspace(&dir, THREE);
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);
    assert_eq!(code, 0, "the first baseline is written: {stderr}");

    let snapshot = root
        .join(".ridl")
        .join("baseline")
        .join("veh.cluster.ir.json");
    let before = std::fs::read(&snapshot).expect("the first published snapshot is readable");

    dir.write("cluster.ridl", TOMBSTONED_REMOVAL);
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);

    assert_eq!(
        code, 0,
        "a removal that leaves a tombstone is the sanctioned path:\n{stderr}",
    );
    assert!(
        !stderr.contains("RIDL-408"),
        "the sanctioned path draws no refusal:\n{stderr}",
    );

    let after = std::fs::read(&snapshot).expect("the republished snapshot is readable");
    assert_ne!(
        before, after,
        "the sanctioned path still publishes: the snapshot must now record `doorClosed` as \
         retired, not read back as the untouched first publication",
    );
}

/// With nothing published there is nothing to compare, so the first
/// publication is never refused and draws no diagnostic.
#[test]
fn the_first_publication_is_never_refused() {
    let dir = TempDir::new("gate-first");
    let root = package_workspace(&dir, BARE_REMOVAL);

    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);

    assert_eq!(
        code, 0,
        "a first publication has no prior record:\n{stderr}"
    );
    assert!(
        !stderr.contains("RIDL-408"),
        "a first publication draws no refusal:\n{stderr}",
    );
}

/// Design section 3 defines a first publication as "the output directory is
/// absent, or holds no snapshot" — the second half of that sentence is
/// distinct from the first: an *existing, empty* `.ridl/baseline/` passes
/// `untombstoned_removals`'s `out_dir.is_dir()` check, which the test above
/// never reaches because it never creates the directory at all. This pins
/// that the empty-but-present shape publishes into the directory that is
/// there, at exit 0 and with no diagnostic. It does not pin the
/// `published.is_empty()` early return on that path: a diff of an empty
/// snapshot set against the fresh one carries no refused change either, so
/// deleting the early return would change nothing this test can see.
#[test]
fn an_existing_empty_baseline_directory_is_still_a_first_publication() {
    let dir = TempDir::new("gate-empty-dir-first");
    let root = package_workspace(&dir, THREE);
    let published = root.join(".ridl").join("baseline");
    std::fs::create_dir_all(&published).expect("create the empty baseline directory");

    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);

    assert_eq!(
        code, 0,
        "an empty output directory is a first publication, not something to compare against:\n\
         {stderr}",
    );
    assert!(
        !stderr.contains("RIDL-408"),
        "a first publication draws no refusal:\n{stderr}",
    );
    assert!(
        published.join("veh.cluster.ir.json").is_file(),
        "the snapshot is written into the directory that was already there",
    );
}

/// The gate reports every untombstoned removal it finds in one run, not just
/// the first, so one run tells the author the whole correction.
#[test]
fn a_refusal_names_every_untombstoned_removal_in_one_run() {
    let dir = TempDir::new("gate-reports-all");
    let root = package_workspace(&dir, FOUR);
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);
    assert_eq!(code, 0, "the first baseline is written: {stderr}");

    dir.write("cluster.ridl", TWO_BARE_REMOVALS);
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);

    assert_eq!(
        code, 1,
        "a refused publication is a negative answer, not a tool failure:\n{stderr}",
    );
    assert!(
        stderr.contains("doorClosed"),
        "the refusal names the first removed interaction:\n{stderr}",
    );
    assert!(
        stderr.contains("doorLocked"),
        "the refusal names the second removed interaction, not just the first:\n{stderr}",
    );
    assert_eq!(
        stderr.matches("RIDL-408").count(),
        2,
        "two refusals for two removed interactions, and no third for `doorAjar` sliding:\n\
         {stderr}",
    );
}

/// A tombstone that retires the right name at the wrong ordinal is still a
/// refusal: `reserved doorClosed` in `MISPLACED_TOMBSTONE` holds ordinal 3,
/// not the ordinal 2 `doorClosed` held in the published baseline, so the
/// surviving interactions would slide into the freed slot (ridl §11). This
/// draws the misplaced-tombstone wording, never the bare-removal one — the
/// source does retire the name, just not in the slot it must hold.
#[test]
fn baseline_refuses_a_tombstone_at_the_wrong_ordinal() {
    let dir = TempDir::new("gate-misplaced-tombstone");
    let root = package_workspace(&dir, THREE);
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);
    assert_eq!(code, 0, "the first baseline is written: {stderr}");

    dir.write("cluster.ridl", MISPLACED_TOMBSTONE);
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);

    assert_eq!(
        code, 1,
        "a tombstone at the wrong ordinal is still a refusal:\n{stderr}",
    );
    assert_eq!(
        stderr.matches("RIDL-408").count(),
        1,
        "one refusal for the one misplaced tombstone; `doorLocked` moving up is its \
         consequence, not a second refusal:\n{stderr}",
    );
    assert!(
        stderr.contains("retires `doorClosed` in `VehicleStatus` with a tombstone")
            && stderr.contains("not at the ordinal the interaction held (ordinal 2)")
            && stderr.contains("Move `reserved doorClosed` to ordinal 2"),
        "the misplaced-tombstone wording is drawn and names the ordinal to move the \
         tombstone to:\n{stderr}",
    );
    assert!(
        !stderr.contains("is gone from the source"),
        "the bare-removal wording must not fire when the source does retire the name:\n{stderr}",
    );
    assert!(
        stderr.contains("cluster.ridl:6:3") && stderr.contains("6 │   reserved doorClosed"),
        "the tombstone is on line 6 of the source, so the span points at that line:\n{stderr}",
    );
}

/// A tombstone already recorded in the baseline being replaced, dropped from
/// the source, is a refusal too: a tombstone is a permanent reservation
/// (ridl §11), so deleting the `reserved` line does not un-retire the slot.
/// This draws the dropped-tombstone wording, never the bare-removal one — the
/// source never held the interaction live at all here, only its retirement,
/// and the retirement is what was dropped.
#[test]
fn baseline_refuses_a_dropped_tombstone() {
    let dir = TempDir::new("gate-dropped-tombstone");
    let root = package_workspace(&dir, TOMBSTONED_REMOVAL);
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);
    assert_eq!(code, 0, "the first baseline is written: {stderr}");

    dir.write("cluster.ridl", BARE_REMOVAL);
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);

    assert_eq!(
        code, 1,
        "dropping an already-published tombstone is still a refusal:\n{stderr}",
    );
    assert_eq!(
        stderr.matches("RIDL-408").count(),
        1,
        "one refusal for the one dropped tombstone:\n{stderr}",
    );
    assert!(
        stderr.contains("records `doorClosed` in `VehicleStatus` as retired (ordinal 2)")
            && stderr.contains("dropped the tombstone")
            && stderr.contains("Put `reserved doorClosed` back at ordinal 2"),
        "the dropped-tombstone wording is drawn, naming the interface and the ordinal the \
         tombstone held:\n{stderr}",
    );
    assert!(
        !stderr.contains("is gone from the source"),
        "the bare-removal wording must not fire when the baseline already retired the \
         name:\n{stderr}",
    );
    assert!(
        stderr.contains("┌─") && stderr.contains("interface VehicleStatus {"),
        "the tombstone is gone from the source, so the span falls back to the interface's \
         name:\n{stderr}",
    );
}

/// The wording is decided by asking the published IR whether it retires *this*
/// name in *this* interface, so a tombstone for another name in the same body
/// must not turn a bare removal into a dropped tombstone.
#[test]
fn a_tombstone_for_another_name_does_not_change_the_wording() {
    let dir = TempDir::new("gate-other-tombstone");
    let root = package_workspace(&dir, THREE_WITH_ANOTHER_TOMBSTONE);
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);
    assert_eq!(code, 0, "the first baseline is written: {stderr}");

    dir.write("cluster.ridl", BARE_REMOVAL_WITH_ANOTHER_TOMBSTONE);
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);

    assert_eq!(code, 1, "the bare removal is refused:\n{stderr}");
    assert!(
        stderr.contains("`doorClosed` is gone from the source") && stderr.contains("(ordinal 3)"),
        "the published IR reserves `legacyTemp`, not `doorClosed`, so this is a bare removal \
         of the interaction at ordinal 3:\n{stderr}",
    );
    assert!(
        !stderr.contains("dropped the tombstone"),
        "another name's tombstone is not this name's:\n{stderr}",
    );
}

/// The same lookup must read the interface the diff path names: a sibling
/// interface that happens to retire the same name, declared first, is not the
/// one the removal happened in.
#[test]
fn a_sibling_interface_reserving_the_name_does_not_change_the_wording() {
    let dir = TempDir::new("gate-sibling-tombstone");
    let root = package_workspace(&dir, SIBLING_RESERVES_THE_NAME);
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);
    assert_eq!(code, 0, "the first baseline is written: {stderr}");

    dir.write("cluster.ridl", SIBLING_RESERVES_THE_NAME_REMOVED);
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);

    assert_eq!(code, 1, "the bare removal is refused:\n{stderr}");
    assert_eq!(
        stderr.matches("RIDL-408").count(),
        1,
        "`Legacy` is unchanged, so only `VehicleStatus` draws a refusal:\n{stderr}",
    );
    assert!(
        stderr.contains("`doorClosed` is gone from the source")
            && stderr.contains("in `VehicleStatus`"),
        "`VehicleStatus` never retired `doorClosed`; `Legacy` did, and it is not the \
         interface the removal happened in:\n{stderr}",
    );
    assert!(
        !stderr.contains("dropped the tombstone"),
        "a sibling's tombstone is not this interface's:\n{stderr}",
    );
}

/// An inline-form service's body is an interface shape reached through
/// `Package::shapes`, not `Package::interfaces`. A tombstone dropped from it
/// draws the dropped-tombstone wording exactly as one dropped from a declared
/// interface does.
#[test]
fn baseline_refuses_a_dropped_tombstone_in_an_inline_service() {
    let dir = TempDir::new("gate-inline-dropped-tombstone");
    let root = package_workspace(&dir, INLINE_SERVICE_TOMBSTONED);
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);
    assert_eq!(code, 0, "the first baseline is written: {stderr}");

    dir.write("cluster.ridl", INLINE_SERVICE_TOMBSTONE_DROPPED);
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);

    assert_eq!(
        code, 1,
        "dropping a tombstone from an inline body is still a refusal:\n{stderr}",
    );
    assert!(
        stderr.contains("records `doorClosed` in `veh.cluster.Doors` as retired (ordinal 2)")
            && stderr.contains("dropped the tombstone"),
        "the inline body's tombstone is found under the service's global name:\n{stderr}",
    );
}

/// A retired name redeclared live inside an inline-form service is refused too.
/// The refusal depends on `Package::shapes` resolving the inline body, which the
/// published side and the fresh side both reach through the service's global
/// name rather than through `Package::interfaces`.
#[test]
fn baseline_refuses_a_redeclared_name_in_an_inline_service() {
    let dir = TempDir::new("gate-inline-redeclared-name");
    let root = package_workspace(&dir, INLINE_SERVICE_TOMBSTONED);
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);
    assert_eq!(code, 0, "the first baseline is written: {stderr}");

    dir.write("cluster.ridl", INLINE_SERVICE_TOMBSTONE_REDECLARED);
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);

    assert_eq!(
        code, 1,
        "redeclaring a retired name in an inline body is a refusal:\n{stderr}",
    );
    assert_eq!(
        stderr.matches("RIDL-408").count(),
        1,
        "one refusal for the one redeclared name:\n{stderr}",
    );
    assert!(
        stderr.contains("`doorClosed` is declared again in `veh.cluster.Doors`"),
        "the redeclared-name wording names the service's global name:\n{stderr}",
    );
}

/// An interaction appended at the end of the body is the sanctioned way to
/// grow an interface (ridl §11): no ordinal moves and nothing is dropped, so
/// the gate must admit it (baseline gate design §4).
#[test]
fn baseline_publishes_an_append() {
    let dir = TempDir::new("gate-admits-append");
    let root = package_workspace(&dir, THREE);
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);
    assert_eq!(code, 0, "the first baseline is written: {stderr}");

    let snapshot = root
        .join(".ridl")
        .join("baseline")
        .join("veh.cluster.ir.json");
    let before = std::fs::read(&snapshot).expect("the first published snapshot is readable");

    dir.write("cluster.ridl", FOUR);
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);

    assert_eq!(code, 0, "an append publishes:\n{stderr}");
    assert!(
        !stderr.contains("RIDL-408"),
        "an append drops nothing, so it draws no refusal:\n{stderr}",
    );
    let after = std::fs::read(&snapshot).expect("the republished snapshot is readable");
    assert_ne!(before, after, "the append replaces the published snapshot");
    let carries = |bytes: &[u8]| String::from_utf8_lossy(bytes).contains("doorAjar");
    assert!(
        !carries(&before) && carries(&after),
        "the append is published: the snapshot must now carry `doorAjar`, which the first \
         publication did not",
    );
}

/// A tombstone that already exists and moves is `InteractionReordered`, not
/// `InteractionRemoved`, and the gate publishes it: `ridl diff` reports the
/// move as breaking and RIDL-407 warns about it at desk time, but whether
/// publication should refuse it is open (ridl §17.12). This pins the current
/// behaviour, so that widening the refusal to `InteractionReordered` is a
/// deliberate change to a recorded open question rather than an accident.
#[test]
fn baseline_publishes_a_moved_existing_tombstone() {
    let dir = TempDir::new("gate-moved-tombstone");
    let root = package_workspace(&dir, TOMBSTONED_REMOVAL);
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);
    assert_eq!(code, 0, "the first baseline is written: {stderr}");

    dir.write("cluster.ridl", MISPLACED_TOMBSTONE);
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);

    assert_eq!(
        code, 0,
        "a moved existing tombstone publishes today (ridl §17.12 records the question):\n\
         {stderr}",
    );
    assert!(
        !stderr.contains("RIDL-408"),
        "the gate reads no `InteractionReordered` change:\n{stderr}",
    );
}

/// Two interfaces behind a named-form service listing both. A named-form
/// service carries no number of its own and its list is a set (ridl §14.5).
const NAMED_SERVICE_TWO: &str = "package veh.cluster
type DoorState: integer [0..1]
interface Doors {
  event doorOpened: DoorState @[100ms..1s]
}
interface Lights {
  event lightOn: DoorState @[100ms..1s]
}
service Dash : Doors, Lights
";

/// `NAMED_SERVICE_TWO` with `Lights` dropped from the service's list. The
/// interface itself stays declared.
const NAMED_SERVICE_ONE: &str = "package veh.cluster
type DoorState: integer [0..1]
interface Doors {
  event doorOpened: DoorState @[100ms..1s]
}
interface Lights {
  event lightOn: DoorState @[100ms..1s]
}
service Dash : Doors
";

/// `NAMED_SERVICE_TWO` with the service deleted and both interfaces kept.
const NAMED_SERVICE_NONE: &str = "package veh.cluster
type DoorState: integer [0..1]
interface Doors {
  event doorOpened: DoorState @[100ms..1s]
}
interface Lights {
  event lightOn: DoorState @[100ms..1s]
}
";

/// Asserts that republishing `fresh` over a baseline published from `base`
/// is not refused by the gate: exit 0, no RIDL-408, and the snapshot changed.
fn assert_republish_is_not_refused(label: &str, base: &str, fresh: &str) {
    let dir = TempDir::new(label);
    let root = package_workspace(&dir, base);
    publish(&root);
    let before = std::fs::read(snapshot(&root)).expect("the published snapshot is readable");

    dir.write("cluster.ridl", fresh);
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);

    assert_eq!(code, 0, "the republication is admitted:\n{stderr}");
    assert!(
        !stderr.contains("RIDL-408"),
        "the gate reads no refused change:\n{stderr}",
    );
    let after = std::fs::read(snapshot(&root)).expect("the republished snapshot is readable");
    assert_ne!(before, after, "the new snapshot is published");
}

/// A named-form service removed whole is not refused (ridl §17.14): the
/// service carries no identity of its own, and the interfaces it listed are
/// kept. A rule widening the refusal to every `DeclRemoved` would refuse it.
#[test]
fn baseline_publishes_a_named_form_service_removed_whole() {
    assert_republish_is_not_refused(
        "gate-service-removed",
        NAMED_SERVICE_TWO,
        NAMED_SERVICE_NONE,
    );
}

/// An interface leaving a named-form service's list is not refused (ridl
/// §17.14): the list is a set the gate does not read.
#[test]
fn baseline_publishes_a_shape_dropped_from_a_named_service_list() {
    assert_republish_is_not_refused(
        "gate-service-list-shrinks",
        NAMED_SERVICE_TWO,
        NAMED_SERVICE_ONE,
    );
}

/// A live interaction inserted ahead of an existing one moves the ordinals
/// after it. `ridl diff` and RIDL-407 report that, and the gate does not
/// refuse it: no ordinal record is lost, so what is published is a deliberate
/// change to the wire, which the gate leaves to `ridl diff`. A refusal widened
/// to `InteractionInserted` would stop this republication.
#[test]
fn baseline_publishes_an_interaction_inserted_mid_body() {
    assert_republish_is_not_refused("gate-mid-insert", THREE, INSERTED_MID_BODY);
}

/// `THREE` with `doorAjar` inserted between `doorOpened` and `doorClosed`.
const INSERTED_MID_BODY: &str = "package veh.cluster
type DoorState: integer [0..1]
interface VehicleStatus {
  event doorOpened: DoorState @[100ms..1s]
  event doorAjar: DoorState @[100ms..1s]
  event doorClosed: DoorState @[100ms..1s]
  event doorLocked: DoorState @[100ms..1s]
}
";

/// An inline-form service `Doors`, numbered `service:veh.cluster.Doors 1`.
const SERVICE_INLINE: &str = "package veh.cluster
type DoorState: integer [0..1]
service Doors {
  event doorOpened: DoorState @[100ms..1s]
}
";

/// `SERVICE_INLINE` switched to the named form: the same body moves into an
/// interface `doors`, and the service lists it.
const SERVICE_NAMED: &str = "package veh.cluster
type DoorState: integer [0..1]
interface doors {
  event doorOpened: DoorState @[100ms..1s]
}
service Doors : doors
";

/// A service switched from the inline to the named form is not refused by the
/// tombstone gate (ridl §17.14): `ridl-diff` reports `ServiceChanged`, which
/// the gate does not read. The shape's number moves with a recorded rename
/// (`ridl lock --rename`), which is the sanctioned refactor, so the lock's
/// gate has nothing to refuse either.
#[test]
fn baseline_publishes_a_service_switched_from_inline_to_named_form() {
    let dir = TempDir::new("gate-form-switch");
    let root = package_workspace(&dir, SERVICE_INLINE);
    publish(&root);

    dir.write("cluster.ridl", SERVICE_NAMED);
    let (code, _, stderr) = ridl(&[
        "lock".as_ref(),
        root.as_os_str(),
        "--rename".as_ref(),
        "service:veh.cluster.Doors=doors".as_ref(),
    ]);
    assert_eq!(code, 0, "the rename is recorded: {stderr}");
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);

    assert_eq!(code, 0, "the form switch is admitted:\n{stderr}");
    assert!(
        !stderr.contains("RIDL-408"),
        "the gate reads no refused change:\n{stderr}",
    );
}

/// The gate compares against the directory publication is about to replace,
/// which is `--out` when given — never the default `.ridl/baseline/`. A gate
/// reading the default directory would compare against nothing for every
/// `--out` user and publish the removal as a first publication.
#[test]
fn the_gate_reads_the_out_directory() {
    let dir = TempDir::new("gate-out");
    let root = package_workspace(&dir, THREE);
    let out = dir.path().join("published");
    let (code, _, stderr) = ridl(&[
        "baseline".as_ref(),
        root.as_os_str(),
        "--out".as_ref(),
        out.as_os_str(),
    ]);
    assert_eq!(
        code, 0,
        "the first baseline is written to `--out`: {stderr}"
    );

    dir.write("cluster.ridl", BARE_REMOVAL);
    let (code, _, stderr) = ridl(&[
        "baseline".as_ref(),
        root.as_os_str(),
        "--out".as_ref(),
        out.as_os_str(),
    ]);

    assert_eq!(
        code, 1,
        "the removal is refused against the snapshot in `--out`:\n{stderr}",
    );
    assert!(
        stderr.contains("RIDL-408"),
        "the refusal carries its code:\n{stderr}",
    );
    assert!(
        !root.join(".ridl").exists(),
        "the default directory is neither read nor created when `--out` is given",
    );
}

/// A live interaction declared under a name the published baseline retires
/// is a refusal: the tombstone is a permanent reservation (ridl §11), and a
/// consumer holding the old contract would read the new interaction as the
/// retired one. `ridl_diff` reports this as `ReservedNameRedeclared`, not
/// `InteractionRemoved`, so a gate reading removals alone published it.
#[test]
fn baseline_refuses_an_interaction_redeclared_over_its_tombstone() {
    let dir = TempDir::new("gate-redeclared-tombstone");
    let root = package_workspace(&dir, TOMBSTONED_REMOVAL);
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);
    assert_eq!(code, 0, "the first baseline is written: {stderr}");

    dir.write("cluster.ridl", TOMBSTONE_REDECLARED);
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);

    assert_eq!(
        code, 1,
        "redeclaring a retired name is still a refusal:\n{stderr}",
    );
    assert_eq!(
        stderr.matches("RIDL-408").count(),
        1,
        "one refusal for the one redeclared name:\n{stderr}",
    );
    assert!(
        stderr.contains("`doorClosed` is declared again in `VehicleStatus`")
            && stderr.contains("keep `reserved doorClosed` at ordinal 2"),
        "the redeclared-name wording names the interaction, the interface and the tombstone's \
         ordinal:\n{stderr}",
    );
    assert!(
        stderr.contains("┌─") && stderr.contains("event doorClosed: DoorState @[100ms..1s]"),
        "the span points at the redeclaration, which is in the source:\n{stderr}",
    );
}

/// A published `.ir.json` that cannot be parsed stays fail-closed: it cannot
/// be shown safe to replace, and replacing it would destroy whatever ordinal
/// record it held without any report — the exact failure the gate exists to
/// prevent (baseline gate design §3, "a published snapshot that cannot be
/// parsed", with the remedy amended under D-5). Republishing over it exits 2,
/// names the remedy, touches the corrupt file not at all, and removes the
/// staging directory the compile wrote before the gate ran.
#[test]
fn baseline_refuses_to_republish_over_a_corrupt_snapshot() {
    let dir = TempDir::new("gate-corrupt-snapshot");
    let root = package_workspace(&dir, THREE);
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);
    assert_eq!(code, 0, "the first baseline is written: {stderr}");

    let snapshot = root
        .join(".ridl")
        .join("baseline")
        .join("veh.cluster.ir.json");
    let corrupt = "<<<<<<< HEAD\n";
    std::fs::write(&snapshot, corrupt).expect("overwrite the published snapshot with garbage");

    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);

    assert_eq!(
        code, 2,
        "a published snapshot that cannot be parsed cannot be shown safe to replace:\n{stderr}",
    );
    assert!(
        stderr.contains("restore it from version control")
            && stderr.contains("with that toolchain"),
        "the message names a remedy for each cause it cannot tell apart — a damaged file, and \
         a snapshot another toolchain wrote:\n{stderr}",
    );
    let compare = stderr.find("compare the source against the snapshot directory");
    let remove = stderr.find("then remove the file");
    assert!(
        compare.is_some() && remove.is_some() && compare < remove,
        "the remedy has the other toolchain compare the source before the file is removed, so \
         the record is never discarded unread:\n{stderr}",
    );
    assert!(
        stderr.contains("`ridl diff BASELINE SOURCE`, which exits 1 on a breaking change")
            && stderr.contains("`ridl check --baseline` only warns and exits 0"),
        "the comparison named is one that fails on a break:\n{stderr}",
    );
    let after =
        std::fs::read_to_string(&snapshot).expect("the corrupt file is still readable, untouched");
    assert_eq!(
        after, corrupt,
        "a refused publication rewrites nothing, corrupt or not",
    );
    let staging = root.join(".ridl").join(".baseline.staging");
    assert!(
        !staging.exists(),
        "an exit-2 refusal removes the staging directory the compile wrote, exactly as an \
         exit-1 refusal does: {}",
        staging.display(),
    );
}

/// The remedy of [`baseline_refuses_to_republish_over_a_corrupt_snapshot`] is
/// advice for the published baseline only. `ridl check --baseline` is handed a
/// path by its caller, so "remove the file" or "restore it from version
/// control" would be wrong advice there: the command exits 2 with the bare
/// parse error.
#[test]
fn check_baseline_names_no_remedy_for_a_corrupt_snapshot() {
    let dir = TempDir::new("check-corrupt-snapshot");
    let root = package_workspace(&dir, THREE);
    publish(&root);
    let path = snapshot(&root);
    std::fs::write(&path, "<<<<<<< HEAD\n").expect("overwrite the snapshot with garbage");

    let (code, _, stderr) = ridl(&[
        "check".as_ref(),
        root.as_os_str(),
        "--baseline".as_ref(),
        path.as_os_str(),
    ]);

    assert_eq!(code, 2, "a corrupt snapshot is an input error:\n{stderr}");
    assert!(
        stderr.contains("veh.cluster.ir.json"),
        "the message names the file that cannot be read:\n{stderr}",
    );
    assert_no_published_remedy(&stderr);
}

/// The same scope for `ridl diff`: a corrupt `.ir.json` is exit 2 with no
/// advice that belongs to the publication gate.
#[test]
fn diff_names_no_remedy_for_a_corrupt_snapshot() {
    let dir = TempDir::new("diff-corrupt-snapshot");
    let root = package_workspace(&dir, THREE);
    publish(&root);
    let path = snapshot(&root);
    std::fs::write(&path, "<<<<<<< HEAD\n").expect("overwrite the snapshot with garbage");

    let (code, _, stderr) = ridl(&["diff".as_ref(), path.as_os_str(), root.as_os_str()]);

    assert_eq!(code, 2, "a corrupt snapshot is an input error:\n{stderr}");
    assert_no_published_remedy(&stderr);
}

/// The two phrases the publication gate's remedy carries and no other
/// command may.
fn assert_no_published_remedy(stderr: &str) {
    assert!(
        !stderr.contains("restore it from version control") && !stderr.contains("remove the file"),
        "the publication gate's remedy is not advice for this command:\n{stderr}",
    );
}

// --- The interface level: the lock's publication rules (lock design §8) -----

/// Lock design §4, row 1, the `ridl baseline` column: a declaration with no
/// lock entry compiles with a provisional number, and publication refuses it
/// — RIDL-411, exit 1, nothing written, the span at the declaration — until
/// plain `ridl lock` records the number, after which the same source
/// publishes.
#[test]
fn baseline_refuses_a_provisional_number() {
    let dir = TempDir::new("gate-provisional");
    let root = package_workspace(&dir, THREE);
    dir.write("cluster.ridl", THREE_AND_LIGHTS);

    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);

    assert_eq!(code, 1, "a provisional number is refused:\n{stderr}");
    assert!(
        stderr.contains("error[RIDL-411]"),
        "the refusal carries its code:\n{stderr}",
    );
    assert!(
        stderr.contains("`Lights` has a provisional interface number (2)"),
        "the message names the interface and the number the checker showed:\n{stderr}",
    );
    assert!(
        stderr.contains(&format!("Run `ridl lock {}`", root.display())),
        "the message names the command that records the number:\n{stderr}",
    );
    assert!(
        stderr.contains("┌─") && stderr.contains("interface Lights"),
        "the span points at the declaration:\n{stderr}",
    );
    assert!(
        !stderr.contains("RIDL-408"),
        "the interaction level has nothing to refuse:\n{stderr}",
    );
    assert!(
        !root.join(".ridl").join("baseline").exists(),
        "nothing is published",
    );
    assert!(
        !root.join(".ridl").join(".baseline.staging").exists(),
        "the staging directory is removed",
    );

    let (code, _, stderr) = ridl(&["lock".as_ref(), root.as_os_str()]);
    assert_eq!(code, 0, "the number is recorded: {stderr}");
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);
    assert_eq!(
        code, 0,
        "with the number recorded, the same source publishes:\n{stderr}",
    );
    assert!(snapshot(&root).is_file(), "the snapshot is written");
}

/// Lock design §4, row 5: with no baseline published yet, an entry with no
/// declaration beside a declaration with no entry is RIDL-409 at the compile,
/// so `ridl baseline` never reaches its gate; once `ridl lock --rename`
/// records the fix, the first publication has nothing to compare against and
/// goes through with no diagnostic.
#[test]
fn the_first_publication_after_a_lock_fix_compares_nothing() {
    let dir = TempDir::new("gate-first-after-fix");
    dir.write("ridl.toml", MANIFEST);
    dir.write("cluster.ridl", THREE_AND_LIGHTS);
    dir.write(
        "interfaces.lock",
        &format!("{LOCK_HEADER}next 3\nVehicleStatus 1\nLamps 2\n"),
    );
    let root = dir.path().to_path_buf();

    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);
    assert_eq!(code, 1, "the compile fails on the orphan entry:\n{stderr}");
    assert!(
        stderr.contains("error[RIDL-409]"),
        "the compile's diagnostic:\n{stderr}",
    );
    assert!(
        !stderr.contains("RIDL-41"),
        "the gate does not run after a failed compile:\n{stderr}",
    );
    assert!(
        !root.join(".ridl/baseline").exists(),
        "no baseline is published"
    );
    assert!(
        std::fs::read_dir(root.join(".ridl"))
            .unwrap()
            .all(|entry| !entry
                .unwrap()
                .file_name()
                .to_string_lossy()
                .starts_with(".baseline.staging")),
        "the failed compile removes its own reserved stage"
    );

    let (code, _, stderr) = ridl(&[
        "lock".as_ref(),
        root.as_os_str(),
        "--rename".as_ref(),
        "Lamps=Lights".as_ref(),
    ]);
    assert_eq!(code, 0, "the rename is recorded: {stderr}");
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);
    assert_eq!(code, 0, "the first publication after the fix:\n{stderr}");
    assert!(
        !stderr.contains("RIDL-"),
        "nothing to compare against, nothing provisional:\n{stderr}",
    );
    assert!(snapshot(&root).is_file(), "the snapshot is written");
}

/// Lock design §4, row 6, first phase: a lock line deleted by hand leaves
/// its declaration provisional. The build cannot see that, and publication
/// refuses it with RIDL-411 — the provisional number is taken from `next`,
/// so the deleted number is not reused — leaving the published snapshot
/// byte-identical.
#[test]
fn a_hand_deleted_lock_line_is_ridl_411_while_its_declaration_is_provisional() {
    let dir = TempDir::new("gate-deleted-line-provisional");
    let root = package_workspace(&dir, THREE_AND_LIGHTS);
    publish(&root);
    let before = std::fs::read(snapshot(&root)).expect("the published snapshot is readable");

    dir.write(
        "interfaces.lock",
        &format!("{LOCK_HEADER}{LOCK_WITHOUT_LIGHTS}"),
    );
    let (code, _, stderr) = ridl(&["check".as_ref(), root.as_os_str()]);
    assert_eq!(code, 0, "the build cannot see a deleted line:\n{stderr}");

    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);

    assert_eq!(code, 1, "the provisional number is refused:\n{stderr}");
    assert!(
        stderr.contains("error[RIDL-411]")
            && stderr.contains("`Lights` has a provisional interface number (3)"),
        "the number comes from `next`, not from the deleted line:\n{stderr}",
    );
    let after = std::fs::read(snapshot(&root)).expect("the published snapshot survives");
    assert_eq!(before, after, "a refused publication rewrites nothing");
    assert!(
        !root.join(".ridl").join(".baseline.staging").exists(),
        "the staging directory is removed",
    );
}

/// Lock design §4, row 6, second phase, and §7 row 6 at publication: after
/// plain `ridl lock` gives the kept declaration a fresh number, the number
/// the baseline holds is absent from the fresh side and not retired —
/// RIDL-412, exit 1, the published snapshot byte-identical, the staging
/// directory removed. Nothing here is RIDL-408: the interaction level is
/// untouched.
#[test]
fn baseline_refuses_a_number_dropped_without_a_retired_entry() {
    let dir = TempDir::new("gate-dropped-number");
    let root = package_workspace(&dir, THREE_AND_LIGHTS);
    publish(&root);
    let before = std::fs::read(snapshot(&root)).expect("the published snapshot is readable");

    dir.write(
        "interfaces.lock",
        &format!("{LOCK_HEADER}{LOCK_WITHOUT_LIGHTS}"),
    );
    let (code, stdout, stderr) = ridl(&["lock".as_ref(), root.as_os_str()]);
    assert_eq!(
        code, 0,
        "the kept declaration gets a fresh number: {stderr}"
    );
    assert_eq!(stdout, "allocated Lights 3\n", "`next` was never lowered");

    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);

    assert_eq!(code, 1, "the dropped number is refused:\n{stderr}");
    assert_eq!(
        stderr.matches("RIDL-412").count(),
        1,
        "one refusal for the one dropped number:\n{stderr}",
    );
    assert!(
        stderr.contains("`Lights` holds interface number 1 in the baseline being replaced")
            && stderr.contains("Restore the line `Lights 1`")
            && stderr.contains("`Lights 1 retired` when the interface is gone"),
        "the message names the number and the line that restores its record:\n{stderr}",
    );
    assert!(
        !stderr.contains("RIDL-408") && !stderr.contains("RIDL-411"),
        "the interaction level is untouched and nothing is provisional:\n{stderr}",
    );
    let after = std::fs::read(snapshot(&root)).expect("the published snapshot survives");
    assert_eq!(before, after, "a refused publication rewrites nothing");
    assert!(
        !root.join(".ridl").join(".baseline.staging").exists(),
        "the staging directory is removed",
    );
}

/// Lock design §7, row 5, at publication: an interface removed with its entry
/// retired — `ridl lock --retire` — is the sanctioned removal. It publishes,
/// and the new snapshot records the retired number.
#[test]
fn baseline_publishes_a_retired_number() {
    let dir = TempDir::new("gate-retired-number");
    let root = package_workspace(&dir, THREE_AND_LIGHTS);
    publish(&root);

    dir.write("cluster.ridl", THREE);
    let (code, stdout, stderr) = ridl(&[
        "lock".as_ref(),
        root.as_os_str(),
        "--retire".as_ref(),
        "Lights".as_ref(),
    ]);
    assert_eq!(code, 0, "the retirement is recorded: {stderr}");
    assert_eq!(stdout, "retired Lights 1\n");

    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);

    assert_eq!(code, 0, "a retired number publishes:\n{stderr}");
    assert!(
        !stderr.contains("RIDL-"),
        "the sanctioned removal draws no refusal:\n{stderr}",
    );
    let text = std::fs::read_to_string(snapshot(&root)).expect("the republished snapshot");
    assert!(
        text.contains("\"retired\"") && text.contains("\"name\": \"Lights\""),
        "the snapshot records the retired entry:\n{text}",
    );
}

/// Plan decision PD-9: an interface published before the lock existed
/// carries `number` 0, which is never allocated, so it never had an entry.
/// `ridl diff` matches it by name and reports its removal as breaking, and
/// RIDL-412 does not refuse it. The pre-lock snapshot is made by publishing
/// and rewriting the number to 0 — the shape a snapshot from before the lock
/// has.
#[test]
fn a_pre_lock_baseline_is_not_refused_for_an_interface_removal() {
    let dir = TempDir::new("gate-pre-lock");
    let root = package_workspace(&dir, THREE_AND_LIGHTS);
    publish(&root);
    // The manual snapshot mutation models a baseline without context evidence.
    std::fs::remove_file(root.join(".ridl/baseline/context.json")).expect("make a legacy baseline");
    let path = snapshot(&root);
    let text = std::fs::read_to_string(&path).expect("the published snapshot is readable");
    assert!(
        text.contains("\"number\": 1"),
        "`Lights` was published under number 1:\n{text}",
    );
    std::fs::write(&path, text.replace("\"number\": 1", "\"number\": 0"))
        .expect("rewrite the snapshot as a pre-lock one");

    dir.write("cluster.ridl", THREE);
    dir.write(
        "interfaces.lock",
        &format!("{LOCK_HEADER}{LOCK_WITHOUT_LIGHTS}"),
    );
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);

    assert_eq!(
        code, 0,
        "a number the lock never allocated has no record to lose:\n{stderr}",
    );
    assert!(
        !stderr.contains("RIDL-412") && !stderr.contains("RIDL-408"),
        "neither gate refuses:\n{stderr}",
    );
}

/// The interface level is outside the RIDL-408 gate — the claim the retired
/// service-tombstone test used to state. A whole interface removed is
/// refused by the lock's own rules instead: with its entry still live the
/// build fails first (RIDL-409, the compile), so publication never reaches
/// its gate, and only a hand-deleted line reaches RIDL-412.
#[test]
fn a_whole_interface_removed_is_refused_by_the_lock_not_the_tombstone_gate() {
    let dir = TempDir::new("gate-whole-interface");
    let root = package_workspace(&dir, THREE_AND_LIGHTS);
    publish(&root);
    let before = std::fs::read(snapshot(&root)).expect("the published snapshot is readable");

    dir.write("cluster.ridl", THREE);
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);

    assert_eq!(code, 1, "the live entry fails the compile:\n{stderr}");
    assert!(
        stderr.contains("error[RIDL-409]"),
        "the build's diagnostic, naming the retire:\n{stderr}",
    );
    assert!(
        !stderr.contains("RIDL-408") && !stderr.contains("RIDL-412"),
        "no gate runs after a failed compile:\n{stderr}",
    );
    let after = std::fs::read(snapshot(&root)).expect("the published snapshot survives");
    assert_eq!(before, after, "a failed compile rewrites nothing");
}

/// A rename across packages of one unit keeps the number, so the unit still
/// declares it and the gate does not refuse the replacement (RIDL-412).
#[test]
fn an_interface_moved_to_another_package_of_the_unit_is_not_refused() {
    let dir = TempDir::new("gate-cross-package-move");
    dir.write(
        "ridl.toml",
        "[package]\nname = \"veh.hmi\"\nversion = \"1.0.0\"\n",
    );
    dir.write(
        "hmi.ridl",
        "package veh.hmi\ntype Level: integer [0..9]\ninterface Session { signal s : Level @[100ms..1s] }\n",
    );
    let speed = |package: &str| {
        format!(
            "package {package}\nimport veh.hmi.Level\ninterface Speed {{ signal v : Level @[100ms..1s] }}\n"
        )
    };
    dir.write("cluster/speed.ridl", &speed("veh.hmi.cluster"));
    // The package keeps another interface, so it is still in the fresh set.
    dir.write(
        "cluster/gauge.ridl",
        "package veh.hmi.cluster\nimport veh.hmi.Level\ninterface Gauge { signal g : Level @[100ms..1s] }\n",
    );
    let root = dir.path().to_path_buf();
    let (code, _, stderr) = ridl(&["lock".as_ref(), root.as_os_str()]);
    assert_eq!(code, 0, "the fixture's lock is allocated: {stderr}");
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);
    assert_eq!(code, 0, "the first publication: {stderr}");

    std::fs::remove_file(root.join("cluster/speed.ridl")).expect("remove the old source");
    dir.write("climate/speed.ridl", &speed("veh.hmi.climate"));
    let (code, _, stderr) = ridl(&[
        "lock".as_ref(),
        root.as_os_str(),
        "--rename".as_ref(),
        "cluster.Speed=climate.Speed".as_ref(),
    ]);
    assert_eq!(code, 0, "the rename is recorded: {stderr}");

    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);
    assert_eq!(code, 0, "the unit still declares the number:\n{stderr}");
    assert!(!stderr.contains("RIDL-412"), "stderr:\n{stderr}");
}

/// A declared interface `doors` and an inline-form service `Doors`: two
/// shapes. Plain `ridl lock` numbers them `doors 1` and
/// `service:veh.cluster.Doors 2`, `next 3`.
const DOORS_TWICE: &str = "package veh.cluster
type DoorState: integer [0..1]
interface doors {
  event doorOpened: DoorState @[100ms..1s]
}
service Doors {
  event doorLocked: DoorState @[100ms..1s]
}
";

/// Models a snapshot from before service declarations became package symbols.
/// The old service and the interface both have the identity name `doors`.
/// Drop context evidence, as a historical snapshot has no current fingerprint.
fn give_published_service_the_historical_name(root: &Path) {
    let path = snapshot(root);
    let mut package: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(package["services"][0]["name"], "veh.cluster.Doors");
    package["services"][0]["name"] = "doors".into();
    std::fs::write(path, serde_json::to_string_pretty(&package).unwrap()).unwrap();
    std::fs::remove_file(root.join(".ridl/baseline/context.json")).unwrap();
}

/// `DOORS_TWICE` with `service Doors` deleted and `interface doors` kept.
const DOORS_INTERFACE_ONLY: &str = "package veh.cluster
type DoorState: integer [0..1]
interface doors {
  event doorOpened: DoorState @[100ms..1s]
}
";

/// `DOORS_TWICE` with both shapes deleted.
const DOORS_NONE: &str = "package veh.cluster
type DoorState: integer [0..1]
";

/// The historical service and the interface share the diff path
/// `veh.cluster/doors`. The gate must find the shape whose number is lost (2),
/// not stop at the kept interface (1).
#[test]
fn baseline_refuses_a_service_removed_beside_a_kept_interface_of_the_same_name() {
    let dir = TempDir::new("gate-service-beside-interface");
    let root = package_workspace(&dir, DOORS_TWICE);
    publish(&root);
    give_published_service_the_historical_name(&root);
    let before = std::fs::read(snapshot(&root)).expect("the published snapshot is readable");

    dir.write("cluster.ridl", DOORS_INTERFACE_ONLY);
    dir.write(
        "interfaces.lock",
        &format!("{LOCK_HEADER}next 3\ndoors 1\n"),
    );
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);

    assert_eq!(
        code, 1,
        "the service's dropped number is refused:\n{stderr}"
    );
    assert_eq!(
        stderr.matches("RIDL-412").count(),
        1,
        "one refusal for the one dropped number:\n{stderr}",
    );
    assert!(
        stderr.contains("`service:doors` holds interface number 2 in the baseline being replaced")
            && stderr.contains("Restore the line `service:doors 2`"),
        "the message names the service's number, not the kept interface's:\n{stderr}",
    );
    let after = std::fs::read(snapshot(&root)).expect("the published snapshot survives");
    assert_eq!(before, after, "a refused publication rewrites nothing");
}

/// `DOORS_TWICE` with `interface doors` deleted and `service Doors` kept.
const DOORS_SERVICE_ONLY: &str = "package veh.cluster
type DoorState: integer [0..1]
service Doors {
  event doorLocked: DoorState @[100ms..1s]
}
";

/// The mirror of
/// `baseline_refuses_a_service_removed_beside_a_kept_interface_of_the_same_name`:
/// the declared interface is removed and the inline shape of the service of
/// the same name is kept. The gate must refuse the interface's lost number
/// (1), not stop at the kept service (2).
#[test]
fn baseline_refuses_an_interface_removed_beside_a_kept_service_of_the_same_name() {
    let dir = TempDir::new("gate-interface-beside-service");
    let root = package_workspace(&dir, DOORS_TWICE);
    publish(&root);
    give_published_service_the_historical_name(&root);
    let before = std::fs::read(snapshot(&root)).expect("the published snapshot is readable");

    dir.write("cluster.ridl", DOORS_SERVICE_ONLY);
    dir.write(
        "interfaces.lock",
        &format!("{LOCK_HEADER}next 3\nservice:veh.cluster.Doors 2\n"),
    );
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);

    assert_eq!(
        code, 1,
        "the interface's dropped number is refused:\n{stderr}"
    );
    assert_eq!(
        stderr.matches("RIDL-412").count(),
        1,
        "one refusal for the one dropped number:\n{stderr}",
    );
    assert!(
        stderr.contains("`doors` holds interface number 1 in the baseline being replaced")
            && !stderr.contains("`service:doors` holds interface number"),
        "the message names the interface's number, not the kept service's:\n{stderr}",
    );
    let after = std::fs::read(snapshot(&root)).expect("the published snapshot survives");
    assert_eq!(before, after, "a refused publication rewrites nothing");
}

/// Both shapes named `doors` removed: the walk reports two interface-level
/// changes at one path, and each lost number is refused exactly once.
#[test]
fn both_shapes_of_one_name_removed_draw_one_refusal_per_number() {
    let dir = TempDir::new("gate-both-shapes-removed");
    let root = package_workspace(&dir, DOORS_TWICE);
    publish(&root);
    give_published_service_the_historical_name(&root);

    dir.write("cluster.ridl", DOORS_NONE);
    dir.write("interfaces.lock", &format!("{LOCK_HEADER}next 3\n"));
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);

    assert_eq!(code, 1, "both dropped numbers are refused:\n{stderr}");
    assert_eq!(
        stderr.matches("RIDL-412").count(),
        2,
        "one refusal per dropped number, no duplicate:\n{stderr}",
    );
    assert_eq!(
        stderr
            .matches("`doors` holds interface number 1 in the baseline being replaced")
            .count(),
        1,
        "number 1 is refused once:\n{stderr}",
    );
    assert_eq!(
        stderr
            .matches("`service:doors` holds interface number 2 in the baseline being replaced")
            .count(),
        1,
        "number 2 is refused once:\n{stderr}",
    );
}

// --- The migration from one lock per package to one lock per unit ----------

/// `text`, a published snapshot of a package of unit `veh.hmi`, as a snapshot
/// written before the IR carried `unit`: the field, the last one of the
/// package, is removed with the comma that precedes it.
fn without_unit(text: &str) -> String {
    let field = "\"unit\": \"veh.hmi\"";
    let at = text.find(field).expect("the snapshot carries the unit");
    let before = text[..at].trim_end();
    let before = before
        .strip_suffix(',')
        .expect("the unit follows another field");
    format!("{before}{}", &text[at + field.len()..])
}

/// `Session` in the root package of unit `veh.hmi`.
const SESSION: &str = "package veh.hmi\ntype Level: integer [0..9]\ninterface Session { signal s : Level @[100ms..1s] }\n";

/// A unit with `root_source` in its root package and `Speed` in the
/// subpackage `cluster`, with the baseline a release before the unit field
/// published: no `unit` in the snapshots, and each package's numbers
/// allocated by its own lock. The snapshots are the ones `ridl baseline`
/// writes now, edited back to that state by `rewrites` (snapshot file, the
/// number line as published, the number line the legacy lock gave), and the
/// legacy locks — `root_lock` in the root, `Speed 1` in `cluster` — are
/// written beside them. Returns the root.
fn legacy_per_package_baseline(
    dir: &TempDir,
    root_source: &str,
    root_lock: &str,
    rewrites: &[(&str, &str, &str)],
) -> PathBuf {
    dir.write(
        "ridl.toml",
        "[package]\nname = \"veh.hmi\"\nversion = \"1.0.0\"\n",
    );
    dir.write("hmi.ridl", root_source);
    dir.write(
        "cluster/speed.ridl",
        "package veh.hmi.cluster\nimport veh.hmi.Level\ninterface Speed { signal v : Level @[100ms..1s] }\n",
    );
    let root = dir.path().to_path_buf();
    let (code, _, stderr) = ridl(&["lock".as_ref(), root.as_os_str()]);
    assert_eq!(code, 0, "the unit's lock is allocated: {stderr}");
    publish(&root);
    let baseline = root.join(".ridl").join("baseline");
    // This fixture represents snapshots published before context artifacts existed.
    std::fs::remove_file(baseline.join("context.json")).expect("make a legacy baseline");
    for (file, before, after) in rewrites {
        let path = baseline.join(file);
        let text = std::fs::read_to_string(&path).expect("the published snapshot is readable");
        assert!(text.contains(before), "{file} carries the number:\n{text}");
        std::fs::write(&path, without_unit(&text).replace(before, after))
            .expect("rewrite the snapshot as a legacy one");
    }
    dir.write("interfaces.lock", &format!("{LOCK_HEADER}{root_lock}"));
    dir.write(
        "cluster/interfaces.lock",
        &format!("{LOCK_HEADER}next 2\nSpeed 1\n"),
    );
    root
}

/// Runs the documented migration at `root`: delete the per-package locks,
/// `ridl lock` to number the unit, then `ridl baseline`. Returns the unit's
/// new lock and `ridl baseline`'s exit code and stderr.
fn migrate(root: &Path) -> (String, i32, String) {
    std::fs::remove_file(root.join("interfaces.lock")).expect("remove the root lock");
    std::fs::remove_file(root.join("cluster/interfaces.lock")).expect("remove the subpackage lock");
    let (code, _, stderr) = ridl(&["lock".as_ref(), root.as_os_str()]);
    assert_eq!(code, 0, "the unit is numbered: {stderr}");
    let lock = std::fs::read_to_string(root.join("interfaces.lock")).expect("the unit's lock");
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);
    (lock, code, stderr)
}

/// The legacy subpackage snapshot holds `Speed` under number 1 with no unit,
/// and the unit's new numbering gives `Session` 1 and `cluster.Speed` 2; the
/// gate compares the legacy snapshot in the unit of the fresh package of the
/// same name, where number 1 is still declared, so the publication goes
/// through.
#[test]
fn the_migration_to_one_lock_per_unit_republishes_a_legacy_baseline() {
    let dir = TempDir::new("gate-migration");
    let root = legacy_per_package_baseline(
        &dir,
        SESSION,
        "next 2\nSession 1\n",
        &[
            // Replacing a text by itself only strips the snapshot's `unit`.
            ("veh.hmi.ir.json", "\"number\": 1", "\"number\": 1"),
            ("veh.hmi.cluster.ir.json", "\"number\": 2", "\"number\": 1"),
        ],
    );

    let (lock, code, stderr) = migrate(&root);
    assert!(
        lock.contains("Session 1\n") && lock.contains("cluster.Speed 2\n"),
        "the unit's numbering:\n{lock}"
    );
    assert_eq!(code, 0, "the migration publishes:\n{stderr}");
    assert!(!stderr.contains("RIDL-412"), "stderr:\n{stderr}");
    let text = std::fs::read_to_string(root.join(".ridl/baseline/veh.hmi.cluster.ir.json"))
        .expect("the republished snapshot");
    assert!(
        text.contains("\"unit\": \"veh.hmi\"") && text.contains("\"number\": 2"),
        "the snapshot now carries the unit and the unit's number:\n{text}"
    );
}

/// A legacy lock with retired entries holds a live number above the count
/// of the unit's interfaces, so the unit's new numbering never reaches it:
/// `Zeta` held 4 behind two retired numbers, and the unit now runs 1 to 3.
/// Such a baseline is refused (RIDL-412) and is republished after
/// `.ridl/baseline/` is removed: a first publication is not gated on a
/// published number.
#[test]
fn a_legacy_number_the_new_numbering_does_not_reach_is_republished_from_an_empty_baseline() {
    let dir = TempDir::new("gate-migration-reassigned");
    let root = legacy_per_package_baseline(
        &dir,
        &format!("{SESSION}interface Zeta {{ signal z : Level @[100ms..1s] }}\n"),
        "next 5\nSession 1\nOld 2 retired\nGone 3 retired\nZeta 4\n",
        &[
            ("veh.hmi.ir.json", "\"number\": 2", "\"number\": 4"),
            ("veh.hmi.cluster.ir.json", "\"number\": 3", "\"number\": 1"),
        ],
    );

    let (lock, code, stderr) = migrate(&root);
    assert!(
        lock.contains("Zeta 2\n") && lock.contains("cluster.Speed 3\n"),
        "the unit's numbering:\n{lock}"
    );
    assert_eq!(code, 1, "the number 4 of `Zeta` is lost:\n{stderr}");
    assert!(
        stderr.contains("RIDL-412") && stderr.contains("`Zeta` holds interface number 4"),
        "stderr:\n{stderr}"
    );

    std::fs::remove_dir_all(root.join(".ridl/baseline")).expect("remove the published baseline");
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);
    assert_eq!(code, 0, "a first publication is not gated:\n{stderr}");
}

/// A legacy subpackage snapshot holds `Speed` under number 5, which the
/// unit's new numbering (`Session` 1, `cluster.Speed` 2) does not reach. The
/// refusal (RIDL-412) names the interface by its key in the unit the gate
/// compared it in, `cluster.Speed` in `veh.hmi`, not by the bare name the
/// package-level spelling of a snapshot without `unit` would give.
#[test]
fn a_lost_subpackage_number_of_a_legacy_snapshot_is_named_relative_to_the_unit() {
    let dir = TempDir::new("gate-migration-subpackage-key");
    let root = legacy_per_package_baseline(
        &dir,
        SESSION,
        "next 2\nSession 1\n",
        &[
            // Replacing a text by itself only strips the snapshot's `unit`.
            ("veh.hmi.ir.json", "\"number\": 1", "\"number\": 1"),
            ("veh.hmi.cluster.ir.json", "\"number\": 2", "\"number\": 5"),
        ],
    );

    let (lock, code, stderr) = migrate(&root);
    assert!(
        lock.contains("Session 1\n") && lock.contains("cluster.Speed 2\n"),
        "the unit's numbering:\n{lock}"
    );
    assert_eq!(
        code, 1,
        "the number 5 of `cluster.Speed` is lost:\n{stderr}"
    );
    assert!(
        stderr.contains(
            "`cluster.Speed` holds interface number 5 in the baseline being replaced, in unit \
             `veh.hmi`"
        ),
        "stderr:\n{stderr}"
    );
    assert!(
        stderr.contains("Restore the line `cluster.Speed 5`")
            && stderr.contains("make `next` greater than 5"),
        "stderr:\n{stderr}"
    );
}

/// Restoring a lost legacy number also requires a sufficient allocation bound.
#[test]
fn restoring_a_legacy_number_requires_raising_next() {
    let dir = TempDir::new("gate-legacy-next");
    let root = legacy_per_package_baseline(
        &dir,
        SESSION,
        "next 2\nSession 1\n",
        &[("veh.hmi.cluster.ir.json", "\"number\": 2", "\"number\": 7")],
    );
    std::fs::remove_file(root.join("cluster/speed.ridl")).unwrap();
    dir.write("cluster/gauge.ridl", "package veh.hmi.cluster\nimport veh.hmi.Level\ninterface Gauge { signal g : Level @[100ms..1s] }\n");
    let (lock, code, stderr) = migrate(&root);
    assert_eq!(code, 1, "lost number refuses: {stderr}");
    assert!(stderr.contains("RIDL-412"), "{stderr}");
    let restored = format!("{lock}cluster.Speed 7 retired\n");
    std::fs::write(root.join("interfaces.lock"), &restored).unwrap();
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);
    assert_eq!(code, 1, "invalid bound refuses: {stderr}");
    assert!(stderr.contains("RIDL-410"), "{stderr}");
    std::fs::write(
        root.join("interfaces.lock"),
        restored.replace("next 3", "next 8"),
    )
    .unwrap();
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);
    assert_eq!(code, 0, "restored number publishes: {stderr}");
}

/// A remaining subpackage keeps the unit of a removed legacy root present.
#[test]
fn a_removed_legacy_root_with_a_remaining_subpackage_refuses_even_under_reset() {
    let dir = TempDir::new("gate-legacy-root-removed");
    let root = legacy_per_package_baseline(
        &dir,
        SESSION,
        "next 8\nSession 7\n",
        &[("veh.hmi.ir.json", "\"number\": 1", "\"number\": 7")],
    );
    std::fs::remove_file(root.join("hmi.ridl")).unwrap();
    dir.write(
        "cluster/level.ridl",
        "package veh.hmi.cluster\ntype Level: integer [0..9]\n",
    );
    dir.write(
        "cluster/speed.ridl",
        "package veh.hmi.cluster\ninterface Speed { signal v : Level @[100ms..1s] }\n",
    );
    std::fs::remove_file(root.join("cluster/interfaces.lock")).unwrap();
    dir.write(
        "interfaces.lock",
        &format!("{LOCK_HEADER}next 3\ncluster.Speed 2\n"),
    );
    let before = baseline_files(&root);
    for reset in [false, true] {
        let mut args = vec!["baseline".as_ref(), root.as_os_str()];
        if reset {
            args.push("--reset-history".as_ref());
        }
        let (code, _, stderr) = ridl(&args);
        assert_eq!(code, 1, "remaining unit refuses (reset={reset}): {stderr}");
        assert!(
            stderr.contains("RIDL-412")
                && stderr.contains("Restore the line `Session 7`")
                && !stderr.contains("Reset drops unit"),
            "{stderr}"
        );
        assert_eq!(before, baseline_files(&root));
    }
}

/// A legacy root snapshot holds the inline `service Zone` under number 7,
/// which the unit's new numbering (`Session` 1, `cluster.Speed` 2,
/// `service:veh.hmi.Zone` 3) does not reach. The refusal (RIDL-412) names the shape
/// by its lock key, `service:veh.hmi.Zone`.
#[test]
fn a_lost_inline_service_number_of_a_legacy_snapshot_keeps_its_service_key() {
    let dir = TempDir::new("gate-migration-service-key");
    let root = legacy_per_package_baseline(
        &dir,
        &format!("{SESSION}service Zone {{ signal z : Level @[100ms..1s] }}\n"),
        "next 3\nSession 1\nservice:veh.hmi.Zone 2\n",
        &[
            ("veh.hmi.ir.json", "\"number\": 3", "\"number\": 7"),
            ("veh.hmi.cluster.ir.json", "\"number\": 2", "\"number\": 1"),
        ],
    );

    let (lock, code, stderr) = migrate(&root);
    assert!(
        lock.contains("Session 1\n")
            && lock.contains("cluster.Speed 2\n")
            && lock.contains("service:veh.hmi.Zone 3\n"),
        "the unit's numbering:\n{lock}"
    );
    assert_eq!(
        code, 1,
        "the number 7 of `service:veh.hmi.Zone` is lost:\n{stderr}"
    );
    assert!(
        stderr.contains("`service:veh.hmi.Zone` holds interface number"),
        "stderr:\n{stderr}"
    );
    assert!(
        stderr.contains("Restore the line `service:veh.hmi.Zone 7`"),
        "stderr:\n{stderr}"
    );
}

/// The published snapshots record unit `veh.hmi`, where `cluster.Speed`
/// holds number 2. The fresh workspace promotes `veh.hmi.cluster` to a unit
/// of its own, where `Speed` is numbered 2 again, while unit `veh.hmi` now
/// holds only `Session` 1. A snapshot that records its unit is compared in
/// that unit, not in the unit of the fresh package of the same name, so
/// number 2 is lost from `veh.hmi` and the gate refuses (RIDL-412).
/// `hmi/interfaces.lock` is written by hand without the `cluster.Speed`
/// line, so that `ridl lock` does not stop on that line as an orphan entry
/// (RIDL-409) and the baseline gate is what sees number 2 lost.
#[test]
fn a_package_moved_to_another_unit_is_compared_in_the_unit_the_baseline_recorded() {
    let dir = TempDir::new("gate-unit-moved");
    dir.write("ridl.toml", "[workspace]\nmembers = [\"hmi\"]\n");
    dir.write(
        "hmi/ridl.toml",
        "[package]\nname = \"veh.hmi\"\nversion = \"1.0.0\"\n",
    );
    dir.write("hmi/hmi.ridl", SESSION);
    dir.write(
        "hmi/cluster/speed.ridl",
        "package veh.hmi.cluster\nimport veh.hmi.Level\ninterface Speed { signal v : Level @[100ms..1s] }\n",
    );
    let root = dir.path().to_path_buf();
    let (code, _, stderr) = ridl(&["lock".as_ref(), root.as_os_str()]);
    assert_eq!(code, 0, "the unit's lock is allocated: {stderr}");
    let lock = std::fs::read_to_string(root.join("hmi/interfaces.lock")).expect("the unit's lock");
    assert!(
        lock.contains("Session 1\n") && lock.contains("cluster.Speed 2\n"),
        "the unit's numbering:\n{lock}"
    );
    publish(&root);
    let published = std::fs::read_to_string(root.join(".ridl/baseline/veh.hmi.cluster.ir.json"))
        .expect("the published subpackage snapshot");
    assert!(
        published.contains("\"unit\": \"veh.hmi\"") && published.contains("\"number\": 2"),
        "the snapshot records unit `veh.hmi` and number 2:\n{published}"
    );

    std::fs::remove_dir_all(root.join("hmi/cluster")).expect("remove the subpackage");
    dir.write(
        "ridl.toml",
        "[workspace]\nmembers = [\"hmi\", \"cluster\"]\n",
    );
    dir.write(
        "hmi/interfaces.lock",
        &format!("{LOCK_HEADER}next 3\nSession 1\n"),
    );
    dir.write(
        "cluster/ridl.toml",
        "[package]\nname = \"veh.hmi.cluster\"\nversion = \"1.0.0\"\n",
    );
    dir.write(
        "cluster/speed.ridl",
        "package veh.hmi.cluster\ntype Rate: integer [0..9]\ninterface Alpha { signal a : Rate @[100ms..1s] }\ninterface Speed { signal v : Rate @[100ms..1s] }\n",
    );
    let (code, _, stderr) = ridl(&["lock".as_ref(), root.as_os_str()]);
    assert_eq!(code, 0, "the new unit's lock is allocated: {stderr}");
    let lock =
        std::fs::read_to_string(root.join("cluster/interfaces.lock")).expect("the new unit's lock");
    assert!(
        lock.contains("Alpha 1\n") && lock.contains("Speed 2\n"),
        "the new unit's numbering:\n{lock}"
    );

    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);
    assert_eq!(code, 1, "number 2 is lost from unit `veh.hmi`:\n{stderr}");
    assert!(
        stderr.contains("RIDL-412") && stderr.contains("in unit `veh.hmi`"),
        "stderr:\n{stderr}"
    );
    assert!(
        stderr.contains("`cluster.Speed` holds interface number 2"),
        "the lost shape and number are named:\n{stderr}"
    );
}

/// Only the subpackage snapshot is legacy (no `unit`, `Speed` under the
/// per-package number 1); the root snapshot already records unit `veh.hmi`.
/// Each snapshot is read in its own unit — the recorded one for the root,
/// the fresh package's for the subpackage — so the migration publishes and
/// the republished subpackage snapshot records `veh.hmi`.
#[test]
fn a_migration_of_a_mixed_baseline_reads_each_snapshot_in_its_own_unit() {
    let dir = TempDir::new("gate-migration-mixed");
    let root = legacy_per_package_baseline(
        &dir,
        SESSION,
        "next 2\nSession 1\n",
        &[("veh.hmi.cluster.ir.json", "\"number\": 2", "\"number\": 1")],
    );
    let root_snapshot = std::fs::read_to_string(root.join(".ridl/baseline/veh.hmi.ir.json"))
        .expect("the published root snapshot");
    assert!(
        root_snapshot.contains("\"unit\": \"veh.hmi\""),
        "the root snapshot records its unit:\n{root_snapshot}"
    );

    let (lock, code, stderr) = migrate(&root);
    assert!(
        lock.contains("Session 1\n") && lock.contains("cluster.Speed 2\n"),
        "the unit's numbering:\n{lock}"
    );
    assert_eq!(code, 0, "the migration publishes:\n{stderr}");
    assert!(!stderr.contains("RIDL-412"), "stderr:\n{stderr}");
    let text = std::fs::read_to_string(root.join(".ridl/baseline/veh.hmi.cluster.ir.json"))
        .expect("the republished snapshot");
    assert!(
        text.contains("\"unit\": \"veh.hmi\"") && text.contains("\"number\": 2"),
        "the snapshot now carries the unit and the unit's number:\n{text}"
    );
}

// --- The published side the gate cannot resolve (driftsys/ridl#339) --------

/// A declared `interface doors` beside an inline-form `service Doors`: the
/// two shapes carry different identity names, `doors` and `veh.cluster.Doors`.
/// The service retires `doorClosed` at ordinal 2; the interface holds
/// no tombstone at all.
const INTERFACE_AND_TOMBSTONED_SERVICE: &str = "package veh.cluster
type DoorState: integer [0..1]
interface doors {
  event locked: DoorState @[100ms..1s]
}
service Doors {
  event doorOpened: DoorState @[100ms..1s]
  reserved doorClosed
  event doorLocked: DoorState @[100ms..1s]
}
";

/// `INTERFACE_AND_TOMBSTONED_SERVICE` with `doorClosed` declared live
/// again in the service, at the end.
const INTERFACE_AND_TOMBSTONED_SERVICE_REDECLARED: &str = "package veh.cluster
type DoorState: integer [0..1]
interface doors {
  event locked: DoorState @[100ms..1s]
}
service Doors {
  event doorOpened: DoorState @[100ms..1s]
  event doorLocked: DoorState @[100ms..1s]
  event doorClosed: DoorState @[100ms..1s]
}
";

/// `TOMBSTONED_REMOVAL`'s interface renamed to `Status`, with `doorClosed`
/// declared live again at the end. The lock keeps the number under the new
/// key (`ridl lock --rename`), so `ridl_diff` matches the two shapes and
/// emits `ReservedNameRedeclared` on a path carrying the new name — one the
/// published IR does not hold.
const RENAMED_INTERFACE_TOMBSTONE_REDECLARED: &str = "package veh.cluster
type DoorState: integer [0..1]
interface Status {
  event doorOpened: DoorState @[100ms..1s]
  event doorLocked: DoorState @[100ms..1s]
  event doorClosed: DoorState @[100ms..1s]
}
";

/// The mirror of `INTERFACE_AND_TOMBSTONED_SERVICE`: the declared
/// `interface doors` holds the tombstone, at ordinal 2, and the inline-form
/// `service Doors` beside it holds no tombstone at all.
const TOMBSTONED_INTERFACE_BESIDE_SERVICE: &str = "package veh.cluster
type DoorState: integer [0..1]
interface doors {
  event doorOpened: DoorState @[100ms..1s]
  reserved doorClosed
  event doorLocked: DoorState @[100ms..1s]
}
service Doors {
  event locked: DoorState @[100ms..1s]
}
";

/// `TOMBSTONED_INTERFACE_BESIDE_SERVICE` with `doorClosed`
/// declared live again in the interface, at the end.
const TOMBSTONED_INTERFACE_BESIDE_SERVICE_REDECLARED: &str = "package veh.cluster
type DoorState: integer [0..1]
interface doors {
  event doorOpened: DoorState @[100ms..1s]
  event doorLocked: DoorState @[100ms..1s]
  event doorClosed: DoorState @[100ms..1s]
}
service Doors {
  event locked: DoorState @[100ms..1s]
}
";

/// `TOMBSTONED_REMOVAL` behind a named-form service: the service carries no
/// body of its own, only a reference to `VehicleStatus`.
const TOMBSTONED_REMOVAL_BEHIND_A_NAMED_SERVICE: &str = "package veh.cluster
type DoorState: integer [0..1]
interface VehicleStatus {
  event doorOpened: DoorState @[100ms..1s]
  reserved doorClosed
  event doorLocked: DoorState @[100ms..1s]
}
service Status : VehicleStatus
";

/// `TOMBSTONED_REMOVAL_BEHIND_A_NAMED_SERVICE` with the interface renamed to
/// `status` and `doorClosed` declared live again at the end. The test gives
/// the published service the historical identity `status`. After
/// `ridl lock --rename`, the change's path names that named-form service,
/// which has no shape of its own in the published IR.
const RENAMED_TO_ITS_SERVICE_NAME_TOMBSTONE_REDECLARED: &str = "package veh.cluster
type DoorState: integer [0..1]
interface status {
  event doorOpened: DoorState @[100ms..1s]
  event doorLocked: DoorState @[100ms..1s]
  event doorClosed: DoorState @[100ms..1s]
}
service Status : status
";

/// Two published snapshots declaring one package are refused, exit 2, and
/// both are left as they are (driftsys/ridl#339 case 1). `ridl_diff`
/// compares against the one that sorts last while the gate's own lookup read
/// the one that sorts first, so a copy that already lacked `doorClosed` let a
/// bare removal publish — and the publication deleted the copy.
#[test]
fn two_published_snapshots_for_one_package_are_refused_and_left_as_they_are() {
    let dir = TempDir::new("gate-duplicate-package");
    let root = package_workspace(&dir, THREE);
    publish(&root);

    // A same-package snapshot that already lacks `doorClosed`, published to
    // a separate directory as a first publication and copied in beside the
    // real record under a name that sorts after it.
    dir.write("cluster.ridl", BARE_REMOVAL);
    let elsewhere = dir.path().join("elsewhere");
    let (code, _, stderr) = ridl(&[
        "baseline".as_ref(),
        root.as_os_str(),
        "--out".as_ref(),
        elsewhere.as_os_str(),
    ]);
    assert_eq!(code, 0, "the copy is a first publication: {stderr}");
    let copy = snapshot(&root).with_file_name("zz-copy.ir.json");
    std::fs::copy(elsewhere.join("veh.cluster.ir.json"), &copy).expect("copy the snapshot in");

    let published = std::fs::read(snapshot(&root)).expect("the published snapshot is readable");
    let copied = std::fs::read(&copy).expect("the copy is readable");

    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);

    assert_eq!(
        code, 2,
        "a published side that names one package twice cannot be compared against:\n{stderr}",
    );
    assert!(
        stderr.contains("package `veh.cluster`")
            && stderr.contains("veh.cluster.ir.json")
            && stderr.contains("zz-copy.ir.json"),
        "the message names the package and both files:\n{stderr}",
    );
    assert!(
        !stderr.contains("RIDL-408"),
        "the run stops before the gate, which has nothing sound to compare:\n{stderr}",
    );
    let after = std::fs::read(snapshot(&root)).expect("the published snapshot survives");
    assert_eq!(published, after, "the published record is not rewritten");
    let after = std::fs::read(&copy).expect("the copy survives");
    assert_eq!(copied, after, "the copy is neither rewritten nor deleted");
    let staging = root.join(".ridl").join(".baseline.staging");
    assert!(
        !staging.exists(),
        "an exit-2 refusal removes the staging directory: {}",
        staging.display(),
    );
}

/// An interface `doors` beside an inline-form service `Doors` are two shapes
/// of one package. Redeclaring a name the service retires is
/// `ReservedNameRedeclared` on the service's path, refused unconditionally;
/// the message's ordinal comes from a lookup of the published IR, which must
/// read the shape that holds the tombstone — not the interface
/// (driftsys/ridl#339 case 2).
#[test]
fn a_tombstone_in_a_service_beside_an_interface_still_refuses_the_redeclaration() {
    let dir = TempDir::new("gate-shared-shape-name");
    let root = package_workspace(&dir, INTERFACE_AND_TOMBSTONED_SERVICE);
    let (code, _, stderr) = ridl(&["check".as_ref(), root.as_os_str()]);
    assert_eq!(code, 0, "an interface and a service may coexist: {stderr}");
    publish(&root);
    let before = std::fs::read(snapshot(&root)).expect("the published snapshot is readable");

    dir.write("cluster.ridl", INTERFACE_AND_TOMBSTONED_SERVICE_REDECLARED);
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);

    assert_eq!(
        code, 1,
        "redeclaring a name the service retires is a refusal:\n{stderr}",
    );
    assert_eq!(
        stderr.matches("RIDL-408").count(),
        1,
        "one refusal for the one redeclared name:\n{stderr}",
    );
    assert!(
        stderr.contains("`doorClosed` is declared again in `veh.cluster.Doors`")
            && stderr.contains("keep `reserved doorClosed` at ordinal 2"),
        "the ordinal comes from the service's shape, the one that holds the tombstone:\n\
         {stderr}",
    );
    let after = std::fs::read(snapshot(&root)).expect("the published snapshot survives");
    assert_eq!(before, after, "a refused publication rewrites nothing");
}

/// A snapshot-named entry whose metadata cannot be read — a symlink to a
/// file that is gone — is exit 2, not an absent snapshot (driftsys/ridl#339
/// case 3). Skipping it read the published side as empty, and a bare removal
/// then published as a first publication, replacing the link with a snapshot
/// that had dropped the ordinal record.
#[cfg(unix)]
#[test]
fn a_published_snapshot_that_cannot_be_stated_refuses_the_publication() {
    let dir = TempDir::new("gate-dangling-symlink");
    let root = package_workspace(&dir, THREE);
    publish(&root);

    let path = snapshot(&root);
    std::fs::remove_file(&path).expect("remove the published snapshot");
    let target = PathBuf::from("missing.ir.json");
    std::os::unix::fs::symlink(&target, &path).expect("replace it with a dangling symlink");

    dir.write("cluster.ridl", BARE_REMOVAL);
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);

    assert_eq!(
        code, 2,
        "a snapshot entry that cannot be read is not an absent one:\n{stderr}",
    );
    assert!(
        stderr.contains(&path.display().to_string()),
        "the message names the entry it could not read:\n{stderr}",
    );
    assert!(
        !stderr.contains("cannot read the snapshot directory"),
        "the directory itself was listed; the entry is what failed:\n{stderr}",
    );
    let link = std::fs::symlink_metadata(&path).expect("the entry is still there");
    assert!(
        link.file_type().is_symlink(),
        "the symlink is neither replaced nor removed",
    );
    assert_eq!(
        std::fs::read_link(&path).expect("the symlink is readable"),
        target,
        "the symlink still points where it did",
    );
    let staging = root.join(".ridl").join(".baseline.staging");
    assert!(
        !staging.exists(),
        "an exit-2 refusal removes the staging directory: {}",
        staging.display(),
    );
}

/// A `ReservedNameRedeclared` change whose container the published IR cannot
/// resolve is refused, not published: the refusal is unconditional, because
/// the walk emitted the change from a tombstone it read on the published
/// side. A renamed interface is such a container — the change's path carries
/// the new name — and the earlier rule, which refused only when its own
/// lookup found the tombstone again, published the redeclaration. The message
/// takes the tombstone's ordinal from the change, which the walk filled from
/// the shape it matched by number, so the remedy names the number although a
/// lookup by the new name finds nothing.
#[test]
fn a_redeclaration_in_a_renamed_interface_is_refused_with_the_ordinal_the_diff_matched() {
    let dir = TempDir::new("gate-renamed-container");
    let root = package_workspace(&dir, TOMBSTONED_REMOVAL);
    publish(&root);
    let before = std::fs::read(snapshot(&root)).expect("the published snapshot is readable");

    dir.write("cluster.ridl", RENAMED_INTERFACE_TOMBSTONE_REDECLARED);
    let (code, _, stderr) = ridl(&[
        "lock".as_ref(),
        root.as_os_str(),
        "--rename".as_ref(),
        "VehicleStatus=Status".as_ref(),
    ]);
    assert_eq!(code, 0, "the rename keeps the number: {stderr}");
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);

    assert_eq!(
        code, 1,
        "a redeclared retired name is refused whether or not the lookup resolves its \
         container:\n{stderr}",
    );
    assert_eq!(
        stderr.matches("RIDL-408").count(),
        1,
        "one refusal for the one redeclared name:\n{stderr}",
    );
    assert!(
        stderr.contains("`doorClosed` is declared again in `Status`")
            && stderr.contains("retires that name with `reserved` (ordinal 2)")
            && stderr.contains("keep `reserved doorClosed` at ordinal 2"),
        "the message names the new container and the ordinal the diff carried from the \
         matched old shape, although the new name finds nothing in the baseline:\n{stderr}",
    );
    let after = std::fs::read(snapshot(&root)).expect("the published snapshot survives");
    assert_eq!(before, after, "a refused publication rewrites nothing");
}

/// The declared interface holds the tombstone and the adjacent inline service
/// does not. The lookup must
/// answer from the shape that declares the name whichever of the two it is,
/// so the message carries the tombstone's ordinal here as well.
#[test]
fn a_tombstone_in_an_interface_beside_a_service_still_names_its_ordinal() {
    let dir = TempDir::new("gate-shared-shape-name-interface");
    let root = package_workspace(&dir, TOMBSTONED_INTERFACE_BESIDE_SERVICE);
    publish(&root);
    let before = std::fs::read(snapshot(&root)).expect("the published snapshot is readable");

    dir.write(
        "cluster.ridl",
        TOMBSTONED_INTERFACE_BESIDE_SERVICE_REDECLARED,
    );
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);

    assert_eq!(
        code, 1,
        "redeclaring a name the interface retires is a refusal:\n{stderr}",
    );
    assert_eq!(
        stderr.matches("RIDL-408").count(),
        1,
        "one refusal for the one redeclared name:\n{stderr}",
    );
    assert!(
        stderr.contains("`doorClosed` is declared again in `doors`")
            && stderr.contains("keep `reserved doorClosed` at ordinal 2"),
        "the ordinal comes from the interface's shape, the one that holds the tombstone:\n\
         {stderr}",
    );
    let after = std::fs::read(snapshot(&root)).expect("the published snapshot survives");
    assert_eq!(before, after, "a refused publication rewrites nothing");
}

/// A redeclared retired name is refused whatever the published IR says the
/// container is. The walk emitted the change from a tombstone it read on the
/// published side, so no second lookup can sanction it — and a rule that
/// admitted a container resolving to a named-form service published this
/// case: the interface is renamed to the service's historical identity
/// `status`, so `veh.cluster/status/doorClosed` names a service that has no
/// shape of its own in the published IR.
#[test]
fn a_redeclaration_in_an_interface_renamed_to_its_service_name_is_refused() {
    let dir = TempDir::new("gate-renamed-to-service-name");
    let root = package_workspace(&dir, TOMBSTONED_REMOVAL_BEHIND_A_NAMED_SERVICE);
    publish(&root);
    // Model publication before service declarations became package symbols.
    // Historical snapshots have no current context fingerprint.
    let path = snapshot(&root);
    let mut package: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(package["services"][0]["name"], "veh.cluster.Status");
    package["services"][0]["name"] = "status".into();
    std::fs::write(path, serde_json::to_string_pretty(&package).unwrap()).unwrap();
    std::fs::remove_file(root.join(".ridl/baseline/context.json")).unwrap();
    let before = std::fs::read(snapshot(&root)).expect("the published snapshot is readable");
    let published: serde_json::Value = serde_json::from_slice(&before).unwrap();
    assert_eq!(
        published["services"][0]["name"], "status",
        "the renamed interface must resolve to the published named-form service",
    );

    dir.write(
        "cluster.ridl",
        RENAMED_TO_ITS_SERVICE_NAME_TOMBSTONE_REDECLARED,
    );
    let (code, _, stderr) = ridl(&[
        "lock".as_ref(),
        root.as_os_str(),
        "--rename".as_ref(),
        "VehicleStatus=status".as_ref(),
    ]);
    assert_eq!(code, 0, "the rename keeps the number: {stderr}");
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);

    assert_eq!(
        code, 1,
        "a redeclared retired name is refused whatever the container resolves to:\n{stderr}",
    );
    assert_eq!(
        stderr.matches("RIDL-408").count(),
        1,
        "one refusal for the one redeclared name:\n{stderr}",
    );
    assert!(
        stderr.contains("`doorClosed` is declared again in `status`"),
        "the message names the new container:\n{stderr}",
    );
    let after = std::fs::read(snapshot(&root)).expect("the published snapshot survives");
    assert_eq!(before, after, "a refused publication rewrites nothing");
}

/// A symlink to a readable snapshot is that snapshot: the metadata read
/// follows the link, so the gate compares against the file it names and
/// refuses an untombstoned removal through it, exactly as through the file
/// itself.
#[cfg(unix)]
#[test]
fn a_symlink_to_a_readable_snapshot_is_read_as_that_snapshot() {
    let dir = TempDir::new("gate-readable-symlink");
    let root = package_workspace(&dir, THREE);
    publish(&root);

    let path = snapshot(&root);
    let elsewhere = root.join(".ridl").join("elsewhere");
    std::fs::create_dir_all(&elsewhere).expect("create the directory the link points into");
    let real = elsewhere.join("veh.cluster.ir.json");
    std::fs::rename(&path, &real).expect("move the published snapshot out of the directory");
    let target = PathBuf::from("../elsewhere/veh.cluster.ir.json");
    std::os::unix::fs::symlink(&target, &path).expect("link to it from the published directory");
    let before = std::fs::read(&real).expect("the snapshot behind the link is readable");

    dir.write("cluster.ridl", BARE_REMOVAL);
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);

    assert_eq!(
        code, 1,
        "the removal is refused against the snapshot the link names:\n{stderr}",
    );
    assert!(
        stderr.contains("RIDL-408") && stderr.contains("`doorClosed` is gone from the source"),
        "the gate read the snapshot through the link:\n{stderr}",
    );
    assert!(
        std::fs::symlink_metadata(&path)
            .expect("the entry is still there")
            .file_type()
            .is_symlink()
            && std::fs::read_link(&path).expect("the symlink is readable") == target,
        "the link is left as it is",
    );
    let after = std::fs::read(&real).expect("the snapshot behind the link survives");
    assert_eq!(before, after, "a refused publication rewrites nothing");
}

// --- A package or a whole unit gone from the fresh set ---------------------

/// Two units in one workspace, each with one interface, locked and published.
/// Returns the workspace root.
fn two_unit_workspace(dir: &TempDir) -> PathBuf {
    dir.write(
        "ridl.toml",
        "[workspace]\nmembers = [\"hmi\", \"cluster\"]\n",
    );
    dir.write(
        "hmi/ridl.toml",
        "[package]\nname = \"veh.hmi\"\nversion = \"1.0.0\"\n",
    );
    dir.write("hmi/hmi.ridl", SESSION);
    dir.write(
        "cluster/ridl.toml",
        "[package]\nname = \"veh.cluster\"\nversion = \"1.0.0\"\n",
    );
    dir.write("cluster/cluster.ridl", THREE);
    // A second interface in the root package and one in a subpackage, so that
    // the gone unit holds several shapes in several packages.
    dir.write(
        "cluster/extra.ridl",
        "package veh.cluster\ninterface Extra { signal e : DoorState @[100ms..1s] }\n",
    );
    dir.write(
        "cluster/sub/speed.ridl",
        "package veh.cluster.sub\nimport veh.cluster.DoorState\ninterface Speed { signal v : DoorState @[100ms..1s] }\n",
    );
    let root = dir.path().to_path_buf();
    let (code, _, stderr) = ridl(&["lock".as_ref(), root.as_os_str()]);
    assert_eq!(code, 0, "the fixture's locks are allocated: {stderr}");
    publish(&root);
    root
}

/// Every file of `.ridl/baseline/` with its bytes, in name order.
fn baseline_files(root: &Path) -> Vec<(std::ffi::OsString, Vec<u8>)> {
    let mut files: Vec<_> = std::fs::read_dir(root.join(".ridl/baseline"))
        .expect("the baseline directory is readable")
        .map(|entry| {
            let path = entry.expect("a directory entry").path();
            (
                path.file_name().expect("a file name").to_os_string(),
                std::fs::read(&path).expect("the snapshot is readable"),
            )
        })
        .collect();
    files.sort();
    files
}

/// A current baseline keeps its context and all published bytes when a unit
/// removal is refused, and directs an intentional removal to history reset.
#[test]
fn a_current_baseline_refuses_a_gone_unit_and_names_history_reset() {
    let dir = TempDir::new("gate-current-unit-gone");
    let root = two_unit_workspace(&dir);
    assert!(root.join(".ridl/baseline/context.json").is_file());
    let before = baseline_files(&root);

    std::fs::remove_dir_all(root.join("cluster")).expect("remove the unit");
    dir.write("ridl.toml", "[workspace]\nmembers = [\"hmi\"]\n");
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);

    assert_eq!(code, 1, "the lost unit is refused:\n{stderr}");
    assert!(stderr.contains("RIDL-412"), "stderr:\n{stderr}");
    assert_eq!(before, baseline_files(&root), "refusal preserves all bytes");
    assert!(
        stderr.contains("ridl baseline CURRENT_SOURCE --reset-history --out BASELINE")
            && stderr.contains("claims no earlier compatibility for the whole baseline")
            && !stderr.contains("delete the snapshots"),
        "the message names history reset rather than snapshot deletion:\n{stderr}"
    );
}

/// Resetting a current baseline after intentional unit removal must publish
/// the remaining unit and preserve the complete prior baseline.
#[test]
fn resetting_a_current_baseline_publishes_after_a_unit_is_removed() {
    let dir = TempDir::new("gate-current-unit-reset");
    let root = two_unit_workspace(&dir);
    let baseline = root.join(".ridl/baseline");
    assert!(baseline.join("context.json").is_file());
    let before = baseline_files(&root);

    std::fs::remove_dir_all(root.join("cluster")).expect("remove the unit");
    dir.write("ridl.toml", "[workspace]\nmembers = [\"hmi\"]\n");
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);
    assert_eq!(code, 1, "the lost unit is first refused:\n{stderr}");
    assert!(stderr.contains("RIDL-412"), "stderr:\n{stderr}");
    assert_eq!(before, baseline_files(&root), "refusal preserves all bytes");

    let (code, _, stderr) = ridl(&[
        "baseline".as_ref(),
        root.as_os_str(),
        "--reset-history".as_ref(),
        "--out".as_ref(),
        baseline.as_os_str(),
    ]);
    assert_eq!(code, 0, "reset publishes the remaining unit:\n{stderr}");
    assert!(!stderr.contains("RIDL-412"), "stderr:\n{stderr}");
    let notes: Vec<_> = stderr
        .lines()
        .filter(|line| line.starts_with("note:") && line.contains("drops unit"))
        .collect();
    assert_eq!(notes.len(), 1, "one note for the dropped unit:\n{stderr}");
    for text in [
        "unit `veh.cluster`",
        "`VehicleStatus` (number 2)",
        "`Extra` (number 1)",
        "`sub.Speed` (number 3)",
        "prior baseline is preserved",
        "no earlier compatibility is claimed for the whole baseline",
    ] {
        assert!(notes[0].contains(text), "the note names {text}:\n{stderr}");
    }

    let backup = root.join(".ridl/baseline.previous.1");
    let mut preserved: Vec<_> = std::fs::read_dir(&backup)
        .expect("reset preserves the prior baseline")
        .map(|entry| {
            let entry = entry.expect("a preserved directory entry");
            (
                entry.file_name(),
                std::fs::read(entry.path()).expect("preserved bytes"),
            )
        })
        .collect();
    preserved.sort();
    assert_eq!(
        before, preserved,
        "reset preserves every prior file and byte"
    );
    assert!(baseline.join("context.json").is_file());
    assert!(baseline.join("veh.hmi.ir.json").is_file());
    assert!(
        baseline_files(&root).iter().all(|(name, _)| {
            let name = name.to_string_lossy();
            !name.starts_with("veh.cluster") || !name.ends_with(".ir.json")
        }),
        "the new baseline holds no snapshot from the removed unit"
    );
}

/// Reset must not bypass RIDL-412 for a number lost in a unit that remains.
#[test]
fn reset_still_refuses_a_number_lost_in_a_remaining_unit() {
    let dir = TempDir::new("gate-reset-dropped-number");
    let root = package_workspace(&dir, THREE_AND_LIGHTS);
    publish(&root);
    let before = baseline_files(&root);
    dir.write(
        "interfaces.lock",
        &format!("{LOCK_HEADER}{LOCK_WITHOUT_LIGHTS}"),
    );
    let (code, _, stderr) = ridl(&["lock".as_ref(), root.as_os_str()]);
    assert_eq!(code, 0, "allocate the replacement number: {stderr}");

    let (code, _, stderr) = ridl(&[
        "baseline".as_ref(),
        root.as_os_str(),
        "--reset-history".as_ref(),
    ]);
    assert_eq!(code, 1, "reset refuses the lost number:\n{stderr}");
    assert!(
        stderr.contains("RIDL-412") && stderr.contains("`Lights` holds interface number 1"),
        "{stderr}"
    );
    assert!(
        !stderr.contains("note:"),
        "a refused reset prints no note: {stderr}"
    );
    assert_eq!(
        before,
        baseline_files(&root),
        "refusal preserves every byte"
    );
}

/// Reset must not bypass RIDL-412 for a package lost from a remaining unit.
#[test]
fn reset_still_refuses_a_package_removed_from_a_remaining_unit() {
    let dir = TempDir::new("gate-reset-package-gone");
    dir.write(
        "ridl.toml",
        "[package]\nname = \"veh.hmi\"\nversion = \"1.0.0\"\n",
    );
    dir.write("hmi.ridl", SESSION);
    dir.write("cluster/speed.ridl", "package veh.hmi.cluster\nimport veh.hmi.Level\ninterface Speed { signal v : Level @[100ms..1s] }\n");
    let root = dir.path().to_path_buf();
    let (code, _, stderr) = ridl(&["lock".as_ref(), root.as_os_str()]);
    assert_eq!(code, 0, "allocate the fixture's numbers: {stderr}");
    publish(&root);
    let before = baseline_files(&root);
    std::fs::remove_dir_all(root.join("cluster")).expect("remove the package");
    dir.write(
        "interfaces.lock",
        &format!("{LOCK_HEADER}next 3\nSession 1\n"),
    );

    let (code, _, stderr) = ridl(&[
        "baseline".as_ref(),
        root.as_os_str(),
        "--reset-history".as_ref(),
    ]);
    assert_eq!(code, 1, "reset refuses the lost package:\n{stderr}");
    assert!(
        stderr.contains("RIDL-412") && stderr.contains("`cluster.Speed` holds interface number 2"),
        "{stderr}"
    );
    assert!(
        !stderr.contains("note:"),
        "a refused reset prints no note: {stderr}"
    );
    assert_eq!(
        before,
        baseline_files(&root),
        "refusal preserves every byte"
    );
}

/// A gone unit must not bypass RIDL-411 or produce a note if reset is refused.
#[test]
fn reset_with_a_gone_unit_still_refuses_a_provisional_number_without_a_note() {
    let dir = TempDir::new("gate-reset-gone-and-provisional");
    let root = two_unit_workspace(&dir);
    let before = baseline_files(&root);
    std::fs::remove_dir_all(root.join("cluster")).expect("remove the unit");
    dir.write("ridl.toml", "[workspace]\nmembers = [\"hmi\"]\n");
    dir.write(
        "hmi/hmi.ridl",
        &format!("{SESSION}\ninterface Extra {{ signal e : Level @[100ms..1s] }}\n"),
    );

    let (code, _, stderr) = ridl(&[
        "baseline".as_ref(),
        root.as_os_str(),
        "--reset-history".as_ref(),
    ]);
    assert_eq!(code, 1, "reset refuses the provisional number:\n{stderr}");
    assert!(stderr.contains("RIDL-411"), "{stderr}");
    assert!(
        !stderr.contains("RIDL-412"),
        "the gone unit is skipped: {stderr}"
    );
    assert!(
        !stderr.contains("note:"),
        "a refused reset prints no note: {stderr}"
    );
    assert_eq!(
        before,
        baseline_files(&root),
        "refusal preserves every byte"
    );
}

/// Removing a whole unit from the workspace, with its lock, loses every
/// number the baseline holds for it. One refusal lists the lost keys and
/// numbers and names the deliberate override.
#[test]
fn a_whole_unit_gone_from_the_fresh_set_is_refused() {
    let dir = TempDir::new("gate-unit-gone");
    let root = two_unit_workspace(&dir);
    let before = baseline_files(&root);

    std::fs::remove_dir_all(root.join("cluster")).expect("remove the unit");
    dir.write("ridl.toml", "[workspace]\nmembers = [\"hmi\"]\n");
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);

    assert_eq!(code, 1, "the lost unit is refused:\n{stderr}");
    assert_eq!(
        stderr.matches("RIDL-412").count(),
        1,
        "one refusal for the gone unit:\n{stderr}",
    );
    assert!(
        stderr.contains("`VehicleStatus` (number 2)")
            && stderr.contains("`Extra` (number 1)")
            && stderr.contains("`sub.Speed` (number 3)")
            && stderr.contains("in unit `veh.cluster`"),
        "the message names every shape, in every package, and the unit:\n{stderr}",
    );
    assert!(
        stderr.contains(&format!(
            "BASELINE set to `{}`",
            root.join(".ridl/baseline").display()
        )),
        "the message names the deliberate override:\n{stderr}",
    );
    assert!(
        !stderr.contains("Restore the line"),
        "the unit's lock is gone with it, so no line is offered to restore:\n{stderr}",
    );
    for key in [
        "`VehicleStatus` (number 2)",
        "`Extra` (number 1)",
        "`sub.Speed` (number 3)",
        "--reset-history",
    ] {
        assert_eq!(
            stderr.matches(key).count(),
            1,
            "each key and the override appear once: {stderr}"
        );
    }
    assert_eq!(
        before,
        baseline_files(&root),
        "a refused publication rewrites nothing"
    );
}

#[test]
fn two_units_removed_together_have_separate_refusals() {
    let dir = TempDir::new("gate-two-units-gone");
    let root = two_unit_workspace(&dir);
    dir.write(
        "spare/ridl.toml",
        "[package]\nname = \"veh.spare\"\nversion = \"1.0.0\"\n",
    );
    dir.write(
        "spare/spare.typl",
        "package veh.spare\ntype Count: integer [0..9]\n",
    );
    dir.write(
        "ridl.toml",
        "[workspace]\nmembers = [\"hmi\", \"cluster\", \"spare\"]\n",
    );
    publish(&root);
    let before = baseline_files(&root);

    for unit in ["cluster", "hmi"] {
        std::fs::remove_dir_all(root.join(unit)).expect("remove the unit");
    }
    dir.write("ridl.toml", "[workspace]\nmembers = [\"spare\"]\n");
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);

    assert_eq!(code, 1, "both lost units are refused:\n{stderr}");
    let refusals: Vec<_> = stderr
        .lines()
        .filter(|line| line.contains("RIDL-412"))
        .collect();
    assert_eq!(refusals.len(), 2, "one refusal per lost unit:\n{stderr}");
    let cluster = refusals
        .iter()
        .find(|line| line.contains("in unit `veh.cluster`"))
        .expect("a refusal for veh.cluster");
    assert!(
        cluster.contains("`Extra` (number 1)")
            && cluster.contains("`VehicleStatus` (number 2)")
            && cluster.contains("`sub.Speed` (number 3)")
            && !cluster.contains("`Session`")
            && !cluster.contains("`veh.hmi`"),
        "the cluster refusal contains only its own keys:\n{cluster}"
    );
    let hmi = refusals
        .iter()
        .find(|line| line.contains("in unit `veh.hmi`"))
        .expect("a refusal for veh.hmi");
    assert!(
        hmi.contains("`Session` (number 1)")
            && !hmi.contains("`Extra`")
            && !hmi.contains("`VehicleStatus`")
            && !hmi.contains("`sub.Speed`")
            && !hmi.contains("`veh.cluster`"),
        "the hmi refusal contains only its own keys:\n{hmi}"
    );
    assert_eq!(
        before,
        baseline_files(&root),
        "refusal preserves the baseline"
    );
}

/// Reset reports every removed unit separately, without mixing their keys.
#[test]
fn resetting_after_two_units_are_removed_prints_separate_notes() {
    let dir = TempDir::new("gate-two-units-reset");
    let root = two_unit_workspace(&dir);
    dir.write(
        "spare/ridl.toml",
        "[package]\nname = \"veh.spare\"\nversion = \"1.0.0\"\n",
    );
    dir.write(
        "spare/spare.typl",
        "package veh.spare\ntype Count: integer [0..9]\n",
    );
    dir.write(
        "ridl.toml",
        "[workspace]\nmembers = [\"hmi\", \"cluster\", \"spare\"]\n",
    );
    publish(&root);

    for unit in ["cluster", "hmi"] {
        std::fs::remove_dir_all(root.join(unit)).expect("remove the unit");
    }
    dir.write("ridl.toml", "[workspace]\nmembers = [\"spare\"]\n");
    let (code, _, stderr) = ridl(&[
        "baseline".as_ref(),
        root.as_os_str(),
        "--reset-history".as_ref(),
    ]);

    assert_eq!(code, 0, "reset publishes the remaining unit:\n{stderr}");
    let notes: Vec<_> = stderr
        .lines()
        .filter(|line| line.starts_with("note:") && line.contains("drops unit"))
        .collect();
    assert_eq!(notes.len(), 2, "one note per dropped unit:\n{stderr}");
    let cluster = notes
        .iter()
        .find(|line| line.contains("unit `veh.cluster`"))
        .expect("a note for veh.cluster");
    assert!(
        cluster.contains("`Extra` (number 1)")
            && cluster.contains("`VehicleStatus` (number 2)")
            && cluster.contains("`sub.Speed` (number 3)")
            && !cluster.contains("`Session`")
            && !cluster.contains("`veh.hmi`"),
        "the cluster note contains only its own keys and numbers:\n{cluster}"
    );
    let hmi = notes
        .iter()
        .find(|line| line.contains("unit `veh.hmi`"))
        .expect("a note for veh.hmi");
    assert!(
        hmi.contains("`Session` (number 1)")
            && !hmi.contains("`Extra`")
            && !hmi.contains("`VehicleStatus`")
            && !hmi.contains("`sub.Speed`")
            && !hmi.contains("`veh.cluster`"),
        "the hmi note contains only its own keys and numbers:\n{hmi}"
    );
}

#[test]
fn a_gone_unit_message_names_the_custom_baseline_directory() {
    let dir = TempDir::new("gate-unit-custom-out");
    let root = two_unit_workspace(&dir);
    let out = root.join("published-baseline");
    let (code, _, stderr) = ridl(&[
        "baseline".as_ref(),
        root.as_os_str(),
        "--out".as_ref(),
        out.as_os_str(),
    ]);
    assert_eq!(code, 0, "publish to the custom directory: {stderr}");
    std::fs::remove_dir_all(root.join("cluster")).expect("remove the unit");
    dir.write("ridl.toml", "[workspace]\nmembers = [\"hmi\"]\n");
    let (code, _, stderr) = ridl(&[
        "baseline".as_ref(),
        root.as_os_str(),
        "--out".as_ref(),
        out.as_os_str(),
    ]);
    assert_eq!(code, 1, "the gone unit is refused: {stderr}");
    assert!(
        stderr.contains("--reset-history --out BASELINE")
            && stderr.contains(&format!("BASELINE set to `{}`", out.display())),
        "the override names the publication directory: {stderr}",
    );
}

#[test]
fn a_gone_unit_with_a_published_provisional_number_is_not_refused() {
    let dir = TempDir::new("gate-unit-published-provisional");
    let root = two_unit_workspace(&dir);
    let baseline = root.join(".ridl/baseline");
    std::fs::remove_file(baseline.join("context.json")).expect("make a legacy baseline");
    for name in ["veh.cluster.ir.json", "veh.cluster.sub.ir.json"] {
        let path = baseline.join(name);
        let mut package = ridl_ir::v2::load_ir_json(&path).expect("read the snapshot");
        for interface in &mut package.interfaces {
            interface.provisional = true;
        }
        std::fs::write(path, serde_json::to_string_pretty(&package).unwrap()).unwrap();
    }
    std::fs::remove_dir_all(root.join("cluster")).expect("remove the unit");
    dir.write("ridl.toml", "[workspace]\nmembers = [\"hmi\"]\n");
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);
    assert_eq!(
        code, 0,
        "provisional published numbers have no identity: {stderr}"
    );
    assert!(!stderr.contains("RIDL-412"), "stderr: {stderr}");
}

#[test]
fn a_gone_unit_with_mixed_published_numbers_refuses_only_the_allocated_number() {
    let dir = TempDir::new("gate-unit-mixed-provisional");
    let root = mixed_published_numbers(&dir);
    let before = baseline_files(&root);
    std::fs::remove_dir_all(root.join("cluster")).expect("remove the unit");
    dir.write("ridl.toml", "[workspace]\nmembers = [\"hmi\"]\n");

    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);
    assert_eq!(code, 1, "the allocated number is lost:\n{stderr}");
    assert_eq!(stderr.matches("RIDL-412").count(), 1, "stderr: {stderr}");
    assert!(
        stderr.contains("in unit `veh.cluster`: `VehicleStatus` (number 2)")
            && !stderr.contains("`Extra`")
            && !stderr.contains("RIDL-411"),
        "only the allocated published number is refused:\n{stderr}"
    );
    assert_eq!(
        before,
        baseline_files(&root),
        "refusal preserves the baseline"
    );
}

#[test]
fn a_remaining_unit_with_mixed_published_numbers_refuses_only_the_allocated_number() {
    let dir = TempDir::new("gate-remaining-unit-mixed-provisional");
    let root = mixed_published_numbers(&dir);
    let before = baseline_files(&root);
    dir.write(
        "cluster/cluster.ridl",
        "package veh.cluster\ntype DoorState: integer [0..1]\n",
    );
    dir.write("cluster/interfaces.lock", &format!("{LOCK_HEADER}next 3\n"));

    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);
    assert_eq!(code, 1, "the allocated number is lost:\n{stderr}");
    assert_eq!(stderr.matches("RIDL-412").count(), 1, "stderr: {stderr}");
    assert!(
        stderr.contains("`VehicleStatus` holds interface number 2")
            && stderr.contains("in unit `veh.cluster`")
            && !stderr.contains("`Extra`")
            && !stderr.contains("RIDL-411"),
        "only the allocated published number is refused:\n{stderr}"
    );
    assert_eq!(
        before,
        baseline_files(&root),
        "refusal preserves the baseline"
    );
}

/// A legacy baseline with one provisional and one allocated number in a unit.
fn mixed_published_numbers(dir: &TempDir) -> PathBuf {
    dir.write(
        "ridl.toml",
        "[workspace]\nmembers = [\"hmi\", \"cluster\"]\n",
    );
    dir.write(
        "hmi/ridl.toml",
        "[package]\nname = \"veh.hmi\"\nversion = \"1.0.0\"\n",
    );
    dir.write("hmi/hmi.ridl", SESSION);
    dir.write("cluster/ridl.toml", MANIFEST);
    dir.write(
        "cluster/cluster.ridl",
        &format!("{THREE}\ninterface Extra {{ signal e : DoorState @[100ms..1s] }}\n"),
    );
    let root = dir.path().to_path_buf();
    let (code, _, stderr) = ridl(&["lock".as_ref(), root.as_os_str()]);
    assert_eq!(code, 0, "allocate the fixture's numbers: {stderr}");
    publish(&root);
    let baseline = root.join(".ridl/baseline");
    std::fs::remove_file(baseline.join("context.json")).expect("make a legacy baseline");
    let path = baseline.join("veh.cluster.ir.json");
    let mut package = ridl_ir::v2::load_ir_json(&path).expect("read the snapshot");
    package
        .interfaces
        .iter_mut()
        .find(|interface| interface.name == "Extra")
        .expect("the provisional interface")
        .provisional = true;
    std::fs::write(path, serde_json::to_string_pretty(&package).unwrap()).unwrap();
    root
}

#[test]
fn a_renamed_locked_one_package_unit_is_refused() {
    let dir = TempDir::new("gate-single-unit-renamed");
    let root = package_workspace(&dir, THREE);
    publish(&root);
    let before = baseline_files(&root);
    dir.write("ridl.toml", RENAMED_MANIFEST);
    dir.write("cluster.ridl", RENAMED_THREE);
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);
    assert_eq!(code, 1, "the renamed unit is refused: {stderr}");
    assert!(
        stderr.contains("RIDL-412") && stderr.contains("unit `veh.cluster`"),
        "stderr: {stderr}"
    );
    assert_eq!(
        before,
        baseline_files(&root),
        "refusal preserves the baseline"
    );
}

/// Renaming a locked unit — a changed manifest name and package — leaves the
/// old name's numbers without a record in the fresh set, so the gate refuses
/// it (the accidental case the refusal exists for).
#[test]
fn a_renamed_unit_is_refused_as_a_unit_gone() {
    let dir = TempDir::new("gate-unit-renamed");
    let root = two_unit_workspace(&dir);
    let before = baseline_files(&root);

    dir.write(
        "cluster/ridl.toml",
        "[package]\nname = \"veh.dash\"\nversion = \"1.0.0\"\n",
    );
    dir.write(
        "cluster/cluster.ridl",
        &THREE.replace("veh.cluster", "veh.dash"),
    );
    dir.write(
        "cluster/extra.ridl",
        "package veh.dash\ninterface Extra { signal e : DoorState @[100ms..1s] }\n",
    );
    dir.write(
        "cluster/sub/speed.ridl",
        "package veh.dash.sub\nimport veh.dash.DoorState\ninterface Speed { signal v : DoorState @[100ms..1s] }\n",
    );
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);

    assert_eq!(code, 1, "the renamed unit is refused:\n{stderr}");
    assert!(
        stderr.contains("RIDL-412")
            && stderr.contains("`VehicleStatus` (number 2)")
            && stderr.contains("`Extra` (number 1)")
            && stderr.contains("`sub.Speed` (number 3)")
            && stderr.contains("--reset-history")
            && !stderr.contains("Restore the line"),
        "stderr:\n{stderr}",
    );
    assert_eq!(
        before,
        baseline_files(&root),
        "a refused publication rewrites nothing"
    );
}

/// Deleting snapshots works only on a baseline without `context.json`.
/// It is not the documented procedure for intentional unit removal.
#[test]
fn deleting_the_snapshots_of_a_gone_unit_lets_the_publication_through() {
    let dir = TempDir::new("gate-unit-gone-override");
    let root = two_unit_workspace(&dir);
    // The manual snapshot mutation models a baseline without context evidence.
    std::fs::remove_file(root.join(".ridl/baseline/context.json")).expect("make a legacy baseline");

    std::fs::remove_dir_all(root.join("cluster")).expect("remove the unit");
    dir.write("ridl.toml", "[workspace]\nmembers = [\"hmi\"]\n");
    std::fs::remove_file(snapshot(&root)).expect("delete the unit's snapshot");
    std::fs::remove_file(root.join(".ridl/baseline/veh.cluster.sub.ir.json"))
        .expect("delete the unit's subpackage snapshot");
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);

    assert_eq!(code, 0, "the override publishes:\n{stderr}");
    assert!(!stderr.contains("RIDL-412"), "stderr:\n{stderr}");
}

/// A package deleted from a unit that still has other packages, without
/// retiring its numbers, is refused too.
#[test]
fn a_package_gone_from_a_unit_that_remains_is_refused() {
    let dir = TempDir::new("gate-package-gone");
    dir.write(
        "ridl.toml",
        "[package]\nname = \"veh.hmi\"\nversion = \"1.0.0\"\n",
    );
    dir.write("hmi.ridl", SESSION);
    dir.write(
        "cluster/speed.ridl",
        "package veh.hmi.cluster\nimport veh.hmi.Level\ninterface Speed { signal v : Level @[100ms..1s] }\n",
    );
    let root = dir.path().to_path_buf();
    let (code, _, stderr) = ridl(&["lock".as_ref(), root.as_os_str()]);
    assert_eq!(code, 0, "the fixture's lock is allocated: {stderr}");
    publish(&root);

    std::fs::remove_dir_all(root.join("cluster")).expect("remove the package");
    dir.write(
        "interfaces.lock",
        &format!("{LOCK_HEADER}next 3\nSession 1\n"),
    );
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);

    assert_eq!(code, 1, "the lost package is refused:\n{stderr}");
    assert!(
        stderr.contains("RIDL-412") && stderr.contains("`cluster.Speed` holds interface number 2"),
        "stderr:\n{stderr}",
    );
    assert!(
        stderr.contains("Restore the line `cluster.Speed 2`")
            && !stderr.contains(".ridl/baseline/"),
        "the unit remains, so the plain lost-interface message stands, with no snapshot hint:\n{stderr}",
    );
}

/// The sanctioned removal of a package from a unit that remains: its number
/// is retired in the unit's lock. `ridl_diff` classifies this as a retired
/// interface, not a removal, so the diff's own retire rule is what lets it
/// through; the gate's retired-number check is pinned by the legacy test below.
#[test]
fn the_diffs_retire_rule_lets_a_package_gone_with_its_number_retired_through() {
    let dir = TempDir::new("gate-package-gone-retired");
    dir.write(
        "ridl.toml",
        "[package]\nname = \"veh.hmi\"\nversion = \"1.0.0\"\n",
    );
    dir.write("hmi.ridl", SESSION);
    dir.write(
        "cluster/speed.ridl",
        "package veh.hmi.cluster\nimport veh.hmi.Level\ninterface Speed { signal v : Level @[100ms..1s] }\n",
    );
    let root = dir.path().to_path_buf();
    let (code, _, stderr) = ridl(&["lock".as_ref(), root.as_os_str()]);
    assert_eq!(code, 0, "the fixture's lock is allocated: {stderr}");
    publish(&root);

    std::fs::remove_dir_all(root.join("cluster")).expect("remove the package");
    let (code, _, stderr) = ridl(&[
        "lock".as_ref(),
        root.as_os_str(),
        "--retire".as_ref(),
        "cluster.Speed".as_ref(),
    ]);
    assert_eq!(code, 0, "the retirement is recorded: {stderr}");
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);

    assert_eq!(code, 0, "a retired number publishes:\n{stderr}");
    assert!(!stderr.contains("RIDL-412"), "stderr:\n{stderr}");
}

/// A legacy subpackage snapshot (no `unit`, `Speed` under number 7) loses
/// `Speed`, and the unit's lock retires number 7. The diff reads the legacy
/// snapshot in the unit named after the package, so it finds no retired entry
/// and reports a removal; the gate compares it in the unit of the fresh
/// package of the same name, finds number 7 retired there, and does not refuse.
/// `Gauge` keeps the package in the fresh set; without it the unit-gone path
/// would be the one tested.
#[test]
fn a_legacy_interface_removed_with_its_number_retired_in_the_unit_is_not_refused() {
    let dir = TempDir::new("gate-legacy-retired");
    let root = legacy_per_package_baseline(
        &dir,
        SESSION,
        "next 2\nSession 1\n",
        &[("veh.hmi.cluster.ir.json", "\"number\": 2", "\"number\": 7")],
    );
    std::fs::remove_file(root.join("cluster/speed.ridl")).expect("remove the interface");
    dir.write(
        "cluster/gauge.ridl",
        "package veh.hmi.cluster\nimport veh.hmi.Level\ninterface Gauge { signal g : Level @[100ms..1s] }\n",
    );
    std::fs::remove_file(root.join("cluster/interfaces.lock")).expect("remove the legacy lock");
    dir.write(
        "interfaces.lock",
        &format!("{LOCK_HEADER}next 9\nSession 1\ncluster.Gauge 8\ncluster.Speed 7 retired\n"),
    );
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);

    assert_eq!(code, 0, "a retired number publishes:\n{stderr}");
    assert!(!stderr.contains("RIDL-412"), "stderr:\n{stderr}");
}

/// A legacy subpackage snapshot (no `unit`) whose package is deleted whole is
/// compared in the unit named after the package, which the fresh set does not
/// have, so the gate refuses even though the real unit's lock retires the
/// number. History reset is the documented procedure; deleting snapshots works
/// only on a baseline without `context.json`.
#[test]
fn a_legacy_package_deleted_whole_is_refused_as_a_unit_gone() {
    let dir = TempDir::new("gate-legacy-gone");
    let root = legacy_per_package_baseline(
        &dir,
        SESSION,
        "next 2\nSession 1\n",
        &[("veh.hmi.cluster.ir.json", "\"number\": 2", "\"number\": 7")],
    );
    std::fs::remove_dir_all(root.join("cluster")).expect("remove the package");
    dir.write(
        "interfaces.lock",
        &format!("{LOCK_HEADER}next 8\nSession 1\ncluster.Speed 7 retired\n"),
    );
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);

    assert_eq!(code, 1, "the legacy snapshot is refused:\n{stderr}");
    assert!(
        stderr.contains("RIDL-412")
            && stderr.contains("--reset-history")
            && !stderr.contains("Restore the line"),
        "the unit-gone message stands:\n{stderr}",
    );
}

/// Without a recorded unit, a removed subpackage is treated as a removed unit
/// even when its original unit remains; plain publication still refuses it.
#[test]
fn resetting_a_legacy_package_removed_from_a_remaining_unit_prints_a_unit_note() {
    let dir = TempDir::new("gate-legacy-package-reset");
    let root = legacy_per_package_baseline(
        &dir,
        SESSION,
        "next 2\nSession 1\n",
        &[("veh.hmi.cluster.ir.json", "\"number\": 2", "\"number\": 7")],
    );
    std::fs::remove_dir_all(root.join("cluster")).expect("remove the package");
    dir.write(
        "interfaces.lock",
        &format!("{LOCK_HEADER}next 8\nSession 1\ncluster.Speed 7 retired\n"),
    );
    let before = baseline_files(&root);
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);
    assert_eq!(
        code, 1,
        "plain publication refuses the legacy package:\n{stderr}"
    );
    assert!(stderr.contains("RIDL-412"), "stderr:\n{stderr}");
    assert_eq!(before, baseline_files(&root), "refusal preserves all bytes");

    let (code, _, stderr) = ridl(&[
        "baseline".as_ref(),
        root.as_os_str(),
        "--reset-history".as_ref(),
    ]);
    assert_eq!(
        code, 0,
        "reset treats the legacy package as a removed unit:\n{stderr}"
    );
    assert!(!stderr.contains("RIDL-412"), "stderr:\n{stderr}");
    let notes: Vec<_> = stderr
        .lines()
        .filter(|line| line.starts_with("note:") && line.contains("drops unit"))
        .collect();
    assert_eq!(notes.len(), 1, "one note for the legacy package:\n{stderr}");
    assert!(
        notes[0].contains("Reset drops unit `veh.hmi.cluster`")
            && notes[0].contains("`Speed` (number 7)")
            && !notes[0].contains("`Session`"),
        "the note uses the legacy package as its unit:\n{stderr}"
    );
    assert!(root.join(".ridl/baseline/veh.hmi.ir.json").is_file());
    assert!(!root.join(".ridl/baseline/veh.hmi.cluster.ir.json").exists());
}

/// Deleting snapshots works only on a baseline without `context.json`.
/// It is not the documented procedure for intentional unit removal.
#[test]
fn deleting_the_snapshots_of_a_legacy_gone_package_allows_publication() {
    let dir = TempDir::new("gate-legacy-gone-override");
    let root = legacy_per_package_baseline(
        &dir,
        SESSION,
        "next 2\nSession 1\n",
        &[("veh.hmi.cluster.ir.json", "\"number\": 2", "\"number\": 7")],
    );
    std::fs::remove_dir_all(root.join("cluster")).expect("remove the package");
    dir.write(
        "interfaces.lock",
        &format!("{LOCK_HEADER}next 8\nSession 1\ncluster.Speed 7 retired\n"),
    );
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);
    assert_eq!(code, 1, "the legacy package first refuses: {stderr}");
    assert!(
        stderr.contains("RIDL-412") && stderr.contains("unit `veh.hmi.cluster`"),
        "stderr: {stderr}"
    );

    std::fs::remove_file(root.join(".ridl/baseline/veh.hmi.cluster.ir.json"))
        .expect("delete the gone unit's snapshot");
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);
    assert_eq!(code, 0, "the override publishes: {stderr}");
    assert!(!stderr.contains("RIDL-412"), "stderr: {stderr}");
    assert!(root.join(".ridl/baseline/veh.hmi.ir.json").is_file());
    assert!(!root.join(".ridl/baseline/veh.hmi.cluster.ir.json").exists());
}

#[test]
fn deleting_only_the_service_beside_its_named_interface_refuses_the_inline_number() {
    let dir = TempDir::new("gate-service-marker");
    let root = package_workspace(&dir, INTERFACE_AND_TOMBSTONED_SERVICE);
    publish(&root);
    let before = baseline_files(&root);
    dir.write("cluster.ridl", "package veh.cluster\ntype DoorState: integer [0..1]\ninterface doors { event locked: DoorState @[100ms..1s] }\n");
    dir.write(
        "interfaces.lock",
        &format!("{LOCK_HEADER}next 3\ndoors 1\n"),
    );
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);
    assert_eq!(code, 1, "the inline number is lost: {stderr}");
    assert_eq!(stderr.matches("RIDL-412").count(), 1, "stderr: {stderr}");
    assert!(
        stderr.contains("`service:veh.cluster.Doors` holds interface number 2"),
        "stderr: {stderr}"
    );
    assert!(
        !stderr.contains("`doors` holds interface number 1"),
        "stderr: {stderr}"
    );
    assert_eq!(before, baseline_files(&root));
}

/// `ridl lock` numbers `doors` before `veh.cluster.Doors` in name byte order.
/// Historical equal-name ordering is covered by the semantic numbering tests;
/// current source declarations cannot produce equal shape identities.
#[test]
fn an_interface_is_numbered_before_an_inline_shape_with_a_later_global_name() {
    let dir = TempDir::new("gate-tie-break");
    dir.write("ridl.toml", MANIFEST);
    dir.write("cluster.ridl", INTERFACE_AND_TOMBSTONED_SERVICE);
    let root = dir.path().to_path_buf();
    let (code, stdout, stderr) = ridl(&["lock".as_ref(), root.as_os_str()]);

    assert_eq!(code, 0, "the lock is allocated: {stderr}");
    assert_eq!(
        stdout, "allocated doors 1\nallocated service:veh.cluster.Doors 2\n",
        "the interface takes the lower number",
    );
}

/// Two packages of a legacy baseline each hold number 5, which the unit's new
/// numbering (`Session` 1, `cluster.Speed` 2) does not reach. A refusal is
/// keyed on the package and the number, so the two lost numbers are two
/// refusals (RIDL-412), not one.
#[test]
fn one_number_lost_in_two_packages_draws_two_refusals() {
    let dir = TempDir::new("gate-migration-same-number-twice");
    let root = legacy_per_package_baseline(
        &dir,
        SESSION,
        "next 6\nSession 5\n",
        &[
            ("veh.hmi.ir.json", "\"number\": 1", "\"number\": 5"),
            ("veh.hmi.cluster.ir.json", "\"number\": 2", "\"number\": 5"),
        ],
    );

    let (lock, code, stderr) = migrate(&root);
    assert!(
        lock.contains("Session 1\n") && lock.contains("cluster.Speed 2\n"),
        "the unit's numbering:\n{lock}"
    );
    assert_eq!(code, 1, "both lost numbers are refused:\n{stderr}");
    assert_eq!(
        stderr.matches("RIDL-412").count(),
        2,
        "one refusal per package that lost the number:\n{stderr}",
    );
    assert!(
        stderr.contains("`Session` holds interface number 5")
            && stderr.contains("`cluster.Speed` holds interface number 5"),
        "each refusal names its own interface:\n{stderr}"
    );
}

#[test]
fn malformed_enriched_context_refuses_build_and_publication_without_changes() {
    let dir = TempDir::new("malformed-enriched-context");
    let root = package_workspace(&dir, THREE);
    publish(&root);
    let context = root.join(".ridl/baseline/context.json");
    std::fs::write(&context, "{broken").unwrap();
    let prior = baseline_files(&root);
    for args in [
        vec!["baseline".as_ref(), root.as_os_str()],
        vec![
            "build".as_ref(),
            root.as_os_str(),
            "--emit".as_ref(),
            "catalog".as_ref(),
            "--out-dir".as_ref(),
            dir.path().as_os_str(),
        ],
    ] {
        let (code, _, stderr) = ridl(&args);
        assert_eq!(code, 2, "malformed enriched evidence must refuse: {stderr}");
        assert!(stderr.contains("invalid baseline context"), "{stderr}");
        assert_eq!(baseline_files(&root), prior);
    }
}

#[test]
fn stale_enriched_fingerprints_refuse_publication_without_changes() {
    let dir = TempDir::new("stale-enriched-context");
    let root = package_workspace(&dir, THREE);
    publish(&root);
    let path = snapshot(&root);
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, text.replace("\"number\": 1", "\"number\": 0")).unwrap();
    let prior = baseline_files(&root);
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);
    assert_eq!(code, 2, "stale context must refuse: {stderr}");
    assert!(stderr.contains("fingerprints"), "{stderr}");
    assert_eq!(baseline_files(&root), prior);
}

#[test]
fn a_later_publication_preserves_retained_staging_artifacts() {
    let dir = TempDir::new("retained-publication-staging");
    let root = package_workspace(&dir, THREE);
    publish(&root);
    let retained = root.join(".ridl/.baseline.staging");
    std::fs::create_dir(&retained).unwrap();
    std::fs::write(retained.join("context.json"), "retained recovery context").unwrap();
    std::fs::write(
        retained.join("veh.cluster.ir.json"),
        "retained recovery snapshot",
    )
    .unwrap();
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);
    assert_eq!(code, 0, "retry uses a separately reserved stage: {stderr}");
    assert_eq!(
        std::fs::read(retained.join("context.json")).unwrap(),
        b"retained recovery context"
    );
    assert_eq!(
        std::fs::read(retained.join("veh.cluster.ir.json")).unwrap(),
        b"retained recovery snapshot"
    );
    assert!(
        !root.join(".ridl/.baseline.staging.1").exists(),
        "the retry cleans only its own successfully committed stage"
    );
}

/// Two units, where the second one declares only a type in its root package
/// and its one interface in a subpackage. Locked and published.
fn type_root_unit_workspace(dir: &TempDir) -> PathBuf {
    dir.write(
        "ridl.toml",
        "[workspace]\nmembers = [\"hmi\", \"cluster\"]\n",
    );
    dir.write(
        "hmi/ridl.toml",
        "[package]\nname = \"veh.hmi\"\nversion = \"1.0.0\"\n",
    );
    dir.write("hmi/hmi.ridl", SESSION);
    dir.write(
        "cluster/ridl.toml",
        "[package]\nname = \"veh.cluster\"\nversion = \"1.0.0\"\n",
    );
    dir.write(
        "cluster/types.ridl",
        "package veh.cluster\ntype DoorState: integer [0..1]\n",
    );
    dir.write(
        "cluster/sub/speed.ridl",
        "package veh.cluster.sub\nimport veh.cluster.DoorState\ninterface Speed { signal v : DoorState @[100ms..1s] }\n",
    );
    let root = dir.path().to_path_buf();
    let (code, _, stderr) = ridl(&["lock".as_ref(), root.as_os_str()]);
    assert_eq!(code, 0, "the fixture's locks are allocated: {stderr}");
    publish(&root);
    root
}

/// Removes the `cluster` unit from the workspace.
fn remove_cluster_unit(dir: &TempDir, root: &Path) {
    std::fs::remove_dir_all(root.join("cluster")).expect("remove the unit");
    dir.write("ridl.toml", "[workspace]\nmembers = [\"hmi\"]\n");
}

fn reset_notes(stderr: &str) -> Vec<&str> {
    stderr
        .lines()
        .filter(|line| line.starts_with("note:") && line.contains("drops unit"))
        .collect()
}

/// The note names the unit, not the package of the first lost shape. The
/// unit's root package holds no allocated interface here, so the first lost
/// shape is in `veh.cluster.sub`.
#[test]
fn the_reset_note_names_the_unit_when_its_root_package_holds_no_interface() {
    let dir = TempDir::new("gate-reset-note-unit-name");
    let root = type_root_unit_workspace(&dir);
    remove_cluster_unit(&dir, &root);

    let (code, _, stderr) = ridl(&[
        "baseline".as_ref(),
        root.as_os_str(),
        "--reset-history".as_ref(),
    ]);
    assert_eq!(code, 0, "reset publishes the remaining unit:\n{stderr}");
    let notes = reset_notes(&stderr);
    assert_eq!(notes.len(), 1, "one note for the dropped unit:\n{stderr}");
    assert!(
        notes[0].contains("unit `veh.cluster` ") && notes[0].contains("`sub.Speed` (number 1)"),
        "the note names the unit and the unit-relative key:\n{stderr}"
    );
    assert!(
        !notes[0].contains("veh.cluster.sub"),
        "the note does not name the subpackage:\n{stderr}"
    );
}

/// A removed unit that holds no interface has no number to lose, so a reset
/// prints no note for it.
#[test]
fn resetting_after_a_type_only_unit_is_removed_prints_no_note() {
    let dir = TempDir::new("gate-reset-type-only-unit");
    dir.write(
        "ridl.toml",
        "[workspace]\nmembers = [\"hmi\", \"cluster\"]\n",
    );
    dir.write(
        "hmi/ridl.toml",
        "[package]\nname = \"veh.hmi\"\nversion = \"1.0.0\"\n",
    );
    dir.write("hmi/hmi.ridl", SESSION);
    dir.write(
        "cluster/ridl.toml",
        "[package]\nname = \"veh.cluster\"\nversion = \"1.0.0\"\n",
    );
    dir.write(
        "cluster/types.ridl",
        "package veh.cluster\ntype DoorState: integer [0..1]\n",
    );
    let root = dir.path().to_path_buf();
    let (code, _, stderr) = ridl(&["lock".as_ref(), root.as_os_str()]);
    assert_eq!(code, 0, "the fixture's locks are allocated: {stderr}");
    publish(&root);
    assert!(root.join(".ridl/baseline/veh.cluster.ir.json").is_file());
    remove_cluster_unit(&dir, &root);

    let (code, _, stderr) = ridl(&[
        "baseline".as_ref(),
        root.as_os_str(),
        "--reset-history".as_ref(),
    ]);
    assert_eq!(code, 0, "reset publishes:\n{stderr}");
    assert!(reset_notes(&stderr).is_empty(), "no note:\n{stderr}");
    assert!(!stderr.contains("RIDL-412"), "{stderr}");
}

/// A removed unit whose published numbers are all provisional has no
/// allocated number to lose, so a reset prints no note for it.
#[test]
fn resetting_after_a_provisional_only_unit_is_removed_prints_no_note() {
    let dir = TempDir::new("gate-reset-provisional-only-unit");
    let root = two_unit_workspace(&dir);
    let baseline = root.join(".ridl/baseline");
    std::fs::remove_file(baseline.join("context.json")).expect("make a legacy baseline");
    for name in ["veh.cluster.ir.json", "veh.cluster.sub.ir.json"] {
        let path = baseline.join(name);
        let mut package = ridl_ir::v2::load_ir_json(&path).expect("read the snapshot");
        for interface in &mut package.interfaces {
            interface.provisional = true;
        }
        std::fs::write(path, serde_json::to_string_pretty(&package).unwrap()).unwrap();
    }
    remove_cluster_unit(&dir, &root);

    let (code, _, stderr) = ridl(&[
        "baseline".as_ref(),
        root.as_os_str(),
        "--reset-history".as_ref(),
    ]);
    assert_eq!(code, 0, "reset publishes:\n{stderr}");
    assert!(reset_notes(&stderr).is_empty(), "no note:\n{stderr}");
}

/// Repair skips no publication check: over a workspace that has lost a unit
/// the published snapshots still name, it refuses and changes nothing.
#[test]
fn repair_context_over_a_gone_unit_refuses_and_changes_nothing() {
    let dir = TempDir::new("gate-repair-gone-unit");
    let root = two_unit_workspace(&dir);
    std::fs::remove_file(root.join(".ridl/baseline/context.json")).expect("make a legacy baseline");
    let before = baseline_files(&root);
    remove_cluster_unit(&dir, &root);

    let (code, _, stderr) = ridl(&[
        "baseline".as_ref(),
        root.as_os_str(),
        "--repair-context".as_ref(),
    ]);
    assert_eq!(code, 2, "repair does not publish:\n{stderr}");
    assert!(
        stderr.contains("cannot repair historical baseline: the complete historical local snapshot set does not match"),
        "{stderr}"
    );
    assert!(
        reset_notes(&stderr).is_empty(),
        "repair prints no reset note:\n{stderr}"
    );
    assert_eq!(before, baseline_files(&root), "nothing is changed");
}

/// A baseline that still holds `context.json` is not a legacy baseline, so
/// deleting the snapshots of a gone unit does not lift the refusal: the
/// context names snapshots that are no longer there, and the command exits 2.
#[test]
fn deleting_the_snapshots_of_a_gone_unit_under_a_current_context_exits_2() {
    let dir = TempDir::new("gate-context-with-deleted-snapshots");
    let root = two_unit_workspace(&dir);
    assert!(root.join(".ridl/baseline/context.json").is_file());
    remove_cluster_unit(&dir, &root);
    std::fs::remove_file(snapshot(&root)).expect("delete the unit's snapshot");
    std::fs::remove_file(root.join(".ridl/baseline/veh.cluster.sub.ir.json"))
        .expect("delete the unit's subpackage snapshot");
    let before = baseline_files(&root);

    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);
    assert_eq!(
        code, 2,
        "the context no longer matches the snapshots:\n{stderr}"
    );
    assert!(
        stderr.contains("invalid baseline context: local snapshot fingerprints do not match"),
        "{stderr}"
    );
    assert!(!stderr.contains("RIDL-412"), "{stderr}");
    assert_eq!(before, baseline_files(&root), "nothing is changed");
}

/// A reset that drops a whole unit still refuses a number lost in a unit that
/// remains, and prints no note for the dropped unit.
#[test]
fn reset_with_a_gone_unit_still_refuses_a_number_lost_in_a_remaining_unit() {
    let dir = TempDir::new("gate-reset-gone-and-lost");
    let root = two_unit_workspace(&dir);
    let before = baseline_files(&root);
    remove_cluster_unit(&dir, &root);
    // `Session` (number 1) leaves the remaining unit, and its lock entry goes
    // with it, so the replacement interface takes number 2.
    dir.write(
        "hmi/hmi.ridl",
        "package veh.hmi\ntype Level: integer [0..9]\ninterface Other { signal s : Level @[100ms..1s] }\n",
    );
    dir.write("hmi/interfaces.lock", &format!("{LOCK_HEADER}next 2\n"));
    let (code, _, stderr) = ridl(&["lock".as_ref(), root.as_os_str()]);
    assert_eq!(code, 0, "allocate the replacement number: {stderr}");

    let (code, _, stderr) = ridl(&[
        "baseline".as_ref(),
        root.as_os_str(),
        "--reset-history".as_ref(),
    ]);
    assert_eq!(code, 1, "reset refuses the lost number:\n{stderr}");
    assert!(
        stderr.contains("RIDL-412") && stderr.contains("`Session` holds interface number 1"),
        "{stderr}"
    );
    assert!(
        reset_notes(&stderr).is_empty(),
        "a refused reset prints no note:\n{stderr}"
    );
    assert_eq!(
        before,
        baseline_files(&root),
        "refusal preserves every byte"
    );
}

// --- The instance level: nested members (ADR-0037) --------------------------

/// A widget and a screen with no nested member yet.
const SCREEN_BARE: &str = "package veh.cluster
type DoorState: integer [0..1]
interface Widget {
  event doorOpened: DoorState
}
interface Screen {
  event doorClosed: DoorState
}
";

/// The screen with one named nested member.
const SCREEN_ONE_SLOT: &str = "package veh.cluster
type DoorState: integer [0..1]
interface Widget {
  event doorOpened: DoorState
}
interface Screen {
  event doorClosed: DoorState
  slot0: Widget
}
";

/// The screen with three indexed instances of the widget.
const SCREEN_THREE_SLOTS: &str = "package veh.cluster
type DoorState: integer [0..1]
interface Widget {
  event doorOpened: DoorState
}
interface Screen {
  event doorClosed: DoorState
  slots: [Widget; 3]
}
";

/// The screen with two indexed instances: the count is lowered by one.
const SCREEN_TWO_SLOTS: &str = "package veh.cluster
type DoorState: integer [0..1]
interface Widget {
  event doorOpened: DoorState
}
interface Screen {
  event doorClosed: DoorState
  slots: [Widget; 2]
}
";

/// A nested instance without a lock entry has a provisional number, which
/// publication refuses as it refuses a provisional interface number
/// (RIDL-411), naming the instance's lock key.
#[test]
fn baseline_refuses_a_provisional_instance_number() {
    let dir = TempDir::new("gate-provisional-instance");
    let root = package_workspace(&dir, SCREEN_BARE);
    dir.write("cluster.ridl", SCREEN_ONE_SLOT);

    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);

    assert_eq!(
        code, 1,
        "a provisional instance number is refused:\n{stderr}"
    );
    assert!(
        stderr.contains("error[RIDL-411]"),
        "the refusal carries its code:\n{stderr}",
    );
    assert!(
        stderr.contains("`Screen.slot0` has a provisional interface number"),
        "the message names the instance key:\n{stderr}",
    );
    assert!(
        !root.join(".ridl").join("baseline").exists(),
        "nothing is published",
    );

    let (code, _, stderr) = ridl(&["lock".as_ref(), root.as_os_str()]);
    assert_eq!(code, 0, "the number is recorded: {stderr}");
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);
    assert_eq!(code, 0, "with the number recorded, it publishes:\n{stderr}");
}

/// A published instance number that the fresh snapshot neither carries nor
/// retires is RIDL-412. The lock line of the last index is deleted and the
/// count is lowered, as a hand edit would leave it.
#[test]
fn baseline_refuses_an_instance_number_dropped_without_retirement() {
    let dir = TempDir::new("gate-dropped-instance");
    let root = package_workspace(&dir, SCREEN_THREE_SLOTS);
    publish(&root);

    let lock = std::fs::read_to_string(root.join("interfaces.lock")).expect("read the lock");
    let dropped = lock
        .lines()
        .find(|line| line.starts_with("Screen.slots.2 "))
        .expect("the lock holds the last index")
        .to_string();
    let number = dropped.rsplit(' ').next().expect("a number").to_string();
    let edited: String = lock
        .lines()
        .filter(|line| *line != dropped)
        .map(|line| format!("{line}\n"))
        .collect();
    dir.write("interfaces.lock", &edited);
    dir.write("cluster.ridl", SCREEN_TWO_SLOTS);

    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);

    assert_eq!(code, 1, "a dropped instance number is refused:\n{stderr}");
    assert!(
        stderr.contains("error[RIDL-412]"),
        "the refusal carries its code:\n{stderr}",
    );
    assert!(
        stderr.contains("`Screen.slots.2`") && stderr.contains(&format!("number {number}")),
        "the message names the lost key and its number:\n{stderr}",
    );
}

/// A count lowered with the index retired in the lock publishes: the retired
/// number is the sanction.
#[test]
fn baseline_accepts_a_lowered_instance_count_with_the_index_retired() {
    let dir = TempDir::new("gate-retired-instance");
    let root = package_workspace(&dir, SCREEN_THREE_SLOTS);
    publish(&root);
    dir.write("cluster.ridl", SCREEN_TWO_SLOTS);

    let (code, _, stderr) = ridl(&[
        "lock".as_ref(),
        root.as_os_str(),
        "--retire".as_ref(),
        "Screen.slots.2".as_ref(),
    ]);
    assert_eq!(code, 0, "the lock retires the index: {stderr}");
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);
    assert_eq!(code, 0, "a retired index is not refused:\n{stderr}");
}

/// Reset must not bypass RIDL-412 for an instance number lost in a unit that
/// remains, as it does not for an interface number.
#[test]
fn reset_still_refuses_an_instance_number_lost_in_a_remaining_unit() {
    let dir = TempDir::new("gate-reset-dropped-instance");
    let root = package_workspace(&dir, SCREEN_THREE_SLOTS);
    publish(&root);
    let lock = std::fs::read_to_string(root.join("interfaces.lock")).expect("read the lock");
    let edited: String = lock
        .lines()
        .filter(|line| !line.starts_with("Screen.slots.2 "))
        .map(|line| format!("{line}\n"))
        .collect();
    dir.write("interfaces.lock", &edited);
    dir.write("cluster.ridl", SCREEN_TWO_SLOTS);

    let (code, _, stderr) = ridl(&[
        "baseline".as_ref(),
        root.as_os_str(),
        "--reset-history".as_ref(),
    ]);
    assert_eq!(code, 1, "reset refuses the lost instance number:\n{stderr}");
    assert!(
        stderr.contains("RIDL-412") && stderr.contains("`Screen.slots.2`"),
        "{stderr}"
    );
}

/// A number that `ridl lock --rename` moves from an interface to a nested
/// instance is kept, so publication does not refuse it as lost.
#[test]
fn baseline_accepts_an_interface_number_renamed_to_an_instance() {
    let dir = TempDir::new("gate-renamed-to-instance");
    let root = dir.path().to_path_buf();
    dir.write("ridl.toml", MANIFEST);
    dir.write(
        "cluster.ridl",
        "package veh.cluster
type DoorState: integer [0..1]
interface Legacy {
  event doorOpened: DoorState
}
",
    );
    let (code, _, stderr) = ridl(&["lock".as_ref(), root.as_os_str()]);
    assert_eq!(code, 0, "the fixture's lock is allocated: {stderr}");
    publish(&root);
    dir.write("cluster.ridl", SCREEN_ONE_SLOT);
    let (code, _, stderr) = ridl(&[
        "lock".as_ref(),
        root.as_os_str(),
        "--rename".as_ref(),
        "Legacy=Screen.slot0".as_ref(),
    ]);
    assert_eq!(code, 0, "the rename is recorded: {stderr}");
    let (code, _, stderr) = ridl(&["lock".as_ref(), root.as_os_str()]);
    assert_eq!(code, 0, "the other numbers are allocated: {stderr}");

    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);
    assert_eq!(
        code, 0,
        "a number kept by an instance is not lost:\n{stderr}"
    );
}

/// [`two_unit_workspace`] whose `veh.cluster` unit also holds a `Screen` that
/// nests `Extra`, so the unit's lock holds the instance key `Screen.slot`.
fn two_unit_workspace_with_a_nested_member(dir: &TempDir) -> PathBuf {
    dir.write(
        "cluster/screen.ridl",
        "package veh.cluster\ninterface Screen {\n  slot : Extra\n}\n",
    );
    two_unit_workspace(dir)
}

/// The number `ridl lock` gave the key `key` in the lock at `lock`.
fn locked_number(lock: &Path, key: &str) -> String {
    std::fs::read_to_string(lock)
        .expect("read the lock")
        .lines()
        .find_map(|line| line.strip_prefix(&format!("{key} ")))
        .unwrap_or_else(|| panic!("the lock holds `{key}`"))
        .to_string()
}

/// A gone unit's instance numbers are lost with it: the one RIDL-412 of the
/// unit lists them beside its interface numbers.
#[test]
fn a_gone_unit_lists_its_instance_numbers_in_its_one_refusal() {
    let dir = TempDir::new("gate-gone-unit-instance");
    let root = two_unit_workspace_with_a_nested_member(&dir);
    let number = locked_number(&root.join("cluster/interfaces.lock"), "Screen.slot");

    std::fs::remove_dir_all(root.join("cluster")).expect("remove the unit");
    dir.write("ridl.toml", "[workspace]\nmembers = [\"hmi\"]\n");
    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);

    assert_eq!(code, 1, "the lost unit is refused:\n{stderr}");
    assert_eq!(
        stderr.matches("error[RIDL-412]").count(),
        1,
        "one refusal for the unit:\n{stderr}"
    );
    assert!(
        stderr.contains(&format!("`Screen.slot` (number {number})")),
        "the refusal lists the instance:\n{stderr}"
    );
}

/// A reset that drops a unit names its instance numbers in the unit's note.
#[test]
fn resetting_after_a_unit_with_a_nested_member_is_removed_names_its_instances() {
    let dir = TempDir::new("gate-gone-unit-instance-reset");
    let root = two_unit_workspace_with_a_nested_member(&dir);
    let number = locked_number(&root.join("cluster/interfaces.lock"), "Screen.slot");

    std::fs::remove_dir_all(root.join("cluster")).expect("remove the unit");
    dir.write("ridl.toml", "[workspace]\nmembers = [\"hmi\"]\n");
    let (code, _, stderr) = ridl(&[
        "baseline".as_ref(),
        root.as_os_str(),
        "--reset-history".as_ref(),
    ]);

    assert_eq!(code, 0, "reset publishes the remaining unit:\n{stderr}");
    let notes: Vec<_> = stderr
        .lines()
        .filter(|line| line.starts_with("note:") && line.contains("drops unit"))
        .collect();
    assert_eq!(notes.len(), 1, "one note for the dropped unit:\n{stderr}");
    assert!(
        notes[0].contains(&format!("`Screen.slot` (number {number})")),
        "the note names the instance:\n{stderr}"
    );
}

/// A number that `ridl lock --rename` moves from a nested instance to an
/// interface is kept, so publication does not refuse it as lost.
#[test]
fn baseline_accepts_an_instance_number_renamed_to_an_interface() {
    let dir = TempDir::new("gate-instance-renamed-to-interface");
    let root = package_workspace(&dir, SCREEN_ONE_SLOT);
    publish(&root);
    dir.write(
        "cluster.ridl",
        "package veh.cluster
type DoorState: integer [0..1]
interface Widget {
  event doorOpened: DoorState
}
interface Screen {
  event doorClosed: DoorState
  reserved slot0
}
interface Slot {
  event doorOpened: DoorState
}
",
    );
    let (code, _, stderr) = ridl(&[
        "lock".as_ref(),
        root.as_os_str(),
        "--rename".as_ref(),
        "Screen.slot0=Slot".as_ref(),
    ]);
    assert_eq!(code, 0, "the rename is recorded: {stderr}");

    let (code, _, stderr) = ridl(&["baseline".as_ref(), root.as_os_str()]);
    assert_eq!(
        code, 0,
        "a number kept by an interface is not lost:\n{stderr}"
    );
}

//! `ridl lock` — the one command that writes a unit's `interfaces.lock`
//! (lock design §5) and the workspace's `instances.lock` (rsdl reference §7).
//!
//! Plain `ridl lock` allocates a number to every interface that has none —
//! every declared interface and every service's inline shape whose key has
//! no live entry — and writes each unit's own file, in its manifest
//! directory. It also allocates a number to every instance of the system
//! that has none, in the order of the provisional numbers the checker showed,
//! and writes `instances.lock` beside the root manifest, only when `PATH`
//! resolves to the root and only when it allocates. It is the only form that
//! allocates: a branch never allocates,
//! and the release recipe or the merge queue runs this on `main` (lock
//! design §4). `--rename OLD=NEW` and `--retire NAME` rewrite entries in
//! place and never allocate: one entry for an interface or an instance (an
//! outer interface rename also moves its instance keys, below), and every entry
//! under the component for a component. They are the fix RIDL-409 and
//! RSDL-314 name, so they run with either present. A key of a nested member
//! instance (`Screen.slot0`, `Screen.slots.2`) is numbered like an interface.
//! A rename of an outer interface key carries the live instance keys
//! `outer.member` and `outer.member.index` with it, in the key kind of the
//! new key, when the source declares each new key as an instance of the new
//! outer key. A retire has no declaration of the outer key to read, so it
//! carries none and retires the outer key alone. Any other live key of that
//! spelling that is not a declared shape key refuses the edit with exit 2
//! until it is retired with its own `--retire`: in an earlier command for a
//! rename, because every `--rename` is applied before any `--retire`, and in
//! an earlier command or an earlier flag for a retire. A key with no entry of
//! its own, such as
//! `Screen.slots`, is a prefix: `--rename` moves every index under it, and
//! `--retire` retires every index under it whose declaration is gone.
//! A key with a `/` is an instance (`component/instance`); a key without one
//! is a component when `instances.lock` has an entry under it, else an
//! interface. An interface edit needs `PATH` to resolve to exactly one unit;
//! an instance or component edit needs it to resolve to the root. Any other
//! compile error exits 1 and writes nothing, whichever unit it is in (plan
//! decision PD-6).
//!
//! The command compiles first, through [`ridlc::compile_workspace`] — no
//! network and no `ridl.lock` round trip; a remote unit is read from the
//! cache so the consumer's imports resolve, and its packages are then left
//! out, because its `interfaces.lock` is its owner's — and reads each unit's
//! directory and its lock as loaded from a second [`load_workspace`] over
//! the same tree: `ridlc`'s output carries the checked IR and the
//! diagnostics but no package handle, and the two loads read the same files
//! in the same order.
//! One line per change goes to stdout — `allocated Name N`,
//! `renamed Old New N`, `retired Name N` — prefixed with the unit
//! directory relative to `PATH` over more than one unit (plan decision
//! PD-13); diagnostics go to stderr (ADR-0010 decision 2). The exit codes
//! follow ADR-0010 decision 1: 0 when the file is written or there is nothing
//! to change, 1 on a diagnostic error over the source, 2 on a bad flag or a
//! path or I/O failure.
//!
//! `ridl lock merge BASE OURS THEIRS MARKER_SIZE` is the git merge driver for
//! both files (lock design §6): it reads the three sides, runs
//! [`interface_lock::merge`] — a three-way merge over entries matched by
//! number, with no file access — and writes the result to OURS. Exit 0 when
//! the merge is clean, 1 when entries disagree (OURS then holds git conflict
//! markers around only the disagreeing entries and is RIDL-410 for
//! `interfaces.lock`, or RSDL-315 for `instances.lock`, until an author
//! resolves it), 2 when an input cannot be read or does not parse, or
//! renumbering has no number left (OURS is then left as it was).

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use ridl_core::diag::{DiagCode, Diagnostic, Severity, render};
use ridl_core::instance_lock::{self, InstanceKey, InstanceLock};
use ridl_core::interface_lock::{
    self, InterfaceLock, InvalidLockKey, LockKey, LockTable, MergeOutcome, TableKey,
};
use ridl_core::lint::drop_allowed_by_default;
use ridl_core::{RidlDatabase, load_workspace};
use ridl_ir::v2;
use ridl_sem::rsdl::InstanceNumbering;
use rowan::TextRange;

/// One unit of the run: its manifest directory, its lock as loaded — the
/// empty lock when the directory has none — and the checked IR of each of its
/// packages.
struct LockedUnit {
    name: String,
    dir: PathBuf,
    lock: InterfaceLock,
    packages: Vec<v2::Package>,
}

/// Whether no error among `diagnostics` is anything but RIDL-409 or RSDL-314
/// — the errors `--rename` and `--retire` run with, and the condition under
/// which `ridl check` still runs its desk check (lock design §4). True when
/// there is no error at all.
pub(crate) fn only_lock_orphans<'a>(diagnostics: impl IntoIterator<Item = &'a Diagnostic>) -> bool {
    diagnostics.into_iter().all(|diagnostic| {
        diagnostic.severity != Severity::Error
            || diagnostic.code == DiagCode::RIDL_409
            || diagnostic.code == DiagCode::RSDL_314
    })
}

/// One key of a `--rename` or `--retire` flag: an instance (it holds a `/`),
/// or a name that is a component or an interface, decided against the locks.
enum FlagKey {
    Instance(InstanceKey),
    Name(LockKey),
}

/// The `--rename` flag, both sides of one kind.
enum RenameFlag {
    Instances(InstanceKey, InstanceKey),
    Names(LockKey, LockKey),
}

/// Runs `ridl lock`: plain allocation over every unit under `path`, or
/// the `--rename` and `--retire` edits over the one unit there.
pub fn run_lock(path: &Path, renames: &[String], retires: &[String]) -> ExitCode {
    // A flag that does not parse is refused before anything is compiled.
    let renames: Vec<RenameFlag> = match renames.iter().map(|flag| parse_rename(flag)).collect() {
        Ok(renames) => renames,
        Err(message) => return usage_error(&message),
    };
    let retires: Vec<FlagKey> = match retires
        .iter()
        .map(|flag| parse_flag_key("--retire", flag))
        .collect()
    {
        Ok(retires) => retires,
        Err(message) => return usage_error(&message),
    };
    let editing = !renames.is_empty() || !retires.is_empty();

    let mut db = RidlDatabase::default();
    let mut output = match ridlc::compile_workspace(&mut db, path) {
        Ok(output) => output,
        Err(err) => {
            errprintln!("error: {err}");
            return ExitCode::from(2);
        }
    };
    if output.diagnostics.iter().any(ridl_core::is_release_refusal) {
        if let Some(code) = crate::handoff::refusal(&output.diagnostics, &output.sources) {
            return code;
        }
        errprint!("{}", render(&output.diagnostics, &output.sources));
        return ExitCode::from(2);
    }
    // A path inside a workspace member loads the whole workspace, and the
    // command reports on, allocates in and edits that member only (ADR-0024
    // decision 9, as ADR-0026 amends it).
    ridlc::retain_in_report_scope(
        &mut output.diagnostics,
        &output.sources,
        output.report_scope.as_deref(),
        &ridlc::remote_dirs(
            &output.remote_units,
            &ridl_core::Cache::user_default(),
            path,
        ),
    );
    // `ridl lock` applies no `[lints]` levels (ADR-0024 decision 8), so a lint
    // that is `allow` by default is left out of what it renders.
    drop_allowed_by_default(&mut output.diagnostics);
    let has_error = output
        .diagnostics
        .iter()
        .any(|diagnostic| diagnostic.severity == Severity::Error);
    if has_error && !(editing && only_lock_orphans(&output.diagnostics)) {
        errprint!("{}", render(&output.diagnostics, &output.sources));
        return ExitCode::FAILURE;
    }

    // A remote unit's `interfaces.lock` is its owner's: the command neither
    // allocates in it nor writes it, so its packages are left out here.
    let irs: Vec<v2::Package> = output
        .checked
        .into_iter()
        .filter(|checked| !ridlc::is_remote(&checked.ir, &output.remote_units))
        .map(|checked| checked.ir)
        .collect();
    let mut units = match locked_units(path, irs, output.report_scope.as_deref()) {
        Ok(units) => units,
        Err(err) => {
            errprintln!("error: {err}");
            return ExitCode::from(2);
        }
    };

    let instances = InstanceSide {
        numbering: &output.instances,
        dir: &output.instance_lock_dir,
        // Only a path that resolves to the root reads and writes the file.
        at_root: output.report_scope.is_none(),
    };
    let prefixed = units.len() > 1;
    let outcome = if editing {
        edit(path, &mut units, &instances, &renames, &retires)
    } else {
        (|| {
            let mut files = Vec::new();
            let mut lines = Vec::new();
            allocate(path, &mut units, &mut files, &mut lines);
            allocate_instances(path, prefixed, &instances, &mut files, &mut lines)?;
            write_locks(&files)?;
            // A stdout failure exits 2 after the lock files were written.
            for line in lines {
                crate::out::write(&format!("{line}\n"))?;
            }
            Ok(())
        })()
    };
    if let Err(code) = outcome {
        return code;
    }

    // The edits are the fix RIDL-409 and RSDL-314 name, so an edit run does
    // not render the diagnostic it was asked to resolve; everything else — a
    // warning, a lint — renders as `ridl check` renders it.
    let shown: Vec<Diagnostic> = if editing {
        output
            .diagnostics
            .into_iter()
            .filter(|diagnostic| {
                diagnostic.code != DiagCode::RIDL_409 && diagnostic.code != DiagCode::RSDL_314
            })
            .collect()
    } else {
        output.diagnostics
    };
    errprint!("{}", render(&shown, &output.sources));
    ExitCode::SUCCESS
}

/// `OLD=NEW`, both instance keys or both interface-or-component names.
fn parse_rename(flag: &str) -> Result<RenameFlag, String> {
    let Some((old, new)) = flag.split_once('=') else {
        return Err(format!("--rename takes OLD=NEW, got `{flag}`"));
    };
    match (
        parse_flag_key("--rename", old)?,
        parse_flag_key("--rename", new)?,
    ) {
        (FlagKey::Instance(old), FlagKey::Instance(new)) => Ok(RenameFlag::Instances(old, new)),
        (FlagKey::Name(old), FlagKey::Name(new)) => Ok(RenameFlag::Names(old, new)),
        _ => Err(format!(
            "--rename {flag}: a `/` on one side only; name two instances \
             (`component/instance`) or two names"
        )),
    }
}

/// One key as a flag spells it: an instance when it holds a `/`, else an
/// interface name, or `service:` and a dotted name, which may be a component.
fn parse_flag_key(flag: &str, text: &str) -> Result<FlagKey, String> {
    if text.contains('/') {
        text.parse()
            .map(FlagKey::Instance)
            .map_err(|InvalidLockKey(reason)| format!("{flag}: {reason}"))
    } else {
        text.parse()
            .map(FlagKey::Name)
            .map_err(|InvalidLockKey(reason)| format!("{flag}: {reason}"))
    }
}

/// A bad flag: exit 2 with the reason.
fn usage_error(message: &str) -> ExitCode {
    errprintln!("error: {message}");
    ExitCode::from(2)
}

/// Groups the checked packages by unit and pairs each unit with its manifest
/// directory and its lock as loaded. With a `scope` (the member directory a
/// path inside a workspace member names), only the units whose directory is
/// under it are kept.
fn locked_units(
    entry: &Path,
    irs: Vec<v2::Package>,
    scope: Option<&Path>,
) -> std::io::Result<Vec<LockedUnit>> {
    let mut db = RidlDatabase::default();
    let loaded = load_workspace(&mut db, entry, ridlc::running_release())?;
    let handles = loaded.workspace.packages(&db).clone();
    // Units keep the order in which the workspace first lists one of their
    // packages.
    let mut by_unit: Vec<(String, Vec<v2::Package>)> = Vec::new();
    for ir in irs {
        let unit = v2::unit_of(&ir);
        match by_unit.iter_mut().find(|(name, _)| name == unit) {
            Some((_, packages)) => packages.push(ir),
            None => by_unit.push((unit.to_string(), vec![ir])),
        }
    }
    let mut units = Vec::new();
    for (name, packages) in by_unit {
        let Some(manifest_dir) = loaded.units.get(&name) else {
            return Err(std::io::Error::other(format!(
                "no directory is recorded for unit `{name}`"
            )));
        };
        let dir = if manifest_dir.as_os_str().is_empty() {
            PathBuf::from(".")
        } else {
            manifest_dir.clone()
        };
        if scope.is_some_and(|scope| !dir.starts_with(scope)) {
            continue;
        }
        // Every package of a unit carries the unit's one lock.
        let lock = handles
            .iter()
            .find(|handle| packages.iter().any(|ir| ir.name == *handle.name(&db)))
            .and_then(|handle| handle.lock(&db).as_ref().map(|lock| lock.lock.clone()))
            .unwrap_or_default();
        units.push(LockedUnit {
            name,
            dir,
            lock,
            packages,
        });
    }
    Ok(units)
}

/// Plain `ridl lock`: allocates every provisional shape of every package of
/// each unit, in the order of the numbers the checker showed as provisional —
/// order of the key's name from `next` (byte order, an index segment compared
/// as a number) — so the number written is the
/// number the unit was checked with. Collects writes and messages for
/// `run_lock`. A unit with nothing to allocate is not written, so a file that
/// already holds every declaration stays byte for byte as it is.
fn allocate(
    entry: &Path,
    units: &mut [LockedUnit],
    files: &mut Vec<(PathBuf, String)>,
    lines: &mut Vec<String>,
) {
    let prefixed = units.len() > 1;
    for unit in units.iter_mut() {
        let mut provisional: Vec<(u32, LockKey)> = unit
            .packages
            .iter()
            .flat_map(|package| {
                let shapes = package
                    .shapes()
                    .filter(|shape| shape.interface.provisional)
                    .map(|shape| (shape.interface.number, shape_key(package, &shape)));
                let instances = package
                    .instances()
                    .filter(|slot| slot.instance.provisional)
                    .map(|slot| (slot.instance.number, instance_key(package, &slot)));
                shapes.chain(instances)
            })
            .collect();
        if provisional.is_empty() {
            continue;
        }
        provisional.sort();
        let prefix = if prefixed {
            format!("{}: ", relative_dir(entry, &unit.dir))
        } else {
            String::new()
        };
        for (_, key) in provisional {
            let number = unit
                .lock
                .allocate(key.clone())
                .expect("a provisional shape has no live entry: the checker read this lock");
            lines.push(format!("{prefix}allocated {key} {number}"));
        }
        files.push((unit.dir.join(interface_lock::FILE_NAME), unit.lock.render()));
    }
}

/// What the instance lock edits and allocation read: the numbering the
/// checker computed, the directory of the root's `instances.lock`, and
/// whether `PATH` resolved to the root.
struct InstanceSide<'a> {
    numbering: &'a InstanceNumbering,
    dir: &'a Path,
    at_root: bool,
}

impl InstanceSide<'_> {
    fn file(&self) -> PathBuf {
        self.dir.join(instance_lock::FILE_NAME)
    }

    /// The lock as it is on disk: the empty table when there is no file.
    fn load(&self) -> Result<InstanceLock, ExitCode> {
        let fail = |message: String| {
            errprintln!("error: {message}");
            ExitCode::from(2)
        };
        let text = instance_lock::read(self.dir)
            .map_err(|err| fail(format!("cannot read {}: {err}", self.file().display())))?;
        match text {
            None => Ok(InstanceLock::default()),
            Some(text) => instance_lock::parse(&text)
                .map_err(|err| fail(format!("{}: {}", self.file().display(), err.message))),
        }
    }

    /// Whether the system has an instance of `component`.
    fn has_component(&self, component: &str) -> bool {
        self.numbering
            .numbers
            .keys()
            .any(|key| key.component == component)
    }

    /// Whether the system has `key` with no live entry.
    fn is_provisional(&self, key: &InstanceKey) -> bool {
        matches!(self.numbering.numbers.get(key), Some((_, true)))
    }
}

/// Plain `ridl lock`, instance half: gives every provisional instance its
/// number, in ascending order of the provisional number the checker showed, so
/// the number written is the number checked. Collects the root `instances.lock`
/// write and messages for `run_lock` only when it allocates. Output lines are
/// prefixed when the interface lines are (`prefixed`). A path inside a member
/// allocates nothing.
fn allocate_instances(
    entry: &Path,
    prefixed: bool,
    instances: &InstanceSide<'_>,
    files: &mut Vec<(PathBuf, String)>,
    lines: &mut Vec<String>,
) -> Result<(), ExitCode> {
    if !instances.at_root {
        return Ok(());
    }
    let mut provisional: Vec<(i32, &InstanceKey)> = instances
        .numbering
        .numbers
        .iter()
        .filter(|(_, (_, provisional))| *provisional)
        .map(|(key, (number, _))| (*number, key))
        .collect();
    if provisional.is_empty() {
        return Ok(());
    }
    provisional.sort();
    let mut lock = instances.load()?;
    let prefix = if prefixed {
        format!("{}: ", relative_dir(entry, instances.dir))
    } else {
        String::new()
    };
    for (_, key) in provisional {
        let number = lock
            .allocate(key.clone())
            .map_err(|err| usage_error(&format!("{key}: {err}")))?;
        lines.push(format!("{prefix}allocated {key} {number}"));
    }
    files.push((instances.file(), lock.render()));
    Ok(())
}

/// One edit, resolved against the locks.
enum Edit {
    RenameInstance(InstanceKey, InstanceKey),
    RenameComponent(String, String),
    RetireInstance(InstanceKey),
    RetireComponent(String),
    RenameInterface(LockKey, LockKey),
    RetireInterface(LockKey),
}

/// Resolves a name without a `/`: a component when `instance_lock` has an
/// entry under it (`include_retired` counts a retired one), else an interface;
/// both is exit 2 naming both files.
fn resolve_name(
    flag: &str,
    name: &LockKey,
    include_retired: bool,
    units: &[LockedUnit],
    instances: &InstanceSide<'_>,
    instance_lock: &InstanceLock,
) -> Result<Option<String>, ExitCode> {
    let LockKey::Interface(component) = name else {
        return Ok(None);
    };
    if !instance_lock.has_component(component, include_retired) {
        return Ok(None);
    }
    if let Some(unit) = units.iter().find(|unit| unit.lock.live(name).is_some()) {
        return Err(usage_error(&format!(
            "{flag} {name}: `{name}` is both a component in `{}` and an interface in `{}`; \
             edit its instances one by one as `{name}/INSTANCE`",
            instances.file().display(),
            unit.dir.join(interface_lock::FILE_NAME).display()
        )));
    }
    Ok(Some(component.clone()))
}

/// `--rename` and `--retire`. Interface edits need `entry` to resolve to the
/// one unit; instance and component edits need it to resolve to the root.
/// Every edit is validated and applied in memory first, so a refused flag
/// writes nothing; each file is written once, then each change is reported.
fn edit(
    entry: &Path,
    units: &mut [LockedUnit],
    instances: &InstanceSide<'_>,
    renames: &[RenameFlag],
    retires: &[FlagKey],
) -> Result<(), ExitCode> {
    let mut instance_lock = instances.load()?;
    let mut edits = Vec::new();
    for rename in renames {
        edits.push(match rename {
            RenameFlag::Instances(old, new) => Edit::RenameInstance(old.clone(), new.clone()),
            RenameFlag::Names(old, new) => {
                match resolve_name("--rename", old, true, units, instances, &instance_lock)? {
                    Some(old) => match new {
                        LockKey::Interface(new) => Edit::RenameComponent(old, new.clone()),
                        LockKey::Service(_) => {
                            return Err(usage_error(&format!(
                                "--rename {old}={new}: `{new}` is not a component name"
                            )));
                        }
                    },
                    None => Edit::RenameInterface(old.clone(), new.clone()),
                }
            }
        });
    }
    for retire in retires {
        edits.push(match retire {
            FlagKey::Instance(key) => Edit::RetireInstance(key.clone()),
            FlagKey::Name(name) => {
                match resolve_name("--retire", name, false, units, instances, &instance_lock)? {
                    Some(component) => Edit::RetireComponent(component),
                    None => Edit::RetireInterface(name.clone()),
                }
            }
        });
    }
    let touches_instances = edits.iter().any(|edit| {
        matches!(
            edit,
            Edit::RenameInstance(..)
                | Edit::RenameComponent(..)
                | Edit::RetireInstance(_)
                | Edit::RetireComponent(_)
        )
    });
    let touches_interfaces = edits
        .iter()
        .any(|edit| matches!(edit, Edit::RenameInterface(..) | Edit::RetireInterface(_)));
    if touches_instances && !instances.at_root {
        return Err(usage_error(&format!(
            "`{}` belongs to the workspace root: run `ridl lock <root>`",
            instance_lock::FILE_NAME
        )));
    }
    if touches_interfaces && units.len() != 1 {
        return Err(usage_error(&format!(
            "an interface edit changes one unit's `{}`, but `{}` holds {} units; name the unit \
             directory",
            interface_lock::FILE_NAME,
            entry.display(),
            units.len()
        )));
    }

    let mut lines = Vec::new();
    for edit in &edits {
        match edit {
            Edit::RenameInstance(old, new) => {
                if !instances.is_provisional(new) {
                    return Err(usage_error(&format!(
                        "--rename {old}={new}: `{new}` is not an instance without an entry in \
                         the system"
                    )));
                }
                let number = instance_lock
                    .rename(old, new.clone())
                    .map_err(|err| usage_error(&format!("--rename {old}={new}: {err}")))?;
                lines.push(format!("renamed {old} {new} {number}"));
            }
            Edit::RenameComponent(old, new) => {
                for entry in instance_lock
                    .entries
                    .iter()
                    .filter(|entry| !entry.retired && entry.key.component == *old)
                {
                    let target = InstanceKey {
                        component: new.clone(),
                        instance: entry.key.instance.clone(),
                    };
                    if !instances.is_provisional(&target) {
                        return Err(usage_error(&format!(
                            "--rename {old}={new}: `{target}` is not an instance without an \
                             entry in the system"
                        )));
                    }
                }
                let moved = instance_lock
                    .rename_component(old, new)
                    .map_err(|err| usage_error(&format!("--rename {old}={new}: {err}")))?;
                for (before, after, number) in moved {
                    lines.push(format!("renamed {before} {after} {number}"));
                }
            }
            Edit::RetireInstance(key) => {
                if instances.numbering.numbers.contains_key(key) {
                    return Err(usage_error(&format!(
                        "--retire {key}: `{key}` is still an instance of the system; remove it \
                         first, or keep the entry live"
                    )));
                }
                let number = instance_lock
                    .retire(key)
                    .map_err(|err| usage_error(&format!("--retire {key}: {err}")))?;
                lines.push(format!("retired {key} {number}"));
            }
            Edit::RetireComponent(component) => {
                if instances.has_component(component) {
                    return Err(usage_error(&format!(
                        "--retire {component}: `{component}` still has instances in the system; \
                         remove it first, or keep the entries live"
                    )));
                }
                let retired = instance_lock
                    .retire_component(component)
                    .map_err(|err| usage_error(&format!("--retire {component}: {err}")))?;
                for (key, number) in retired {
                    lines.push(format!("retired {key} {number}"));
                }
            }
            Edit::RenameInterface(old, new) => {
                let unit = &mut units[0];
                // The keys under `old` move with it: the instance keys of a
                // renamed outer interface, or every index of a renamed
                // nested member. A key under `old` that is a declared shape
                // key stays where it is. An outer rename carries only the
                // keys whose new key is an instance the source declares in
                // `new`; any other key under `old` refuses the edit.
                let entry = unit.lock.live(old).is_some();
                let carried = keys_under(unit, old, entry);
                if entry {
                    let undeclared: Vec<&LockKey> = carried
                        .iter()
                        .filter(|key| {
                            !is_instance_of(&unit.packages, new, &moved_key(key, old, new))
                        })
                        .collect();
                    if !undeclared.is_empty() {
                        return Err(usage_error(&format!(
                            "--rename {old}={new}: {} under `{old}`, but unit `{}` declares no \
                             nested member of `{new}` with that member name and index; retire \
                             each such key first with its own `--retire`",
                            key_list(&undeclared),
                            unit.name
                        )));
                    }
                }
                let prefix_form = !entry && !carried.is_empty();
                // The new key must be a declaration without an entry — the
                // shape the checker numbered provisionally. A declaration
                // with an entry, or a name nothing declares, is not a rename
                // target. A prefix rename has no entry of its own to move,
                // so only its carried keys are checked below.
                if !prefix_form && !is_provisional(&unit.packages, new) {
                    return Err(usage_error(&format!(
                        "--rename {old}={new}: `{new}` is not a declaration without an entry in \
                         unit `{}`",
                        unit.name
                    )));
                }
                let mut moves = Vec::new();
                if !prefix_form {
                    moves.push((old.clone(), new.clone()));
                }
                for key in carried {
                    let target = moved_key(&key, old, new);
                    if !is_provisional(&unit.packages, &target) {
                        return Err(usage_error(&format!(
                            "--rename {old}={new}: `{target}`, the new key of `{key}`, is not a \
                             declaration without an entry in unit `{}`",
                            unit.name
                        )));
                    }
                    moves.push((key, target));
                }
                for (before, after) in moves {
                    let number = unit
                        .lock
                        .rename(&before, after.clone())
                        .map_err(|err| usage_error(&format!("--rename {old}={new}: {err}")))?;
                    lines.push(format!("renamed {before} {after} {number}"));
                }
            }
            Edit::RetireInterface(key) => {
                let unit = &mut units[0];
                // A key with an entry retires alone, and only when no live
                // instance key is under it; a key with none is a prefix of
                // keys that retire one by one, each one only when its
                // declaration is gone.
                let entry = unit.lock.live(key).is_some();
                let mut targets = Vec::new();
                if entry {
                    if is_declared(&unit.packages, key) {
                        return Err(usage_error(&format!(
                            "--retire {key}: `{key}` is still declared in unit `{}`; remove the \
                             declaration first, or keep the entry live",
                            unit.name
                        )));
                    }
                    // The source no longer declares `key`, so no declaration
                    // shows which keys under it are its instances: every key
                    // under it refuses the edit until it is retired on its own.
                    let under = keys_under(unit, key, true);
                    if !under.is_empty() {
                        return Err(usage_error(&format!(
                            "--retire {key}: {} under `{key}`, and unit `{}` no longer declares \
                             `{key}`, so `ridl lock` cannot check that they are its instances; \
                             retire each such key first with its own `--retire`",
                            key_list(&under.iter().collect::<Vec<_>>()),
                            unit.name
                        )));
                    }
                    targets.push(key.clone());
                } else {
                    let under = keys_under(unit, key, false);
                    if under.is_empty() {
                        // No entry and nothing under it: the lock refuses.
                        targets.push(key.clone());
                    } else {
                        targets.extend(
                            under
                                .into_iter()
                                .filter(|key| !is_declared(&unit.packages, key)),
                        );
                        if targets.is_empty() {
                            return Err(usage_error(&format!(
                                "--retire {key}: every entry under `{key}` is still declared in \
                                 unit `{}`; remove the declarations first, or keep the entries \
                                 live",
                                unit.name
                            )));
                        }
                    }
                }
                for target in targets {
                    let number = unit
                        .lock
                        .retire(&target)
                        .map_err(|err| usage_error(&format!("--retire {key}: {err}")))?;
                    lines.push(format!("retired {target} {number}"));
                }
            }
        }
    }
    let mut files = Vec::new();
    if touches_interfaces {
        files.push((
            units[0].dir.join(interface_lock::FILE_NAME),
            units[0].lock.render(),
        ));
    }
    if touches_instances {
        files.push((instances.file(), instance_lock.render()));
    }
    write_locks(&files)?;
    for line in lines {
        crate::out::write(&format!("{line}\n"))?;
    }
    Ok(())
}

/// A prepared replacement and the bytes needed to undo its rename.
struct PreparedLock {
    path: PathBuf,
    temporary: PathBuf,
    previous: Option<Vec<u8>>,
}

impl Drop for PreparedLock {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.temporary);
    }
}

impl PreparedLock {
    fn new(path: &Path, text: &str) -> std::io::Result<Self> {
        use std::io::Write;
        use std::sync::atomic::{AtomicUsize, Ordering};

        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let previous = match std::fs::read(path) {
            Ok(bytes) => Some(bytes),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => None,
            Err(err) => return Err(err),
        };
        loop {
            let temporary = path.with_extension(format!(
                "lock-tmp-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            let mut file = match std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temporary)
            {
                Ok(file) => file,
                Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(err) => return Err(err),
            };
            let prepared = Self {
                path: path.to_path_buf(),
                temporary,
                previous,
            };
            let written = file.write_all(text.as_bytes());
            drop(file);
            written?;
            return Ok(prepared);
        }
    }

    fn restore(&self) -> std::io::Result<()> {
        use std::io::Write;

        match &self.previous {
            Some(bytes) => {
                let mut file = std::fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&self.temporary)?;
                file.write_all(bytes)?;
                drop(file);
                std::fs::rename(&self.temporary, &self.path)
            }
            None => std::fs::remove_file(&self.path),
        }
    }
}

/// Prepares every replacement before renaming any target. A failed rename
/// triggers best-effort restoration of targets already replaced. A failed
/// restore is reported and the target keeps its new contents. Temporary files
/// are removed on exit.
fn write_locks(files: &[(PathBuf, String)]) -> Result<(), ExitCode> {
    write_locks_with(files, |from, to| std::fs::rename(from, to))
}

fn write_locks_with(
    files: &[(PathBuf, String)],
    mut rename: impl FnMut(&Path, &Path) -> std::io::Result<()>,
) -> Result<(), ExitCode> {
    let fail = |path: &Path, err: std::io::Error| {
        errprintln!("error: cannot write {}: {err}", path.display());
        ExitCode::from(2)
    };
    let mut prepared = Vec::with_capacity(files.len());
    for (path, text) in files {
        prepared.push(PreparedLock::new(path, text).map_err(|err| fail(path, err))?);
    }
    for (index, file) in prepared.iter().enumerate() {
        if let Err(err) = rename(&file.temporary, &file.path) {
            let code = fail(&file.path, err);
            for previous in prepared[..index].iter().rev() {
                if let Err(err) = previous.restore() {
                    fail(&previous.path, err);
                }
            }
            return Err(code);
        }
    }
    Ok(())
}

/// The lock key of one shape of `package`: `service:` and the service's
/// global name for an inline shape, else the interface's name in the catalog
/// of its unit (lock design §3), such as `cluster.Speed` for an interface of
/// a subpackage.
pub(crate) fn shape_key(package: &v2::Package, shape: &v2::InterfaceShape<'_>) -> LockKey {
    if shape.is_inline() {
        LockKey::Service(shape.name.to_string())
    } else {
        LockKey::Interface(package.catalog_name(shape))
    }
}

/// The lock key of one instance of a nested member: the key of its shape, the
/// member name and the index of the indexed form (ADR-0037).
pub(crate) fn instance_key(package: &v2::Package, slot: &v2::InstanceSlot<'_>) -> LockKey {
    let name = package.instance_name(slot);
    if slot.shape.is_inline() {
        LockKey::Service(name)
    } else {
        LockKey::Interface(name)
    }
}

/// Whether a package of the unit declares the shape `key` names.
fn is_declared_shape(packages: &[v2::Package], key: &LockKey) -> bool {
    packages.iter().any(|package| {
        package
            .shapes()
            .any(|shape| shape_key(package, &shape) == *key)
    })
}

/// Whether a package of the unit declares the shape or the nested instance
/// `key` names, with or without an entry.
fn is_declared(packages: &[v2::Package], key: &LockKey) -> bool {
    is_declared_shape(packages, key)
        || packages.iter().any(|package| {
            package
                .instances()
                .any(|slot| instance_key(package, &slot) == *key)
        })
}

/// Whether a package of the unit declares the shape or the nested instance
/// `key` names and it has no entry — the checker gave it a provisional number.
fn is_provisional(packages: &[v2::Package], key: &LockKey) -> bool {
    packages.iter().any(|package| {
        package
            .shapes()
            .any(|shape| shape.interface.provisional && shape_key(package, &shape) == *key)
            || package
                .instances()
                .any(|slot| slot.instance.provisional && instance_key(package, &slot) == *key)
    })
}

/// Whether a package of the unit declares `key` as an instance of a nested
/// member of the shape `outer` names.
fn is_instance_of(packages: &[v2::Package], outer: &LockKey, key: &LockKey) -> bool {
    packages.iter().any(|package| {
        package.instances().any(|slot| {
            shape_key(package, &slot.shape) == *outer && instance_key(package, &slot) == *key
        })
    })
}

/// `keys` for an error message: "the live key `A` is" for one key, "the live
/// keys `A`, `B` are" for more.
fn key_list(keys: &[&LockKey]) -> String {
    let names = keys
        .iter()
        .map(|key| format!("`{key}`"))
        .collect::<Vec<_>>()
        .join(", ");
    if keys.len() == 1 {
        format!("the live key {names} is")
    } else {
        format!("the live keys {names} are")
    }
}

/// The live keys of the unit's lock that are instance keys under `prefix`, of
/// the same kind, in file order. With `outer` true, `prefix` is the key of an
/// outer interface and an instance key is `prefix.member` or
/// `prefix.member.index`, where `member` starts with a lowercase letter (a
/// nested member name does, so an interface key such as `Screen.Legacy` is not
/// an instance key); with `outer` false, `prefix` is `outer.member` and an
/// instance key is `prefix.index`. A key that is a declared shape key is left
/// out: an interface of a package named like the prefix is no instance of it.
fn keys_under(unit: &LockedUnit, prefix: &LockKey, outer: bool) -> Vec<LockKey> {
    unit.lock
        .entries
        .iter()
        .filter(|entry| !entry.retired)
        .map(|entry| &entry.key)
        .filter(|key| match (key, prefix) {
            (LockKey::Interface(name), LockKey::Interface(head))
            | (LockKey::Service(name), LockKey::Service(head)) => name
                .strip_prefix(head.as_str())
                .and_then(|rest| rest.strip_prefix('.'))
                .is_some_and(|rest| {
                    if outer {
                        let mut segments = rest.split('.');
                        let member = segments.next().unwrap_or("");
                        let index = segments.next();
                        // A nested member name starts with a lowercase letter.
                        member.starts_with(|first: char| first.is_ascii_lowercase())
                            && index.is_none_or(interface_lock::is_index)
                            && segments.next().is_none()
                    } else {
                        interface_lock::is_index(rest)
                    }
                }),
            _ => false,
        })
        .filter(|key| !is_declared_shape(&unit.packages, key))
        .cloned()
        .collect()
}

/// `key`, a key under `old` of the kind of `old` ([`keys_under`]), with its
/// leading `old` replaced by `new`, in the kind of `new`: an inline shape
/// renamed to a declared interface moves its instance keys from `service:`
/// keys to interface keys, and the reverse.
fn moved_key(key: &LockKey, old: &LockKey, new: &LockKey) -> LockKey {
    let name_of = |key: &LockKey| match key {
        LockKey::Interface(name) | LockKey::Service(name) => name.clone(),
    };
    let rest = &name_of(key)[name_of(old).len()..];
    match new {
        LockKey::Interface(to) => LockKey::Interface(format!("{to}{rest}")),
        LockKey::Service(to) => LockKey::Service(format!("{to}{rest}")),
    }
}

/// The unit directory relative to `entry`, for the output prefix over a
/// workspace (plan decision PD-13): `.` for `entry` itself, and the directory
/// as the loader recorded it when it is not under `entry`.
fn relative_dir(entry: &Path, dir: &Path) -> String {
    match dir.strip_prefix(entry) {
        Ok(relative) if relative.as_os_str().is_empty() => ".".to_string(),
        Ok(relative) => relative.display().to_string(),
        Err(_) => dir.display().to_string(),
    }
}

/// Runs `ridl lock merge`: the git merge driver over `base`, `ours` and
/// `theirs`, writing the result to `ours`. An empty BASE — what git passes as
/// `%O` when both sides created the file — reads as `next 1` with no entries;
/// an empty OURS or THEIRS is a file that does not parse. The file is an
/// instance lock when the OURS text, else the THEIRS text, holds a line equal
/// to the instance lock header, after the one leading byte order mark is
/// skipped, and an interface lock otherwise.
pub fn run_lock_merge(base: &Path, ours: &Path, theirs: &Path, marker_size: usize) -> ExitCode {
    let texts = (read_text(base), read_text(ours), read_text(theirs));
    let (base_text, ours_text, theirs_text) = match texts {
        (Ok(base), Ok(ours), Ok(theirs)) => (base, ours, theirs),
        (Err(code), _, _) | (_, Err(code), _) | (_, _, Err(code)) => return code,
    };
    // A byte order mark before the header must not turn an instance lock into
    // an interface lock.
    let has_header = |text: &str| {
        interface_lock::strip_byte_order_mark(text)
            .lines()
            .any(|line| line == instance_lock::HEADER)
    };
    if has_header(&ours_text) || has_header(&theirs_text) {
        merge_texts::<InstanceKey>(
            (base, &base_text),
            (ours, &ours_text),
            (theirs, &theirs_text),
            marker_size,
            "RSDL-315",
        )
    } else {
        merge_texts::<LockKey>(
            (base, &base_text),
            (ours, &ours_text),
            (theirs, &theirs_text),
            marker_size,
            "RIDL-410",
        )
    }
}

/// The three-way merge of the three sides as tables of key type `K`, written
/// to OURS. `code` names the diagnostic a file with conflict markers draws.
fn merge_texts<K: TableKey>(
    base: (&Path, &str),
    ours: (&Path, &str),
    theirs: (&Path, &str),
    marker_size: usize,
    code: &str,
) -> ExitCode {
    let sides = (
        parse_side::<K>(base, true),
        parse_side::<K>(ours, false),
        parse_side::<K>(theirs, false),
    );
    let (base_lock, ours_lock, theirs_lock) = match sides {
        (Ok(base), Ok(ours), Ok(theirs)) => (base, ours, theirs),
        (Err(code), _, _) | (_, Err(code), _) | (_, _, Err(code)) => return code,
    };
    let ours_path = ours.0;
    let (text, exit) =
        match interface_lock::merge(&base_lock, &ours_lock, &theirs_lock, marker_size) {
            MergeOutcome::Clean(merged) => (merged.render(), ExitCode::SUCCESS),
            MergeOutcome::Exhausted => {
                errprintln!(
                    "error: {}: {} has no number left to renumber THEIRS entry",
                    ours_path.display(),
                    K::FILE_NAME
                );
                return ExitCode::from(2);
            }
            MergeOutcome::Conflict { text } => {
                errprintln!(
                    "error: {}: the two sides disagree; the disagreeing entries are between git \
                 conflict markers, and the file is malformed ({code}) until they are resolved \
                 by hand",
                    ours_path.display()
                );
                (text, ExitCode::FAILURE)
            }
        };
    if let Err(code) = write_locks(&[(ours_path.to_path_buf(), text)]) {
        return code;
    }
    exit
}

/// The text of one side. A side that cannot be read is exit 2 with the
/// reason.
fn read_text(path: &Path) -> Result<String, ExitCode> {
    std::fs::read_to_string(path).map_err(|err| {
        errprintln!("error: cannot read {}: {err}", path.display());
        ExitCode::from(2)
    })
}

/// One side of the merge, parsed. A side that does not parse is exit 2 with
/// the reason: the driver merges tables, and a side that is not one is an
/// input it cannot answer over.
fn parse_side<K: TableKey>(
    (path, text): (&Path, &str),
    empty_is_default: bool,
) -> Result<LockTable<K>, ExitCode> {
    if empty_is_default && text.trim().is_empty() {
        return Ok(LockTable::default());
    }
    interface_lock::parse_table(text).map_err(|err| {
        errprintln!(
            "error: {}:{}: {}",
            path.display(),
            line_of(text, err.range),
            err.message
        );
        ExitCode::from(2)
    })
}

/// The 1-based line holding the start of `range` in `text`.
fn line_of(text: &str, range: TextRange) -> usize {
    let start = usize::from(range.start()).min(text.len());
    text[..start].matches('\n').count() + 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn second_of_three_rename_failure_restores_only_the_first_target() {
        if let Some(order) = restore_errors(
            "lock::tests::second_of_three_rename_failure_restores_only_the_first_target",
            1,
            &[0],
        ) {
            assert_eq!(
                order,
                [1, 0],
                "report the rename, then restore only target 0"
            );
        }
    }

    #[test]
    fn third_rename_failure_restores_previous_targets_in_reverse_order() {
        if let Some(order) = restore_errors(
            "lock::tests::third_rename_failure_restores_previous_targets_in_reverse_order",
            2,
            &[0, 1],
        ) {
            assert_eq!(order, [2, 1, 0], "never restore the failed target");
        }
    }

    #[test]
    fn a_restore_failure_is_reported_and_other_targets_are_restored() {
        if let Some(order) = restore_errors(
            "lock::tests::a_restore_failure_is_reported_and_other_targets_are_restored",
            2,
            &[1],
        ) {
            assert_eq!(order, [2, 1], "target 0 restores without an error");
        }
    }

    #[test]
    fn three_file_rename_failures_restore_all_replaced_targets() {
        for failed_index in [1, 2] {
            assert_restore_targets(failed_index, &[]);
        }
    }

    /// Runs this test in a child to capture the real stderr writes. Creating
    /// a file at a consumed temporary path makes that target's restore fail;
    /// the resulting diagnostics expose the restore range and order.
    fn restore_errors(
        test_name: &str,
        failed_index: usize,
        blocked: &[usize],
    ) -> Option<Vec<usize>> {
        const CHILD: &str = "RIDL_LOCK_RESTORE_CHILD";
        if std::env::var(CHILD).as_deref() != Ok(test_name) {
            let output = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", test_name, "--nocapture"])
                .env(CHILD, test_name)
                .output()
                .unwrap();
            assert!(output.status.success(), "{output:?}");
            let stderr = String::from_utf8(output.stderr).unwrap();
            assert!(stderr.contains("injected rename failure"), "{stderr}");
            let order = stderr
                .lines()
                .map(|line| {
                    let path = line
                        .strip_prefix("error: cannot write ")
                        .and_then(|line| line.split_once(": "))
                        .expect("each diagnostic names the write path")
                        .0;
                    Path::new(path)
                        .file_stem()
                        .unwrap()
                        .to_str()
                        .unwrap()
                        .parse()
                        .expect("a numbered target")
                })
                .collect();
            return Some(order);
        }

        assert_restore_targets(failed_index, blocked);
        None
    }

    fn assert_restore_targets(failed_index: usize, blocked: &[usize]) {
        let dir = tempfile::tempdir().unwrap();
        let files: Vec<_> = (0..3)
            .map(|index| {
                let path = dir.path().join(format!("{index}.lock"));
                std::fs::write(&path, format!("before {index}\n")).unwrap();
                (path, format!("after {index}\n"))
            })
            .collect();
        let mut temporaries = Vec::new();
        let mut calls = 0;
        let result = write_locks_with(&files, |from, to| {
            let index = calls;
            calls += 1;
            if index == failed_index {
                for &blocked_index in blocked {
                    std::fs::write(&temporaries[blocked_index], "prevent restoration").unwrap();
                }
                return Err(std::io::Error::other("injected rename failure"));
            }
            temporaries.push(from.to_path_buf());
            std::fs::rename(from, to)
        });
        assert_eq!(result, Err(ExitCode::from(2)));
        assert_eq!(calls, failed_index + 1, "stop renaming at the failure");
        for (index, (path, _)) in files.iter().enumerate() {
            let expected = if index < failed_index && blocked.contains(&index) {
                format!("after {index}\n")
            } else {
                format!("before {index}\n")
            };
            assert_eq!(
                std::fs::read_to_string(path).unwrap(),
                expected,
                "target {index}"
            );
        }
        assert_eq!(
            std::fs::read_dir(dir.path()).unwrap().count(),
            3,
            "remove temporary files"
        );
    }

    #[test]
    fn second_lock_rename_failure_restores_previous_bytes() {
        assert_second_rename_failure(Some(b"# keep these bytes\r\nnext 1\r\n"));
    }

    #[test]
    fn second_lock_rename_failure_removes_new_first_target() {
        assert_second_rename_failure(None);
    }

    fn assert_second_rename_failure(before: Option<&[u8]>) {
        let dir = tempfile::tempdir().unwrap();
        let interfaces = dir.path().join("interfaces.lock");
        let instances = dir.path().join("instances.lock");
        if let Some(bytes) = before {
            std::fs::write(&interfaces, bytes).unwrap();
        }
        let instance_before = b"# keep instance bytes\nnext 1\n";
        std::fs::write(&instances, instance_before).unwrap();

        let mut calls = 0;
        let result = write_locks_with(
            &[
                (interfaces.clone(), "next 2\nA 1\n".to_string()),
                (instances.clone(), "next 2\nveh.C/a 1\n".to_string()),
            ],
            |from, to| {
                calls += 1;
                if calls == 2 {
                    return Err(std::io::Error::other("injected second rename failure"));
                }
                std::fs::rename(from, to)
            },
        );
        assert!(result.is_err());
        match before {
            Some(bytes) => assert_eq!(std::fs::read(&interfaces).unwrap(), bytes),
            None => assert!(!interfaces.exists()),
        }
        assert_eq!(std::fs::read(&instances).unwrap(), instance_before);
        assert_eq!(
            std::fs::read_dir(dir.path()).unwrap().count(),
            if before.is_some() { 2 } else { 1 },
            "no temporary file remains"
        );
    }

    #[test]
    fn lock_write_preparation_failure_preserves_targets() {
        let dir = tempfile::tempdir().unwrap();
        let interfaces = dir.path().join("interfaces.lock");
        let instances = dir.path().join("instances.lock");
        let before = b"# keep these bytes\nnext 1\n";
        std::fs::write(&interfaces, before).unwrap();
        std::fs::create_dir(&instances).unwrap();

        let result = write_locks(&[
            (interfaces.clone(), "next 2\nA 1\n".to_string()),
            (instances.clone(), "next 2\nveh.C/a 1\n".to_string()),
        ]);
        assert!(result.is_err());
        assert_eq!(std::fs::read(&interfaces).unwrap(), before);
        assert!(instances.is_dir());
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
    }
}

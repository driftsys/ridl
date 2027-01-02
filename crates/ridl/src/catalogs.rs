//! The histories of compatible hashes per unit and per interface, judged with
//! each baseline's own remote evidence.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use ridl_core::RidlDatabase;
use ridl_core::catalog_history::{
    CatalogHistory, FILE_SUFFIX, HistoryError, INTERFACE_FILE_SUFFIX, InterfaceHistories,
    RULE_MARKER, parse_interfaces, parse_with_marker, render_interfaces,
};
use ridl_diff::{Change, ComparedInterface, Verdict, compare_interfaces};
use ridl_ir::catalog_hash::{CompatibleHashes, catalog_hash, reachable_decls};
use ridl_ir::v2::{Package, unit_of};
use ridlc::baseline_context::RemoteContext;

use crate::{default_baseline_dir, report_diff_side_error};

/// Computes compatible hashes from the build's own compile. Historical scopes
/// never borrow current remote packages, including during canonical hashing.
pub(crate) fn compatible_hashes(
    db: &mut RidlDatabase,
    entry: &Path,
    checked: &[&Package],
    std: &Package,
    names_imports: bool,
    current: &[&Package],
) -> Result<BTreeMap<String, CompatibleHashes>, ExitCode> {
    let published = default_baseline_dir(entry);
    let mut compatible = BTreeMap::new();
    if !holds_history_and_snapshot(&published)? {
        return Ok(compatible);
    }
    let old = ridlc::load_diff_side(db, &published, &[]).map_err(report_diff_side_error)?;
    let old_refs: Vec<_> = old.packages.iter().collect();
    let old_context = ridlc::diff_side_context(&old);
    let old_context: Vec<_> = old_context.iter().collect();
    let new_context: Vec<_> = std::iter::once(std)
        .chain(current.iter().copied())
        .collect();
    let judgment = Judgment::new(&old_refs, checked, &old_context, &new_context);
    let packages: Vec<_> = checked.iter().chain(current).copied().collect();
    let scope = ridlc::catalog_scope(&packages, Some(std));
    let old_remotes = old
        .remote_context
        .as_ref()
        .map_or(&[][..], |context| context.packages.as_slice());
    let published_scope = complete_scope(&old_refs, std, old_remotes);
    let verdicts = ridl_diff::UnitVerdicts::from_refs(&judgment.report, &published_scope, &scope);
    for unit in shaped_units(checked.iter().copied()) {
        if !old.packages.iter().any(|package| unit_of(package) == unit) {
            continue;
        }
        let history = read_history_if_present(&published, unit)?;
        let interface_histories = read_interface_histories(&published, unit)?;
        if history.is_none() && interface_histories.is_none() {
            continue;
        }
        if let Some(side) = judgment.unknown_side(unit, &published_scope, &scope) {
            if side == ridl_diff::ContextSide::New {
                errprintln!(
                    "warning: cannot establish compatibility for unit `{unit}`: the current workspace's remote evidence is missing or unusable; omitting its compatible catalogs. Restore usable current remote evidence before building."
                );
            } else {
                errprintln!(
                    "warning: cannot establish compatibility for unit `{unit}`: historical remote context is missing or unusable; omitting its compatible catalogs. Repair the baseline from the exact historical source and verified pins with `ridl baseline HISTORICAL_SOURCE --repair-context`, or preserve it and start a new history with `ridl baseline CURRENT_SOURCE --reset-history`."
                );
            }
            compatible.insert(unit.to_string(), CompatibleHashes::default());
            continue;
        }
        let current_hash = catalog_hash(unit, &scope);
        let outcome = history.as_ref().map(|history| {
            judgment.carries(
                &verdicts,
                unit,
                history,
                &current_hash,
                &published_scope,
                &scope,
            )
        });
        let compared = match &interface_histories {
            Some(_) => compare_interfaces(unit, &old_refs, &published_scope, &scope),
            None => Vec::new(),
        };
        let interfaces =
            judgment.carried_interfaces(&compared, &interface_histories.unwrap_or_default());
        report_restarts(unit, outcome, &interfaces.restarted);
        let earlier = |history: CatalogHistory, current: &[u8; 32]| -> Vec<[u8; 32]> {
            let hashes = history.hashes.into_iter();
            hashes.filter(|hash| hash != current).collect()
        };
        compatible.insert(
            unit.to_string(),
            CompatibleHashes {
                catalogs: match (history, outcome) {
                    (Some(history), Some(Outcome::Carried)) => earlier(history, &current_hash),
                    _ => Vec::new(),
                },
                interfaces: interfaces
                    .carried
                    .into_iter()
                    .map(|(interface, history)| {
                        (interface.number, earlier(history, &interface.hash))
                    })
                    .collect(),
            },
        );
    }
    if names_imports && !compatible.is_empty() {
        errprintln!(
            "note: the workspace names `[imports]`; a remote unit's catalog is published by its owner, so a unit's list covers the workspace's own packages only"
        );
    }
    Ok(compatible)
}

/// Stages complete canonical chains. Returns whether any published unit has
/// a proved break, including units without an interface. Missing remote evidence
/// for a judged encoding requires explicit repair or reset and refuses normal
/// publication before anything is replaced.
pub(crate) fn write_catalog_histories(
    staging: &Path,
    published: &Path,
    old: &[Package],
    fresh: &[Package],
    current: &RemoteContext,
) -> Result<bool, ExitCode> {
    let std = ridlc::std_ir();
    let old_remote = crate::baseline::read_context(published, old)?;
    let old_remote = old_remote.as_ref().map(|context| context.remote_context());
    let old_remotes = old_remote
        .as_ref()
        .map_or(&[][..], |context| context.packages.as_slice());
    let old_refs: Vec<_> = old.iter().collect();
    let fresh_refs: Vec<_> = fresh.iter().collect();
    let old_context: Vec<_> = std::iter::once(&std).chain(old_remotes.iter()).collect();
    let new_context: Vec<_> = std::iter::once(&std)
        .chain(current.packages.iter())
        .collect();
    let judgment = Judgment::new(&old_refs, &fresh_refs, &old_context, &new_context);
    let scope = complete_scope(&fresh_refs, &std, &current.packages);
    let published_scope = complete_scope(&old_refs, &std, old_remotes);
    let verdicts = ridl_diff::UnitVerdicts::from_refs(&judgment.report, &published_scope, &scope);
    let published_units: std::collections::BTreeSet<_> = old.iter().map(unit_of).collect();
    for unit in &published_units {
        if let Some(side) = judgment.unknown_side(unit, &published_scope, &scope) {
            if side == ridl_diff::ContextSide::New {
                errprintln!(
                    "error: cannot publish unit `{unit}`: the current workspace's remote evidence is missing or unusable; the prior baseline is unchanged. Restore usable current remote evidence before publishing."
                );
                return Err(ExitCode::from(2));
            }
            errprintln!(
                "error: cannot publish unit `{unit}`: historical remote context is missing or unusable; the prior baseline is unchanged. Repair with `ridl baseline HISTORICAL_SOURCE --repair-context --out {}` using exact historical local snapshots and verified remote pins, or start a new history with `ridl baseline CURRENT_SOURCE --reset-history --out {}`.",
                published.display(),
                published.display()
            );
            return Err(ExitCode::from(2));
        }
    }
    let preserve = published_units
        .iter()
        .any(|unit| verdicts.verdict(unit) == Verdict::Breaking);
    for unit in shaped_units(fresh.iter()) {
        let published_before = old.iter().any(|package| unit_of(package) == unit);
        let earlier = if published_before {
            read_history(published, unit)?
        } else {
            CatalogHistory::default()
        };
        let new_hash = catalog_hash(unit, &scope);
        let outcome = published_before.then(|| {
            judgment.carries(
                &verdicts,
                unit,
                &earlier,
                &new_hash,
                &published_scope,
                &scope,
            )
        });
        let mut history = match outcome {
            Some(Outcome::Carried) => earlier,
            _ => CatalogHistory::default(),
        };
        history.push_front(new_hash);
        write_history(staging, unit, &history)?;

        let compared = compare_interfaces(unit, &old_refs, &published_scope, &scope);
        let recorded = if published_before {
            read_interface_histories(published, unit)?
        } else {
            None
        };
        let earlier = match recorded {
            Some(histories) => histories,
            // The unit was not published, and then no interface has an old
            // hash, or its file is missing, as an earlier release leaves it.
            // Then the published snapshot gives the newest entry of each list.
            None => compared
                .iter()
                .filter_map(|interface| {
                    let hashes = vec![interface.old_hash?];
                    Some((interface.number, CatalogHistory { hashes }))
                })
                .collect(),
        };
        let interfaces = judgment.carried_interfaces(&compared, &earlier);
        report_restarts(unit, outcome, &interfaces.restarted);
        let carried = interfaces.carried.into_iter();
        let carried = carried.map(|(interface, history)| (interface.number, history));
        write_interface_histories(staging, unit, &compared, carried.collect())?;
    }
    Ok(preserve)
}

/// Recovery starts a new chain at the current canonical hash. It does not
/// read or certify any earlier catalog-chain metadata.
pub(crate) fn write_fresh_histories(
    staging: &Path,
    fresh: &[Package],
    current: &RemoteContext,
) -> Result<(), ExitCode> {
    let std = ridlc::std_ir();
    let refs: Vec<_> = fresh.iter().collect();
    let scope = complete_scope(&refs, &std, &current.packages);
    for unit in shaped_units(fresh.iter()) {
        let mut history = CatalogHistory::default();
        history.push_front(catalog_hash(unit, &scope));
        write_history(staging, unit, &history)?;
        let interfaces = compare_interfaces(unit, &[], &[], &scope);
        write_interface_histories(staging, unit, &interfaces, InterfaceHistories::new())?;
    }
    Ok(())
}

fn complete_scope<'a>(
    local: &[&'a Package],
    std: &'a Package,
    remotes: &'a [Package],
) -> Vec<&'a Package> {
    let packages: Vec<_> = local.iter().copied().chain(remotes.iter()).collect();
    ridlc::catalog_scope(&packages, Some(std))
}

/// What becomes of the published history of one unit.
#[derive(Clone, Copy)]
enum Outcome {
    /// Its hashes stay compatible with the current catalog.
    Carried,
    /// A breaking change or an unusable entry ends it.
    Restarted,
    /// It restarts although no change is breaking, for this reason. The user
    /// is told, because no breaking verdict announces the restart.
    RestartedWithoutBreak(&'static str),
}

/// What becomes of the published interface histories of one unit.
struct InterfaceOutcomes<'c, 'a> {
    /// Each interface whose published hashes stay compatible with it, with
    /// those hashes.
    carried: Vec<(&'c ComparedInterface<'a>, CatalogHistory)>,
    /// The catalog names of the interfaces whose history restarts although no
    /// breaking change concerns them.
    restarted: Vec<String>,
}

/// Prints at most one note for a unit: a history that restarts without a
/// breaking change, the unit's own or that of an interface.
fn report_restarts(unit: &str, outcome: Option<Outcome>, interfaces: &[String]) {
    let names = interfaces
        .iter()
        .map(|name| format!("`{name}`"))
        .collect::<Vec<_>>()
        .join(", ");
    match outcome {
        Some(Outcome::RestartedWithoutBreak(reason)) if names.is_empty() => {
            errprintln!("note: unit `{unit}`: the history of compatible catalogs restarts{reason}");
        }
        Some(Outcome::RestartedWithoutBreak(reason)) => {
            errprintln!(
                "note: unit `{unit}`: the history of compatible catalogs restarts{reason} The histories of these interfaces restart too: {names}."
            );
        }
        _ if names.is_empty() => {}
        _ => {
            errprintln!(
                "note: unit `{unit}`: the histories of these interfaces restart, although no breaking change concerns them: {names}. A consumer built against an earlier version of one of them is not listed as compatible."
            );
        }
    }
}

struct Judgment {
    report: ridl_diff::DiffReport,
    podbuf_report: ridl_diff::DiffReport,
    /// Context that is missing or cannot be laid out: nothing can be judged.
    issues: Vec<(Change, ridl_diff::ContextSide)>,
    /// Remote structs that became another kind of declaration. Both sides are
    /// present, so each is a proved break and not missing evidence.
    kind_changes: Vec<Change>,
}

impl Judgment {
    fn new(
        old: &[&Package],
        new: &[&Package],
        old_context: &[&Package],
        new_context: &[&Package],
    ) -> Self {
        let (report, issues) = ridl_diff::diff_refs_for_catalog_history(
            old,
            new,
            old_context,
            new_context,
            &ridl_core::manifest::ENCODING_NAMES,
        );
        let mut podbuf_report = report.clone();
        podbuf_report.changes.retain(|change| {
            matches!(
                change.category,
                ridl_diff::Category::PodbufInlineAppend
                    | ridl_diff::Category::PodbufRemoteInlineGrowth
                    | ridl_diff::Category::PodbufWidthChange
                    | ridl_diff::Category::PodbufStrictEnumAppend
            )
        });
        // Every context issue matters because history judges every encoding.
        // These records use only the change path accessors for attribution.
        let mut unknown = Vec::new();
        let mut kind_changes = Vec::new();
        for issue in issues {
            let change = Change {
                old_ordinal: None,
                old_was_tombstone: false,
                pattern_sides: (false, false),
                path: issue.path,
                category: ridl_diff::Category::PodbufRemoteInlineGrowth,
                verdict: Verdict::Breaking,
                before: None,
                after: None,
            };
            if issue.reason == ridl_diff::ContextIssueReason::KindChanged {
                kind_changes.push(change);
            } else {
                unknown.push((change, issue.side));
            }
        }
        Self {
            report,
            podbuf_report,
            issues: unknown,
            kind_changes,
        }
    }

    /// Whether the hashes of `history`, the published history of `unit`, stay
    /// compatible with the catalog whose hash is `current`. The caller first
    /// rules out an unknown side.
    fn carries(
        &self,
        verdicts: &ridl_diff::UnitVerdicts<'_>,
        unit: &str,
        history: &CatalogHistory,
        current: &[u8; 32],
        old: &[&Package],
        new: &[&Package],
    ) -> Outcome {
        let head = history.hashes.first();
        if self.podbuf_break(unit, old, new)
            || self.kind_change(unit, old, new)
            || head != Some(&catalog_hash(unit, old))
        {
            return Outcome::Restarted;
        }
        if head == Some(current) || verdicts.history_verdict(unit) != Verdict::Breaking {
            return Outcome::Carried;
        }
        if verdicts.verdict(unit) == Verdict::Breaking {
            return Outcome::Restarted;
        }
        Outcome::RestartedWithoutBreak(if verdicts.uncertain_contracts(unit) {
            " because a snapshot lacks the resolved names needed to verify a contract clause."
        } else {
            ", although the change is compatible: a later compatible change may not be compatible with the earlier catalogs. A consumer built against an earlier catalog is not listed as compatible."
        })
    }

    /// Judges the published history of each interface on its own: a breaking
    /// change that concerns another interface of the unit only does not end it.
    fn carried_interfaces<'c, 'a>(
        &self,
        interfaces: &'c [ComparedInterface<'a>],
        published: &InterfaceHistories,
    ) -> InterfaceOutcomes<'c, 'a> {
        let mut outcomes = InterfaceOutcomes {
            carried: Vec::new(),
            restarted: Vec::new(),
        };
        for interface in interfaces {
            let history = published.get(&interface.number);
            if let Some(history) = history
                && self.carries_interface(interface, history)
            {
                outcomes.carried.push((interface, history.clone()));
                continue;
            }
            let existed = history.is_some() || interface.old_hash.is_some();
            let broken = interface.verdict(&self.report.changes) == Verdict::Breaking
                || interface.verdict(&self.kind_changes) == Verdict::Breaking;
            if existed && !broken {
                outcomes.restarted.push(interface.name.clone());
            }
        }
        outcomes
    }

    /// Whether the hashes of `history` stay compatible with `interface`. Any
    /// doubt ends the history: a listed hash admits a deployed consumer.
    fn carries_interface(
        &self,
        interface: &ComparedInterface<'_>,
        history: &CatalogHistory,
    ) -> bool {
        // The newest entry has to be the published interface itself. An
        // interface that was not published, or was retired, has no old hash.
        if interface.old_hash.is_none() || history.hashes.first() != interface.old_hash.as_ref() {
            return false;
        }
        // These end the history even when the hash did not move.
        let evidence_missing = self
            .issues
            .iter()
            .any(|(issue, _)| interface.concerned_by(issue));
        if evidence_missing
            || interface.verdict(&self.podbuf_report.changes) == Verdict::Breaking
            || interface.verdict(&self.kind_changes) == Verdict::Breaking
        {
            return false;
        }
        let changes = &self.report.changes;
        interface.old_hash == Some(interface.hash)
            || (interface.history_verdict(changes) != Verdict::Breaking
                && !interface.moved_without_cause(changes))
    }

    fn kind_change(&self, unit: &str, old: &[&Package], new: &[&Package]) -> bool {
        let concerns = Self::attribution(unit, old, new);
        self.kind_changes.iter().any(concerns)
    }

    fn podbuf_break(&self, unit: &str, old: &[&Package], new: &[&Package]) -> bool {
        ridl_diff::UnitVerdicts::from_refs(&self.podbuf_report, old, new).verdict(unit)
            == Verdict::Breaking
    }

    fn unknown_side(
        &self,
        unit: &str,
        old: &[&Package],
        new: &[&Package],
    ) -> Option<ridl_diff::ContextSide> {
        let concerns = Self::attribution(unit, old, new);
        self.issues
            .iter()
            .find_map(|(issue, side)| concerns(issue).then_some(*side))
    }

    /// Whether the path of a context issue lies in a package of `unit`, or in
    /// a declaration that an interface of `unit` reaches on either side.
    fn attribution<'a>(
        unit: &'a str,
        old: &'a [&Package],
        new: &'a [&Package],
    ) -> impl Fn(&Change) -> bool + 'a {
        let reached_old = reachable_decls(unit, old);
        let reached_new = reachable_decls(unit, new);
        move |issue| {
            let package = issue.package();
            let declaration = issue.declaration().map(|name| format!("{package}.{name}"));
            old.iter()
                .chain(new)
                .any(|p| p.name == package && unit_of(p) == unit)
                || declaration.is_some_and(|name| {
                    reached_old.contains_key(&name) || reached_new.contains_key(&name)
                })
        }
    }
}

/// Whether `dir` holds at least one history file and at least one `.ir.json`
/// snapshot, from one listing of `dir`. An entry named like a history file
/// counts whatever it is, so that [`read_history_file`] reports it; a
/// directory entry that cannot be read is an error (exit 2).
fn holds_history_and_snapshot(dir: &Path) -> Result<bool, ExitCode> {
    let is_dir = ridl_core::fs_probe::is_dir(dir).map_err(|err| {
        errprintln!("error: cannot read {}: {err}", dir.display());
        ExitCode::from(2)
    })?;
    if !is_dir {
        return Ok(false);
    }
    let entries = ridlc::diff_side::files_matching_strict(dir, |_| true).map_err(|err| {
        errprintln!("error: cannot read {}: {err}", dir.display());
        ExitCode::from(2)
    })?;
    Ok(entries.iter().any(|path| has_history_name(path))
        && entries
            .iter()
            .any(|path| ridlc::diff_side::is_ir_json(path)))
}

/// Whether `path` is named like a `<unit>.catalogs` or `<unit>.interfaces` file.
fn has_history_name(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.ends_with(FILE_SUFFIX) || name.ends_with(INTERFACE_FILE_SUFFIX))
}

/// The history `published/<unit>.catalogs` holds, or an empty one when the
/// file does not exist.
fn read_history(published: &Path, unit: &str) -> Result<CatalogHistory, ExitCode> {
    Ok(read_history_if_present(published, unit)?.unwrap_or_default())
}

/// The history `published/<unit>.catalogs` holds, or `None` when the file
/// does not exist. A file that cannot be read or parsed is an error (exit 2)
/// that names the file, and the line when the file is malformed.
fn read_history_if_present(
    published: &Path,
    unit: &str,
) -> Result<Option<CatalogHistory>, ExitCode> {
    let path = published.join(format!("{unit}{FILE_SUFFIX}"));
    let Some((mut history, marked)) =
        read_history_file(&path, parse_with_marker, "start the unit's chain again")?
    else {
        return Ok(None);
    };
    if !marked && history.hashes.len() > 1 {
        let dropped = history.hashes.len() - 1;
        let plural = if dropped == 1 { "hash" } else { "hashes" };
        errprintln!(
            "note: unit `{unit}`: dropped {dropped} earlier catalog {plural} of {}: the file has no `{RULE_MARKER}` line, so an earlier release wrote it and may have kept an incompatible catalog",
            path.display()
        );
        history.hashes.truncate(1);
    }
    Ok(Some(history))
}

/// The histories `published/<unit>.interfaces` holds, or `None` when the file
/// does not exist, as in a baseline that an earlier release published. Errors
/// are those of [`read_history_if_present`].
fn read_interface_histories(
    published: &Path,
    unit: &str,
) -> Result<Option<InterfaceHistories>, ExitCode> {
    let path = published.join(format!("{unit}{INTERFACE_FILE_SUFFIX}"));
    let Some((histories, dropped)) = read_history_file(
        &path,
        parse_interfaces,
        "start each list again from the published snapshot",
    )?
    else {
        return Ok(None);
    };
    if dropped > 0 {
        let plural = if dropped == 1 { "hash" } else { "hashes" };
        errprintln!(
            "note: unit `{unit}`: dropped {dropped} earlier interface {plural} of {}: the file has no `{RULE_MARKER}` line",
            path.display()
        );
    }
    Ok(Some(histories))
}

/// Reads and parses the history file at `path`; `None` when it does not exist.
/// `removal` says what removing a malformed file does.
fn read_history_file<T>(
    path: &Path,
    parse: impl FnOnce(&str) -> Result<T, HistoryError>,
    removal: &str,
) -> Result<Option<T>, ExitCode> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(err) => {
            errprintln!("error: cannot read {}: {err}", path.display());
            return Err(ExitCode::from(2));
        }
    };
    parse(&text).map(Some).map_err(|err| {
        errprintln!(
            "error: {}: {err}; repair the file, or remove it to {removal}",
            path.display()
        );
        ExitCode::from(2)
    })
}

/// The units of `packages` that hold at least one interface shape, in name
/// order — the units `ridl build --emit catalog` writes a descriptor for.
fn shaped_units<'a>(
    packages: impl Iterator<Item = &'a Package>,
) -> std::collections::BTreeSet<&'a str> {
    packages
        .filter(|package| package.shapes().next().is_some())
        .map(unit_of)
        .collect()
}

fn write_history(staging: &Path, unit: &str, history: &CatalogHistory) -> Result<(), ExitCode> {
    let path = staging.join(format!("{unit}{FILE_SUFFIX}"));
    write_history_file(path, &history.render())
}

/// Stages `<unit>.interfaces`: for each of `interfaces` its current hash, then
/// the hashes that `carried` holds for its number.
fn write_interface_histories(
    staging: &Path,
    unit: &str,
    interfaces: &[ComparedInterface<'_>],
    mut carried: InterfaceHistories,
) -> Result<(), ExitCode> {
    for interface in interfaces {
        let history = carried.entry(interface.number).or_default();
        history.push_front(interface.hash);
    }
    let path = staging.join(format!("{unit}{INTERFACE_FILE_SUFFIX}"));
    write_history_file(path, &render_interfaces(&carried))
}

fn write_history_file(path: PathBuf, text: &str) -> Result<(), ExitCode> {
    std::fs::write(&path, text).map_err(|err| {
        errprintln!("error: cannot write {}: {err}", path.display());
        ExitCode::from(2)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ridl_ir::v2::{Backing, PrimitiveType, TypeDef, backing, decl};

    /// A directory whose type cannot be read (a symbolic link loop) is an
    /// error, not a directory with no history (driftsys/ridl#1320).
    #[cfg(unix)]
    #[test]
    fn a_directory_whose_type_cannot_be_read_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let link = dir.path().join("loop");
        std::os::unix::fs::symlink("loop", &link).unwrap();
        assert!(holds_history_and_snapshot(&link).is_err());
    }

    #[test]
    fn a_proved_type_only_break_requires_preserving_prior_artifacts() {
        let root = std::env::temp_dir().join(format!(
            "ridl-type-only-preservation-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(root.join("published")).unwrap();
        std::fs::create_dir(root.join("staging")).unwrap();
        std::fs::write(
            root.join("ridl.toml"),
            "[package]\nname = \"types\"\nversion = \"1.0.0\"\n",
        )
        .unwrap();
        let fresh = Package {
            name: "types".to_string(),
            unit: "types".to_string(),
            ..Default::default()
        };
        let mut old = fresh.clone();
        old.decls.push(ridl_ir::v2::Decl {
            name: "Value".to_string(),
            kind: Some(decl::Kind::TypeDef(TypeDef {
                backing: Some(Backing {
                    kind: Some(backing::Kind::Primitive(PrimitiveType::Integer as i32)),
                }),
                ..Default::default()
            })),
            ..Default::default()
        });
        let preserve = write_catalog_histories(
            &root.join("staging"),
            &root.join("published"),
            &[old],
            &[fresh],
            &RemoteContext {
                packages: Vec::new(),
                pins: BTreeMap::new(),
            },
        )
        .unwrap();
        assert!(
            preserve,
            "a removed declaration is a proved break even without an interface"
        );
        assert_eq!(std::fs::read_dir(root.join("staging")).unwrap().count(), 0);
        std::fs::remove_dir_all(root).unwrap();
    }

    /// Evidence that is missing, a proved podbuf break and a changed remote
    /// kind end the list of the interface they concern even when its hash did
    /// not move, and of no other.
    #[test]
    fn evidence_ends_only_the_interface_history_that_it_concerns() {
        let interface = |name: &str, number| ridl_ir::v2::Interface {
            name: name.to_string(),
            number,
            ..Default::default()
        };
        let package = Package {
            name: "u".to_string(),
            interfaces: vec![interface("A", 1), interface("B", 2)],
            ..Default::default()
        };
        let scope = [&package];
        let interfaces = compare_interfaces("u", &scope, &scope, &scope);
        let published: InterfaceHistories = interfaces
            .iter()
            .map(|interface| {
                let hashes = vec![interface.hash, [7; 32]];
                (interface.number, CatalogHistory { hashes })
            })
            .collect();
        let carried = |judgment: &Judgment| -> Vec<u32> {
            let outcomes = judgment.carried_interfaces(&interfaces, &published);
            let carried = outcomes.carried.iter();
            carried.map(|(interface, _)| interface.number).collect()
        };
        let clean = || Judgment::new(&scope, &scope, &[], &[]);
        let change = || Change {
            path: "u/A/member".to_string(),
            category: ridl_diff::Category::PodbufRemoteInlineGrowth,
            verdict: Verdict::Breaking,
            before: None,
            after: None,
            old_ordinal: None,
            old_was_tombstone: false,
            pattern_sides: (false, false),
        };
        assert_eq!(carried(&clean()), [1, 2]);

        // A break that leaves the hash as it was ends no list.
        let mut unmoved = clean();
        unmoved.report.changes.push(Change {
            category: ridl_diff::Category::InitChanged,
            ..change()
        });
        assert_eq!(carried(&unmoved), [1, 2], "an unchanged hash");

        let mut missing = clean();
        missing.issues.push((change(), ridl_diff::ContextSide::Old));
        assert_eq!(carried(&missing), [2], "missing evidence");

        let mut podbuf = clean();
        podbuf.podbuf_report.changes.push(change());
        assert_eq!(carried(&podbuf), [2], "a podbuf break");

        let mut kind = clean();
        kind.kind_changes.push(change());
        assert_eq!(carried(&kind), [2], "a remote kind change");

        // A kind change is a break, so no note says that none concerns `A`. A
        // first entry that is not the published hash ends the list without a break.
        let restarted = |judgment: &Judgment, published: &InterfaceHistories| {
            judgment
                .carried_interfaces(&interfaces, published)
                .restarted
        };
        assert!(restarted(&kind, &published).is_empty());
        let mut wrong = published.clone();
        wrong.get_mut(&1).unwrap().hashes.remove(0);
        assert_eq!(restarted(&clean(), &wrong), ["A"]);
    }

    /// An uncertain clause ends a list only when the hash moved. This one names
    /// a constant that neither side declares, so nothing proves it, and a local
    /// name is hashed as its text with or without a tree.
    #[test]
    fn an_uncertain_clause_keeps_the_list_of_an_unchanged_hash() {
        use ridl_ir::v2::{
            CommandDef, Contract, ContractExpr, Decl, Interface, contract_expr, decl,
        };
        let package = |tree: Option<ContractExpr>| Package {
            name: "u".to_string(),
            interfaces: vec![Interface {
                name: "A".to_string(),
                number: 1,
                interactions: vec![Decl {
                    name: "set".to_string(),
                    kind: Some(decl::Kind::CommandDef(CommandDef {
                        contracts: vec![Contract {
                            source: "LIMIT".to_string(),
                            tree,
                            ..Default::default()
                        }],
                        ..Default::default()
                    })),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        };
        let old = package(None);
        let new = package(Some(ContractExpr {
            kind: contract_expr::Kind::Constant as i32,
            token: "LIMIT".to_string(),
            canonical: "u.LIMIT".to_string(),
            ..Default::default()
        }));
        let (old, new) = ([&old], [&new]);
        let interfaces = compare_interfaces("u", &old, &old, &new);
        assert!(interfaces[0].uncertain_contracts());
        assert_eq!(interfaces[0].old_hash, Some(interfaces[0].hash));
        let hashes = vec![interfaces[0].hash, [7; 32]];
        let published = [(1, CatalogHistory { hashes })].into();
        let judgment = Judgment::new(&old, &new, &[], &[]);
        let outcomes = judgment.carried_interfaces(&interfaces, &published);
        assert_eq!(outcomes.carried.len(), 1);
    }
}

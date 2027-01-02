//! The `<unit>.interfaces` files that `ridl baseline` publishes, and the
//! lists of earlier interface hashes that `ridl build` writes from them.

mod remote_support;

use std::collections::BTreeMap;
use std::path::PathBuf;

use remote_support::{TempDir, ridl};
use ridl_descriptor::acceptance::{Verdict, decide};
use ridl_ir::v2::{self, decl};
use serde::Deserialize;

/// A workspace with the unit `demo` in one source file. `arrange` and the
/// vectors can add other packages and units.
struct Workspace {
    dir: TempDir,
    home: TempDir,
}

/// Where a workspace gets the package `dep` from, with its declarations.
enum Dep<'a> {
    Remote(&'a str),
    Local(&'a str),
}

/// The hashes of `demo.interfaces`, newest first, by interface number.
type Histories = BTreeMap<u32, Vec<String>>;

const PACKAGE: &str = "[package]\nname = \"demo\"\nversion = \"1.0.0\"\n";

impl Workspace {
    fn new(source: &str) -> Self {
        let workspace = Self {
            dir: TempDir::new("interface-history"),
            home: TempDir::new("interface-history-home"),
        };
        workspace.dir.write("ridl.toml", PACKAGE);
        workspace.edit(source);
        workspace
    }

    /// A workspace whose unit imports the vendored package `dep`.
    fn importing(source: &str, dep: &str) -> Self {
        let workspace = Self::new("");
        workspace.dir.write(
            "ridl.toml",
            &format!("{PACKAGE}[imports]\ndep = \"https://example.invalid/dep.tar\"\n"),
        );
        workspace.pin(dep);
        workspace.edit(source);
        workspace
    }

    /// Makes this a workspace of the member `demo` and the package `dep`, which
    /// is a remote dependency or a second member. Records the interface numbers.
    fn arrange(&self, demo: &str, dep: Dep<'_>) {
        for left in ["demo", "dep", "vendor"] {
            let _ = std::fs::remove_dir_all(self.dir.path().join(left));
        }
        for left in ["api.ridl", "ridl.lock"] {
            let _ = std::fs::remove_file(self.dir.path().join(left));
        }
        self.dir.write("demo/ridl.toml", PACKAGE);
        self.dir
            .write("demo/api.ridl", &format!("package demo\n{demo}\n"));
        match dep {
            Dep::Remote(declarations) => {
                self.dir.write(
                    "ridl.toml",
                    "[workspace]\nmembers = [\"demo\"]\n[imports]\ndep = \"https://example.invalid/dep.tar\"\n",
                );
                self.pin(declarations);
            }
            Dep::Local(declarations) => {
                self.dir
                    .write("ridl.toml", "[workspace]\nmembers = [\"demo\", \"dep\"]\n");
                self.dir
                    .write("dep/ridl.toml", &PACKAGE.replace("demo", "dep"));
                self.dir
                    .write("dep/api.ridl", &format!("package dep\n{declarations}\n"));
            }
        }
        self.run(&["lock"]);
    }

    /// Replaces the source and records the interface numbers.
    fn edit(&self, source: &str) {
        self.dir
            .write("api.ridl", &format!("package demo\n{source}\n"));
        if !source.is_empty() {
            self.run(&["lock"]);
        }
    }

    /// Replaces the declarations of `dep` and the pin in the lockfile.
    fn pin(&self, declarations: &str) {
        self.dir.write(
            "vendor/dep/ridl.toml",
            "[package]\nname = \"dep\"\nversion = \"1.0.0\"\n",
        );
        self.dir.write(
            "vendor/dep/types.ridl",
            &format!("package dep\n{declarations}\n"),
        );
        let tree = ridl_core::tree_hash(&self.dir.path().join("vendor/dep")).unwrap();
        let entry = ridl_core::lock::LockEntry {
            sha256: tree.clone(),
            tree: Some(tree),
        };
        ridl_core::lock::write_lockfile(
            &self.dir.path().join("ridl.lock"),
            &ridl_core::lock::Lockfile {
                entries: [("https://example.invalid/dep.tar".into(), entry)].into(),
            },
        )
        .unwrap();
    }

    /// Runs `ridl` in the workspace, and returns its exit code and stderr.
    fn try_run(&self, args: &[&str]) -> (i32, String) {
        let (code, _, stderr) = ridl(self.dir.path(), self.home.path(), args);
        (code, stderr)
    }

    fn run(&self, args: &[&str]) -> String {
        let (code, stderr) = self.try_run(args);
        assert_eq!(code, 0, "{args:?}: {stderr}");
        stderr
    }

    fn publish(&self) -> String {
        self.run(&["baseline"])
    }

    fn build(&self) -> String {
        self.run(&[
            "build",
            "--emit",
            "catalog,codegen-model",
            "--out-dir",
            "out",
        ])
    }

    fn published(&self, name: &str) -> PathBuf {
        self.dir.path().join(".ridl/baseline").join(name)
    }

    fn histories(&self) -> Histories {
        self.histories_of("demo")
    }

    fn histories_of(&self, unit: &str) -> Histories {
        let name = format!("{unit}.interfaces");
        let text = std::fs::read_to_string(self.published(&name)).unwrap();
        let mut histories = Histories::new();
        for line in text.lines().filter(|line| !line.starts_with('#')) {
            let (number, hash) = line.split_once(' ').unwrap();
            let number = number.parse().unwrap();
            histories.entry(number).or_default().push(hash.to_owned());
        }
        histories
    }

    /// The number of hashes listed for each interface.
    fn lengths(&self) -> Vec<(u32, usize)> {
        let histories = self.histories().into_iter();
        histories.map(|(n, hashes)| (n, hashes.len())).collect()
    }

    fn write_histories(&self, histories: &Histories) {
        let mut text = String::from("# history rules: 1\n");
        for (number, hashes) in histories {
            for hash in hashes {
                text.push_str(&format!("{number} {hash}\n"));
            }
        }
        std::fs::write(self.published("demo.interfaces"), text).unwrap();
    }

    fn catalog(&self) -> Vec<u8> {
        self.catalog_of("demo")
    }

    fn catalog_of(&self, unit: &str) -> Vec<u8> {
        let name = format!("out/{unit}.catalog.binfb");
        std::fs::read(self.dir.path().join(name)).unwrap()
    }

    /// The `compatible` list of the built catalog itself.
    fn listed_catalogs(&self) -> Vec<String> {
        let bytes = self.catalog();
        let earlier = ridl_descriptor::verify(&bytes).unwrap().compatible();
        earlier
            .unwrap()
            .unwrap()
            .iter()
            .map(|entry| hex(entry.unwrap().hash().unwrap()))
            .collect()
    }

    /// The hashes of `demo.catalogs`, newest first.
    fn published_catalogs(&self) -> Vec<String> {
        let text = std::fs::read_to_string(self.published("demo.catalogs")).unwrap();
        let hashes = text.lines().filter(|line| !line.starts_with('#'));
        hashes.map(str::to_owned).collect()
    }

    /// The `compatible` list of each interface in the built catalog, by
    /// number. An absent list is not in the map.
    fn listed(&self) -> Histories {
        let bytes = self.catalog();
        let catalog = ridl_descriptor::verify(&bytes).unwrap();
        let mut listed = Histories::new();
        for row in catalog.interfaces().unwrap() {
            let row = row.unwrap();
            if let Some(earlier) = row.compatible().unwrap() {
                let hashes = earlier
                    .iter()
                    .map(|entry| hex(entry.unwrap().hash().unwrap()));
                listed.insert(row.number().unwrap(), hashes.collect());
            }
        }
        listed
    }
}

fn hex(hash: &[u8]) -> String {
    hash.iter().map(|byte| format!("{byte:02x}")).collect()
}

const ONE: &str = "interface A { command ping() }";
const TWO: &str = "interface A { command ping() command more() }";
/// A breaking change to each of the others.
const BROKEN: &str =
    "type Level: integer [0..100]\ninterface A { command ping(v: Level) command more() }";
const THREE: &str = "interface A { command ping() command more() command again() }";

/// Applies the acceptance rule to the interface `name` of the app.
fn verdict(platform: &[u8], app: &[u8], name: &str, requires_only: bool) -> Verdict {
    let platform = ridl_descriptor::verify(platform).unwrap();
    let app = ridl_descriptor::verify(app).unwrap();
    let rows = app.interfaces().unwrap();
    let row = rows
        .iter()
        .map(Result::unwrap)
        .find(|row| row.name().unwrap() == name)
        .unwrap_or_else(|| panic!("the app has no interface {name}"));
    decide(
        platform,
        app.hash().unwrap().try_into().unwrap(),
        true,
        row.number().unwrap(),
        Some(row.hash().unwrap().unwrap().try_into().unwrap()),
        requires_only,
    )
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vectors {
    format: u32,
    cases: Vec<Case>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    name: String,
    versions: Vec<Version>,
    uses: Vec<Use>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Version {
    files: BTreeMap<String, String>,
    retire: Option<String>,
    #[serde(default)]
    stale: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Use {
    app: usize,
    name: String,
    role: Role,
    expected: Expected,
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Role {
    Required,
    Provided,
    Both,
    Unknown,
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Expected {
    Accepted,
    Refused,
}

/// Follows the steps of `crates/ridl-descriptor/vectors/README.md`.
#[test]
fn the_history_vectors_hold_with_the_real_commands() {
    let text = include_str!("../../ridl-descriptor/vectors/history.json");
    let vectors: Vectors = serde_json::from_str(text).unwrap();
    assert_eq!(vectors.format, 2);
    let mut wrong = Vec::new();
    for case in vectors.cases {
        let workspace = Workspace::new("");
        let mut catalogs = Vec::new();
        let mut before = &BTreeMap::new();
        for version in &case.versions {
            for path in before
                .keys()
                .filter(|path| !version.files.contains_key(*path))
            {
                std::fs::remove_file(workspace.dir.path().join(path)).unwrap();
            }
            before = &version.files;
            for (path, text) in &version.files {
                workspace.dir.write(path, text);
            }
            match &version.retire {
                Some(name) => workspace.run(&["lock", "--retire", name]),
                None => workspace.run(&["lock"]),
            };
            let histories = workspace.published("demo.interfaces");
            let before = version.stale.then(|| std::fs::read(&histories).unwrap());
            workspace.publish();
            if let Some(before) = before {
                std::fs::write(&histories, before).unwrap();
            }
            workspace.build();
            catalogs.push(workspace.catalog());
        }
        let platform = catalogs.last().unwrap();
        for used in case.uses {
            let requires_only = used.role == Role::Required;
            let verdict = verdict(platform, &catalogs[used.app], &used.name, requires_only);
            let actual = match verdict {
                Verdict::Accepted => Expected::Accepted,
                Verdict::Refused => Expected::Refused,
                Verdict::WholeCatalog => panic!("{}: no interface hashes", case.name),
            };
            if actual != used.expected {
                wrong.push(format!(
                    "{}: {} of version {} as {:?}: {actual:?}",
                    case.name, used.name, used.app, used.role
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A baseline of an earlier release has no `<unit>.interfaces`. A build then
/// lists nothing, and the next publication starts from the published hash.
#[test]
fn a_baseline_without_the_file_builds_and_is_upgraded() {
    let workspace = Workspace::new(ONE);
    workspace.publish();
    let first = workspace.histories()[&1].clone();
    assert_eq!(first.len(), 1);
    std::fs::remove_file(workspace.published("demo.interfaces")).unwrap();
    workspace.edit(TWO);
    workspace.build();
    assert_eq!(workspace.listed(), Histories::new());
    assert_eq!(
        workspace.listed_catalogs(),
        workspace.published_catalogs(),
        "the list of the catalog does not need the file"
    );
    workspace.publish();
    let upgraded = workspace.histories()[&1].clone();
    assert_eq!(upgraded.len(), 2);
    assert_eq!(upgraded[1], first[0]);

    // The upgrade follows the rules of a recorded history.
    std::fs::remove_file(workspace.published("demo.interfaces")).unwrap();
    workspace.edit(BROKEN);
    workspace.publish();
    assert_eq!(workspace.lengths(), [(1, 1)], "a breaking change");
}

#[test]
fn a_baseline_with_only_the_interface_file_gives_the_interface_lists() {
    let workspace = Workspace::new(ONE);
    workspace.publish();
    std::fs::remove_file(workspace.published("demo.catalogs")).unwrap();
    workspace.edit(TWO);
    workspace.build();
    assert_eq!(workspace.listed(), workspace.histories());
    assert!(workspace.listed_catalogs().is_empty());
}

#[test]
fn the_build_lists_the_earlier_hashes_newest_first_without_the_current_one() {
    let workspace = Workspace::new(ONE);
    workspace.publish();
    workspace.edit(TWO);
    workspace.publish();
    let published = workspace.histories()[&1].clone();
    assert_eq!(published.len(), 2);

    workspace.build();
    assert_eq!(workspace.listed()[&1], published[1..], "an unchanged hash");

    workspace.edit(THREE);
    workspace.build();
    assert_eq!(workspace.listed()[&1], published);
    let text = std::fs::read(workspace.dir.path().join("out/demo.codegen.json")).unwrap();
    let model: serde_json::Value = serde_json::from_slice(&text).unwrap();
    let in_model: Vec<[u8; 32]> = ridl_ir::codegen::v1::Model::deserialize(model)
        .unwrap()
        .interfaces[0]
        .compatible
        .iter()
        .map(|hash| hash.as_slice().try_into().unwrap())
        .collect();
    let in_model: Vec<String> = in_model.iter().map(|hash| hex(hash)).collect();
    assert_eq!(in_model, published);
}

/// The model lists the earlier hashes by interface number, which is not the
/// position of the interface. A first publication prints no note.
#[test]
fn the_model_lists_the_earlier_hashes_by_interface_number() {
    let workspace = Workspace::new("interface B { command ping() }");
    let first = workspace.publish();
    assert!(!first.contains("restart"), "{first}");
    let first = "interface A { command other() }\n";
    workspace.edit(&format!("{first}interface B {{ command ping() }}"));
    let added = workspace.publish();
    assert!(!added.contains("restart"), "{added}");
    workspace.edit(&format!(
        "{first}interface B {{ command ping() command more() }}"
    ));
    workspace.build();
    let text = std::fs::read(workspace.dir.path().join("out/demo.codegen.json")).unwrap();
    let model: serde_json::Value = serde_json::from_slice(&text).unwrap();
    let model = ridl_ir::codegen::v1::Model::deserialize(model).unwrap();
    let lists: Vec<_> = model
        .interfaces
        .iter()
        .map(|interface| (interface.number, interface.compatible.len()))
        .collect();
    assert_eq!(lists, [(2, 0), (1, 1)]);
}

#[test]
fn an_unmarked_file_contributes_the_newest_hash_of_each_interface() {
    let workspace = Workspace::new(ONE);
    workspace.publish();
    workspace.edit(TWO);
    workspace.publish();
    let newest = workspace.histories()[&1][0].clone();
    let path = workspace.published("demo.interfaces");
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, text.replace("# history rules: 1\n", "")).unwrap();
    workspace.edit(THREE);
    for stderr in [workspace.build(), workspace.publish()] {
        assert!(
            stderr.contains("dropped 1 earlier interface hash of"),
            "{stderr}"
        );
    }
    assert_eq!(workspace.listed()[&1], std::slice::from_ref(&newest));
    assert_eq!(workspace.histories()[&1][1..], [newest]);
}

#[test]
fn a_malformed_file_stops_both_commands_and_leaves_the_baseline() {
    let workspace = Workspace::new(ONE);
    workspace.publish();
    workspace.edit(TWO);
    let path = workspace.published("demo.interfaces");
    let snapshot = std::fs::read(workspace.published("demo.ir.json")).unwrap();
    let text = format!("# header\n1 {0}\n01 {0}\n", "ab".repeat(32));
    std::fs::write(&path, &text).unwrap();
    for args in [&["build", "--emit", "catalog"][..], &["baseline"]] {
        let (code, stderr) = workspace.try_run(args);
        assert_eq!(code, 2, "{stderr}");
        assert!(stderr.contains("demo.interfaces: line 3: "), "{stderr}");
        assert!(
            stderr.contains("remove it to start each list again from the published snapshot"),
            "{stderr}"
        );
        assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
        assert_eq!(
            std::fs::read(workspace.published("demo.ir.json")).unwrap(),
            snapshot
        );
    }

    // An entry of that name which is not a file is not replaced either.
    std::fs::remove_file(&path).unwrap();
    std::fs::create_dir(&path).unwrap();
    assert_eq!(workspace.try_run(&["baseline"]).0, 2);
    assert_eq!(
        std::fs::read(workspace.published("demo.ir.json")).unwrap(),
        snapshot
    );
}

/// As for the catalog history, a file without a snapshot of its unit is not
/// read.
#[test]
fn a_file_of_a_unit_without_a_published_snapshot_is_not_read() {
    let workspace = Workspace::new(ONE);
    workspace
        .dir
        .write(".ridl/baseline/demo.interfaces", "unusable");
    workspace.publish();
    assert_eq!(workspace.lengths(), [(1, 1)]);
}

#[test]
fn repair_and_reset_start_every_list_again() {
    // The interface reaches a remote declaration, which its hash covers.
    let source =
        |more: &str| format!("import dep.S\ninterface A {{ command send(v: S) @[..50ms]{more} }}");
    for flag in ["--repair-context", "--reset-history"] {
        let workspace = Workspace::importing(&source(""), "struct S { a: integer }");
        workspace.publish();
        workspace.edit(&source(" command more()"));
        workspace.publish();
        let newest = workspace.histories()[&1][0].clone();
        std::fs::write(workspace.published("demo.interfaces"), "unusable").unwrap();
        workspace.run(&["baseline", flag]);
        assert_eq!(workspace.histories()[&1], [newest], "{flag}");
    }
}

/// The file is one of the managed artifacts: the baseline that a breaking
/// publication replaces is preserved with it, and it goes with its unit.
#[test]
fn the_file_is_preserved_and_removed_with_the_other_artifacts() {
    let workspace = Workspace::new(TWO);
    workspace.publish();
    let old = std::fs::read(workspace.published("demo.interfaces")).unwrap();
    workspace.edit(BROKEN);
    workspace.publish();
    let backup = workspace.dir.path().join(".ridl/baseline.previous.1");
    assert_eq!(std::fs::read(backup.join("demo.interfaces")).unwrap(), old);

    workspace
        .dir
        .write("api.ridl", "package demo\ntype T: integer [0..1]\n");
    workspace.run(&["lock", "--retire", "A"]);
    workspace.publish();
    assert!(!workspace.published("demo.interfaces").exists());
}

#[test]
fn the_entries_of_a_removed_interface_are_dropped() {
    let both = "interface A { command ping() }\ninterface B { command ping() }";
    let workspace = Workspace::new(both);
    workspace.publish();
    workspace
        .dir
        .write("api.ridl", "package demo\ninterface B { command ping() }\n");
    workspace.run(&["lock", "--retire", "A"]);
    workspace.publish();
    assert_eq!(workspace.lengths(), [(2, 1)]);
}

/// The comparison reports a renamed service as removed, which is breaking,
/// although the lock records the rename.
#[test]
fn a_rename_of_an_inline_service_restarts_its_list() {
    let workspace = Workspace::new("service Api { command ping() }");
    workspace.publish();
    workspace.dir.write(
        "api.ridl",
        "package demo\nservice Next { command ping() }\n",
    );
    workspace.run(&["lock", "--rename", "service:demo.Api=service:demo.Next"]);
    workspace.publish();
    assert_eq!(workspace.lengths(), [(1, 1)]);
}

#[test]
fn a_rename_keeps_the_list() {
    let workspace = Workspace::new(ONE);
    workspace.publish();
    let source = ONE.replace(" A ", " Renamed ");
    workspace
        .dir
        .write("api.ridl", &format!("package demo\n{source}\n"));
    workspace.run(&["lock", "--rename", "A=Renamed"]);
    workspace.publish();
    assert_eq!(workspace.lengths(), [(1, 2)]);
}

/// A breaking change in one interface restarts the unit history and its own
/// list, and the list of the other interface stays.
#[test]
fn a_break_in_one_interface_keeps_the_list_of_the_other() {
    let source = |a: &str, b: &str| {
        format!(
            "type Level: integer [0..100]\ninterface A {{ command ping({a}) }}\ninterface B {{ command ping({b}) }}"
        )
    };
    for (broken, kept, next) in [
        (1, 2, source("v: Level", "")),
        (2, 1, source("", "v: Level")),
    ] {
        let workspace = Workspace::new(&source("", ""));
        workspace.publish();
        let earlier = "ab".repeat(32);
        let mut histories = workspace.histories();
        for history in histories.values_mut() {
            history.push(earlier.clone());
        }
        workspace.write_histories(&histories);
        workspace.edit(&next);
        workspace.build();
        assert_eq!(workspace.listed(), [(kept, vec![earlier])].into());
        let stderr = workspace.publish();
        assert!(!stderr.contains("note: unit"), "{stderr}");
        assert_eq!(workspace.histories()[&kept], histories[&kept]);
        assert_eq!(workspace.histories()[&broken].len(), 1);
        let catalogs = workspace.published_catalogs();
        assert_eq!(catalogs.len(), 1, "the unit history restarts");
    }
}

/// The newest entry has to be the hash of the published interface.
#[test]
fn a_list_that_does_not_start_with_the_published_hash_restarts() {
    let (wrong, earlier) = ("cd".repeat(32), "ab".repeat(32));
    let workspace = Workspace::new(ONE);
    workspace.publish();
    let published = workspace.histories()[&1][0].clone();
    for history in [
        vec![wrong.clone(), earlier.clone()],
        vec![wrong, published, earlier],
    ] {
        for source in [ONE, TWO] {
            workspace.write_histories(&[(1, history.clone())].into());
            workspace.edit(source);
            workspace.build();
            assert_eq!(workspace.listed(), Histories::new());
        }
    }
    workspace.publish();
    assert_eq!(workspace.lengths(), [(1, 1)]);
}

/// A list for a number that the published snapshot does not hold as an
/// interface says nothing about the new interface of that number.
#[test]
fn a_list_of_a_number_that_was_not_published_is_not_read() {
    let workspace = Workspace::new(ONE);
    workspace.publish();
    let earlier = "ab".repeat(32);
    let mut histories = workspace.histories();
    histories.entry(1).or_default().push(earlier.clone());
    histories.insert(2, vec![earlier.clone(), "cd".repeat(32)]);
    workspace.write_histories(&histories);
    workspace.edit(&format!("{ONE}\ninterface B {{ command ping() }}"));
    workspace.build();
    assert_eq!(workspace.listed(), [(1, vec![earlier])].into());
    workspace.publish();
    assert_eq!(workspace.lengths(), [(1, 2), (2, 1)]);
}

/// One note for the unit names the interfaces whose list restarts although no
/// breaking change concerns them.
#[test]
fn a_restart_without_a_break_is_announced_once_per_unit() {
    let source = |mode: &str, b: &str| {
        format!(
            "type Level: integer [0..100]\n{mode} Mode {{ X = 1 }}\ninterface First {{ query read(): Mode }}\ninterface Second {{ query read(): Mode }}\ninterface Other {{ command ping({b}) }}"
        )
    };
    for (next, unit_restarts_without_a_break) in [
        (source("open enum", ""), true),
        (source("open enum", "v: Level"), false),
    ] {
        let workspace = Workspace::new(&source("enum", ""));
        workspace.publish();
        workspace.edit(&next);
        for stderr in [workspace.build(), workspace.publish()] {
            let notes: Vec<_> = stderr
                .lines()
                .filter(|line| line.contains("note: unit"))
                .collect();
            assert_eq!(notes.len(), 1, "{stderr}");
            assert!(notes[0].contains("`First`, `Second`."), "{stderr}");
            assert!(!notes[0].contains("Other"), "{stderr}");
            assert_eq!(
                notes[0].contains("the history of compatible catalogs restarts"),
                unit_restarts_without_a_break,
                "{stderr}"
            );
        }
    }
}

/// A snapshot of a release that kept no clause trees does not show what an
/// imported name meant. The added command is a change that explains the new
/// hash, so only the uncertain clause can end the list.
#[test]
fn a_clause_that_the_published_snapshot_does_not_prove_restarts_its_own_list() {
    let source = |more: &str| {
        format!(
            "import demo.base.LIMIT\nimport demo.base.Count\ninterface A {{ command set(v: Count) [require v <= LIMIT] @[..50ms]{more} }}\ninterface B {{ command ping(){more} }}"
        )
    };
    let workspace = Workspace::new("");
    workspace.dir.write(
        "base/base.ridl",
        "package demo.base\ntype Count: integer [0..100]\nconst LIMIT: Count = 10\n",
    );
    workspace.edit(&source(""));
    workspace.publish();
    let base = v2::load_ir_json(&workspace.published("demo.base.ir.json")).unwrap();
    let path = workspace.published("demo.ir.json");
    let mut package = v2::load_ir_json(&path).unwrap();
    let Some(decl::Kind::CommandDef(set)) = &mut package.interfaces[0].interactions[0].kind else {
        panic!("the fixture has one command");
    };
    assert!(set.contracts[0].tree.take().is_some());
    std::fs::write(&path, v2::to_json_pretty(&package).unwrap()).unwrap();
    let packages = [&package, &base];
    let context = ridlc::baseline_context::capture_context(&packages, &[], &Default::default());
    ridlc::baseline_context::write_context(&workspace.published(""), &context.unwrap()).unwrap();
    let hasher = ridl_ir::catalog_hash::InterfaceHasher::new("demo", &packages);
    let histories = package
        .shapes()
        .map(|shape| {
            let head = hex(&hasher.hash(&package, &shape));
            (shape.interface.number, vec![head])
        })
        .collect();
    workspace.write_histories(&histories);
    workspace.edit(&source(" command more()"));
    workspace.build();
    assert_eq!(workspace.listed(), [(2, histories[&2].clone())].into());
    workspace.publish();
    assert_eq!(workspace.lengths(), [(1, 1), (2, 2)]);
}

/// The comparison reports a changed constant of an imported unit at the clause
/// that names it, and the interface hash moves with it.
#[test]
fn a_changed_remote_constant_that_only_a_clause_names_is_a_reported_break() {
    let source = "import dep.LIMIT\nimport dep.Count\ninterface A { command set(v: Count) [require v <= LIMIT] @[..50ms] }";
    let dep = |limit| format!("type Count: integer [0..100]\nconst LIMIT: Count = {limit}");
    let workspace = Workspace::importing(source, &dep(10));
    let snapshot = || {
        workspace.publish();
        let mut db = ridl_core::RidlDatabase::default();
        ridlc::load_diff_side(&mut db, &workspace.published(""), &[])
            .unwrap_or_else(|_| panic!("the published snapshot loads"))
    };
    let (old, hash) = (snapshot(), workspace.histories()[&1][0].clone());
    workspace.pin(&dep(5));
    let new = snapshot();
    assert_eq!(old.packages, new.packages, "the unit itself did not change");
    assert_ne!(workspace.histories()[&1], [hash]);
    assert_eq!(workspace.lengths(), [(1, 1)]);

    let (old_context, new_context) = (
        ridlc::diff_side_context(&old),
        ridlc::diff_side_context(&new),
    );
    let (report, issues) = ridl_diff::diff_refs_for_catalog_history(
        &old.packages.iter().collect::<Vec<_>>(),
        &new.packages.iter().collect::<Vec<_>>(),
        &old_context.iter().collect::<Vec<_>>(),
        &new_context.iter().collect::<Vec<_>>(),
        &ridl_core::manifest::ENCODING_NAMES,
    );
    assert!(issues.is_empty(), "{issues:?}");
    let [change] = &report.changes[..] else {
        panic!("one change: {:?}", report.changes);
    };
    assert_eq!(change.path, "demo/A/set");
    assert_eq!(change.category, ridl_diff::Category::InitChanged);
    assert_eq!(change.verdict, ridl_diff::Verdict::Breaking);
}

/// A compatible change of an imported type draws no change in the report. The
/// unit history accepts that; the list of an interface needs a change that
/// explains its new hash.
#[test]
fn a_hash_that_moves_without_a_reported_change_restarts_the_list() {
    let source = |doc: &str| {
        format!(
            "import dep.S\n{doc}interface A {{ command send(v: S) }}\ninterface B {{ command ping() }}"
        )
    };
    let workspace = Workspace::importing(&source(""), "struct S { a: integer }");
    workspace.publish();
    workspace.pin("struct S { a: integer b: integer? }");
    workspace.edit(&source("/// A documentation change is not a cause.\n"));
    workspace.build();
    assert_eq!(workspace.listed(), Histories::new());
    workspace.publish();
    assert_eq!(
        workspace.published_catalogs().len(),
        2,
        "the unit history continues"
    );
    assert_eq!(workspace.lengths(), [(1, 1), (2, 1)]);
}

/// The baseline holds the interfaces of a remote dependency in its context.
/// They were not published there and no comparison covers them, so a member
/// that takes the name of the dependency starts with no earlier hash.
#[test]
fn a_dependency_that_becomes_a_member_starts_without_earlier_hashes() {
    let api = |parameter: &str| {
        format!(
            "type Level: integer [0..100]\ninterface Api {{ command ping({parameter}) @[..50ms] }}"
        )
    };
    let demo = "import dep.Level\ninterface A { command send(v: Level) @[..50ms] }";
    let (old, new) = (api(""), api("v: Level"));

    let owner = Workspace::new("");
    owner.arrange(demo, Dep::Local(&old));
    owner.build();
    let app = owner.catalog_of("dep");

    let workspace = Workspace::new("");
    workspace.arrange(demo, Dep::Remote(&old));
    workspace.publish();
    workspace.arrange(demo, Dep::Local(&new));
    workspace.build();
    let refused = |platform: &[u8]| {
        assert_eq!(verdict(platform, &app, "Api", true), Verdict::Refused);
    };
    refused(&workspace.catalog_of("dep"));
    workspace.publish();
    assert_eq!(workspace.histories_of("dep")[&1].len(), 1);
    workspace.build();
    refused(&workspace.catalog_of("dep"));
}

/// A declaration that an interface reaches is compared with its own earlier
/// definition when its package becomes a member. When a member becomes a remote
/// dependency, its declarations count as removed, which ends the list when the
/// hash moved. The added command moves it, and alone would keep the list.
#[test]
fn a_reached_package_that_changes_its_origin_is_still_compared() {
    let demo = |more: &str| {
        format!("import dep.Level\ninterface A {{ command send(v: Level) @[..50ms]{more} }}")
    };
    let wide = "type Level: integer [0..100]";
    for (next, if_it_becomes_local) in [
        (wide, 2),
        ("type Level: integer [0..10]", 1),
        ("type Level: string [..10]", 1),
    ] {
        for (becomes_local, length) in [(true, if_it_becomes_local), (false, 1)] {
            let workspace = Workspace::new("");
            let (before, after) = if becomes_local {
                (Dep::Remote(wide), Dep::Local(next))
            } else {
                (Dep::Local(wide), Dep::Remote(next))
            };
            workspace.arrange(&demo(""), before);
            workspace.publish();
            workspace.arrange(&demo(" command more()"), after);
            let context = format!("{next}, becomes local: {becomes_local}");
            workspace.build();
            assert_eq!(workspace.listed().len(), length - 1, "{context}");
            workspace.publish();
            assert_eq!(workspace.lengths(), [(1, length)], "{context}");
        }
    }
}

/// Missing evidence keeps its meaning for the whole unit: a build omits the
/// lists, and a publication is refused.
#[test]
fn missing_remote_evidence_omits_the_lists_and_refuses_the_publication() {
    let source = |more: &str| {
        format!(
            "import dep.S\nstruct H {{ s: S }}\ninterface A {{ command send(v: H) }}\ninterface B {{ command ping(){more} }}"
        )
    };
    let workspace = Workspace::importing(&source(""), "struct S { a: integer }");
    workspace.publish();
    std::fs::remove_file(workspace.published("context.json")).unwrap();
    workspace.edit(&source(" command more()"));
    let stderr = workspace.build();
    assert!(
        stderr.contains("historical remote context is missing"),
        "{stderr}"
    );
    assert_eq!(workspace.listed(), Histories::new());
    let before = std::fs::read(workspace.published("demo.interfaces")).unwrap();
    assert_eq!(workspace.try_run(&["baseline"]).0, 2);
    assert_eq!(
        std::fs::read(workspace.published("demo.interfaces")).unwrap(),
        before
    );
}

//! `ridlc build --emit deployment`: one deployment descriptor per lowered
//! deployment, with the catalog descriptors of its regions embedded.

use std::path::{Path, PathBuf};
use std::process::Command;

use ridl_descriptor::deployment;

fn nested_system() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../ridl/tests/fixtures/nested-members/system")
}

fn cabin() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/cabin")
}

/// Runs `ridlc build <entry> --out-dir <out> --emit <emits>` and returns
/// `(exit_code, stderr)`.
fn build(entry: &Path, out: &Path, emits: &str) -> (i32, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_ridlc"))
        .args(["build".as_ref(), entry.as_os_str()])
        .args(["--out-dir".as_ref(), out.as_os_str()])
        .args(["--emit", emits])
        .output()
        .expect("the ridlc binary must run");
    (
        output.status.code().expect("the process exits with a code"),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

/// The names of the files in `dir` that end with `suffix`, sorted.
fn files_ending(dir: &Path, suffix: &str) -> Vec<String> {
    let mut found: Vec<String> = std::fs::read_dir(dir)
        .expect("the output directory exists")
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(suffix))
        .collect();
    found.sort();
    found
}

/// A copy of the cabin sources in a temporary directory, with `extra` added
/// to its `system.rsdl`.
fn cabin_copy(extra: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for name in ["cabin.ridl", "ridl.toml", "system.rsdl"] {
        std::fs::copy(cabin().join(name), dir.path().join(name)).unwrap();
    }
    let system = dir.path().join("system.rsdl");
    let mut text = std::fs::read_to_string(&system).unwrap();
    text.push_str(extra);
    std::fs::write(&system, text).unwrap();
    dir
}

#[test]
fn cabin_writes_one_descriptor_per_deployment() {
    let out = tempfile::tempdir().unwrap();
    let (code, stderr) = build(&cabin(), out.path(), "deployment");
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(
        files_ending(out.path(), deployment::FILE_SUFFIX),
        ["veh.cabin.bench.deployment.binfb"]
    );

    let bytes = std::fs::read(out.path().join("veh.cabin.bench.deployment.binfb")).unwrap();
    assert_eq!(&bytes[4..8], b"RDLD");
    let view = deployment::verify(&bytes).expect("the descriptor verifies");
    let json = deployment::to_json(view).expect("the descriptor prints");
    assert_eq!(json["name"], "Bench");
    assert_eq!(json["package"], "veh.cabin");
    let instances = json["instances"].as_array().unwrap();
    let climate = instances
        .iter()
        .find(|instance| instance["component"] == "veh.cabin.Climate")
        .expect("the Climate instance is described");
    let interfaces = json["interfaces"].as_array().unwrap();
    let offered: Vec<&str> = climate["offers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|key| {
            interfaces
                .iter()
                .find(|interface| {
                    interface["catalog"] == key["catalog"] && interface["number"] == key["number"]
                })
                .expect("an offer names a deployed interface")["name"]
                .as_str()
                .unwrap()
        })
        .collect();
    assert!(offered.contains(&"Cabin"), "{offered:?}");
}

#[test]
fn the_embedded_catalog_equals_the_standalone_file() {
    let out = tempfile::tempdir().unwrap();
    let (code, stderr) = build(&cabin(), out.path(), "catalog,deployment");
    assert_eq!(code, 0, "{stderr}");
    let bytes = std::fs::read(out.path().join("veh.cabin.bench.deployment.binfb")).unwrap();
    let view = deployment::verify(&bytes).unwrap();
    let json = deployment::to_json(view).unwrap();
    let catalogs = json["catalogs"].as_array().unwrap();
    assert!(!catalogs.is_empty());
    for catalog in catalogs {
        let name = catalog["name"].as_str().unwrap();
        let standalone = std::fs::read(out.path().join(format!("{name}.catalog.binfb"))).unwrap();
        assert_eq!(catalog["bytes_len"], standalone.len(), "{name}");
        // The embedded bytes are the standalone file: a window of the
        // deployment buffer equals it.
        assert!(
            bytes.windows(standalone.len()).any(|w| w == standalone),
            "the deployment embeds {name}.catalog.binfb unchanged"
        );
    }
}

#[test]
fn the_deployment_descriptor_does_not_change_the_catalog_file() {
    let alone = tempfile::tempdir().unwrap();
    let both = tempfile::tempdir().unwrap();
    assert_eq!(build(&cabin(), alone.path(), "catalog").0, 0);
    assert_eq!(build(&cabin(), both.path(), "catalog,deployment").0, 0);
    assert_eq!(
        std::fs::read(alone.path().join("veh.cabin.catalog.binfb")).unwrap(),
        std::fs::read(both.path().join("veh.cabin.catalog.binfb")).unwrap()
    );
}

#[test]
fn every_deployment_gets_its_own_descriptor() {
    let dir = cabin_copy(
        "\n/// A second deployment with everything on one machine.\n\
         deployment Single for Vehicle {\n  machine All { Climate, Panel, Telemetry }\n}\n",
    );
    let out = tempfile::tempdir().unwrap();
    let (code, stderr) = build(dir.path(), out.path(), "deployment");
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(
        files_ending(out.path(), deployment::FILE_SUFFIX),
        [
            "veh.cabin.bench.deployment.binfb",
            "veh.cabin.single.deployment.binfb"
        ]
    );

    // Each file holds its own deployment: its machines, its placements and
    // the crossings of its links differ.
    let read = |name: &str| {
        let bytes = std::fs::read(out.path().join(name)).unwrap();
        deployment::to_json(deployment::verify(&bytes).unwrap()).unwrap()
    };
    let machines = |json: &serde_json::Value| -> Vec<String> {
        json["machines"]
            .as_array()
            .unwrap()
            .iter()
            .map(|machine| machine["name"].as_str().unwrap().to_owned())
            .collect()
    };
    let machine_of = |json: &serde_json::Value, component: &str| -> String {
        json["instances"]
            .as_array()
            .unwrap()
            .iter()
            .find(|instance| instance["component"] == component)
            .expect("the component is placed")["machine"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let crossings = |json: &serde_json::Value| -> Vec<String> {
        json["links"]
            .as_array()
            .unwrap()
            .iter()
            .map(|link| link["crossing"].as_str().unwrap().to_owned())
            .collect()
    };
    let bench = read("veh.cabin.bench.deployment.binfb");
    let single = read("veh.cabin.single.deployment.binfb");
    assert_eq!(bench["name"], "Bench");
    assert_eq!(single["name"], "Single");
    assert_eq!(machines(&bench), ["Hpc", "Gateway"]);
    assert_eq!(machines(&single), ["All"]);
    assert_eq!(machine_of(&bench, "veh.cabin.Telemetry"), "Gateway");
    assert_eq!(machine_of(&single, "veh.cabin.Telemetry"), "All");
    assert!(crossings(&bench).iter().any(|c| c == "DifferentMachine"));
    assert!(crossings(&single).iter().all(|c| c == "SameMachine"));
}

#[test]
fn no_system_writes_no_file() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::copy(cabin().join("cabin.ridl"), dir.path().join("cabin.ridl")).unwrap();
    std::fs::copy(cabin().join("ridl.toml"), dir.path().join("ridl.toml")).unwrap();
    let out = tempfile::tempdir().unwrap();
    let (code, stderr) = build(dir.path(), out.path(), "deployment");
    assert_eq!(code, 0, "{stderr}");
    assert!(files_ending(out.path(), deployment::FILE_SUFFIX).is_empty());
}

#[test]
fn a_system_with_no_deployment_writes_no_file() {
    // The cabin system and its components, without the `deployment` block.
    let dir = tempfile::tempdir().unwrap();
    for name in ["cabin.ridl", "ridl.toml"] {
        std::fs::copy(cabin().join(name), dir.path().join(name)).unwrap();
    }
    let system = std::fs::read_to_string(cabin().join("system.rsdl")).unwrap();
    let cut = system
        .find("/// The bench deployment")
        .expect("the cabin system declares a deployment");
    std::fs::write(dir.path().join("system.rsdl"), &system[..cut]).unwrap();
    let out = tempfile::tempdir().unwrap();
    let (code, stderr) = build(dir.path(), out.path(), "deployment");
    assert_eq!(code, 0, "{stderr}");
    assert!(files_ending(out.path(), deployment::FILE_SUFFIX).is_empty());
}

#[test]
fn a_blocked_deployment_writes_no_file() {
    let dir = cabin_copy(
        "\n/// Leaves Telemetry on no machine.\n\
         deployment Partial for Vehicle {\n  machine Hpc { Climate, Panel }\n}\n",
    );
    let out = tempfile::tempdir().unwrap();
    let (code, stderr) = build(dir.path(), out.path(), "deployment");
    assert_eq!(code, 1, "{stderr}");
    assert!(stderr.contains("RSDL-701"), "{stderr}");
    // The error blocks its own deployment only: the sound one is written.
    assert_eq!(
        files_ending(out.path(), deployment::FILE_SUFFIX),
        ["veh.cabin.bench.deployment.binfb"]
    );
}

/// A system with one component and one deployment, in one file.
const LONE: &str = "package solo\n\
    /// The world.\nsystem World { Alpha }\n\
    /// The only component.\ncomponent Alpha {}\n\
    /// The lab.\ndeployment Lab for World {\n  /// One machine.\n  machine One { Alpha }\n}\n";

/// rsdl §3.4: `file = "stem"` replaces the default stem, and the deployment
/// it names is still the one inside.
#[test]
fn a_file_attribute_names_the_descriptor() {
    let dir = cabin_copy(
        "\n/// A second deployment with everything on one machine.\n\
         deployment Single for Vehicle [ file = \"cabin-single\" ] {\n  \
         machine All { Climate, Panel, Telemetry }\n}\n",
    );
    let out = tempfile::tempdir().unwrap();
    let (code, stderr) = build(dir.path(), out.path(), "deployment");
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(
        files_ending(out.path(), deployment::FILE_SUFFIX),
        [
            "cabin-single.deployment.binfb",
            "veh.cabin.bench.deployment.binfb"
        ]
    );
    let bytes = std::fs::read(out.path().join("cabin-single.deployment.binfb")).unwrap();
    let json = deployment::to_json(deployment::verify(&bytes).unwrap()).unwrap();
    assert_eq!(json["name"], "Single");
}

/// rsdl §3.4, §13: a deployment whose file name equals another's when case is
/// ignored is RSDL-711. It writes no file, and the first deployment is
/// written.
#[test]
fn a_file_name_clash_blocks_the_later_deployment() {
    let dir = cabin_copy(
        "\n/// Takes the bench's file name.\n\
         deployment Copy for Vehicle [ file = \"veh.cabin.bench\" ] {\n  \
         machine All { Climate, Panel, Telemetry }\n}\n",
    );
    let out = tempfile::tempdir().unwrap();
    let (code, stderr) = build(dir.path(), out.path(), "deployment");
    assert_eq!(code, 1, "{stderr}");
    assert!(stderr.contains("RSDL-711"), "{stderr}");
    assert_eq!(
        files_ending(out.path(), deployment::FILE_SUFFIX),
        ["veh.cabin.bench.deployment.binfb"]
    );
    let bytes = std::fs::read(out.path().join("veh.cabin.bench.deployment.binfb")).unwrap();
    let json = deployment::to_json(deployment::verify(&bytes).unwrap()).unwrap();
    assert_eq!(json["name"], "Bench");
}

#[test]
fn single_file_mode_writes_no_deployment_descriptor() {
    // The same declarations write a descriptor when the entry is a package
    // with a manifest, so the missing file below is the single-file rule and
    // not an absent system.
    let package = tempfile::tempdir().unwrap();
    std::fs::write(package.path().join("lone.rsdl"), LONE).unwrap();
    std::fs::write(
        package.path().join("ridl.toml"),
        "[package]\nname = \"solo\"\nversion = \"1.0.0\"\n",
    )
    .unwrap();
    let written = tempfile::tempdir().unwrap();
    let (code, stderr) = build(package.path(), written.path(), "deployment");
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(
        files_ending(written.path(), deployment::FILE_SUFFIX),
        ["solo.lab.deployment.binfb"]
    );

    let alone = tempfile::tempdir().unwrap();
    let file = alone.path().join("lone.rsdl");
    std::fs::write(&file, LONE).unwrap();
    let out = tempfile::tempdir().unwrap();
    let (code, stderr) = build(&file, out.path(), "deployment");
    assert_eq!(code, 0, "{stderr}");
    assert!(files_ending(out.path(), deployment::FILE_SUFFIX).is_empty());
}

/// MANI-006: a unit whose package name starts with a Windows device name stops
/// the build, because its artifact file names would be reserved on Windows.
#[test]
fn a_device_name_package_stops_the_build_and_writes_no_descriptor() {
    let package = tempfile::tempdir().unwrap();
    std::fs::write(
        package.path().join("lone.rsdl"),
        LONE.replace("package solo", "package con.x"),
    )
    .unwrap();
    std::fs::write(package.path().join("lamp.ridl"), documented("con.x")).unwrap();
    std::fs::write(
        package.path().join("ridl.toml"),
        "[package]\nname = \"con.x\"\nversion = \"1.0.0\"\n",
    )
    .unwrap();
    let out = tempfile::tempdir().unwrap();
    let (code, stderr) = build(package.path(), out.path(), "deployment,catalog");
    assert_eq!(code, 1, "{stderr}");
    assert!(stderr.contains("MANI-006"), "{stderr}");
    assert!(stderr.contains("error"), "{stderr}");
    assert!(files_ending(out.path(), ".binfb").is_empty(), "{stderr}");
}

/// A documented one-interface source, so that a catalog is written for it.
fn documented(package: &str) -> String {
    format!(
        "package {package}\n\n/// A level.\ntype Level: integer [0..100]\n\n\
         /// The lamp.\ninterface Lamp {{\n  /// The level.\n  signal level: Level @10ms\n}}\n"
    )
}

/// The same rule applies to a single source file, which has no manifest.
#[test]
fn a_device_name_package_in_a_single_file_writes_no_artifact() {
    let alone = tempfile::tempdir().unwrap();
    let file = alone.path().join("sample.ridl");
    std::fs::write(&file, documented("con.x")).unwrap();
    let out = tempfile::tempdir().unwrap();
    let (code, stderr) = build(&file, out.path(), "catalog");
    assert_eq!(code, 1, "{stderr}");
    assert!(stderr.contains("MANI-006"), "{stderr}");
    assert!(std::fs::read_dir(out.path()).unwrap().next().is_none());

    // Control: the same source under a name whose device name is not first
    // writes its catalog, so the empty output above can fail.
    std::fs::write(&file, documented("x.con")).unwrap();
    let control = tempfile::tempdir().unwrap();
    let (code, stderr) = build(&file, control.path(), "catalog");
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(
        files_ending(control.path(), ".binfb"),
        ["x.con.catalog.binfb"]
    );
}

#[test]
fn a_system_whose_service_nests_writes_a_deployment_descriptor() {
    let out = tempfile::tempdir().unwrap();
    let (code, stderr) = build(&nested_system(), out.path(), "deployment");
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(
        files_ending(out.path(), deployment::FILE_SUFFIX),
        ["app.bench.deployment.binfb"]
    );

    let bytes = std::fs::read(out.path().join("app.bench.deployment.binfb")).unwrap();
    let view = deployment::verify(&bytes).expect("the descriptor verifies");
    let json = deployment::to_json(view).expect("the descriptor prints");
    // (outer, member, index) of the instance rows.
    type Nested<'a> = (u64, &'a str, u64);
    let rows: Vec<(u64, &str, Option<Nested>)> = json["interfaces"]
        .as_array()
        .unwrap()
        .iter()
        .map(|interface| {
            let nested = &interface["nested_in"];
            (
                interface["number"].as_u64().unwrap(),
                interface["name"].as_str().unwrap(),
                nested.is_object().then(|| {
                    (
                        nested["outer"].as_u64().unwrap(),
                        nested["member"].as_str().unwrap(),
                        nested["index"].as_u64().unwrap(),
                    )
                }),
            )
        })
        .collect();
    assert_eq!(
        rows,
        [
            (1, "Screen", None),
            (2, "Screen.slots.0", Some((1, "slots", 0))),
            (3, "Screen.slots.1", Some((1, "slots", 1))),
        ]
    );

    let panel = json["instances"]
        .as_array()
        .unwrap()
        .iter()
        .find(|instance| instance["component"] == "app.Panel")
        .expect("the Panel instance is described");
    let offered: Vec<u64> = panel["offers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|key| key["number"].as_u64().unwrap())
        .collect();
    assert_eq!(offered, [1, 2, 3]);
}

/// An inline service that nests one member by name and one as an array.
/// The names of its rows come from the catalog (`service:app.Doors...`), not
/// from the name of the outer row (`app.Doors`).
#[test]
fn an_inline_service_that_nests_keeps_the_catalog_names_of_its_rows() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("ridl.toml"),
        "[package]\nname = \"app\"\nversion = \"1.0.0\"\n\n[lints]\nmissing-docs = \"allow\"\n",
    )
    .unwrap();
    std::fs::write(
        dir.path().join("doors.ridl"),
        "package app\n\ntype Level: integer [0..100]\n\ninterface Widget {\n  signal level: Level @[100ms..1s]\n}\n\n\
         service Doors {\n  left : Widget\n  slots : [Widget; 2]\n}\n",
    )
    .unwrap();
    std::fs::write(
        dir.path().join("system.rsdl"),
        "package app\n\nsystem Vehicle { Panel }\n\ncomponent Panel { offers Doors }\n\n\
         deployment Bench for Vehicle {\n  machine Hpc { Panel }\n}\n",
    )
    .unwrap();
    let out = tempfile::tempdir().unwrap();
    let (code, stderr) = build(dir.path(), out.path(), "deployment");
    assert_eq!(code, 0, "{stderr}");
    let bytes = std::fs::read(out.path().join("app.bench.deployment.binfb")).unwrap();
    let json = deployment::to_json(deployment::verify(&bytes).unwrap()).unwrap();
    let rows: Vec<(&str, &str, Option<u64>)> = json["interfaces"]
        .as_array()
        .unwrap()
        .iter()
        .map(|interface| {
            let nested = &interface["nested_in"];
            (
                interface["name"].as_str().unwrap(),
                nested["member"].as_str().unwrap_or(""),
                nested["index"].as_u64(),
            )
        })
        .collect();
    let named: Vec<&(&str, &str, Option<u64>)> =
        rows.iter().filter(|row| !row.1.is_empty()).collect();
    assert_eq!(named.len(), 3, "{rows:?}");
    assert_eq!(*named[0], ("service:app.Doors.left", "left", None));
    assert_eq!(*named[1], ("service:app.Doors.slots.0", "slots", Some(0)));
    assert_eq!(*named[2], ("service:app.Doors.slots.1", "slots", Some(1)));
}

/// The codegen request of a nested unit that has a deployment lists the outer
/// interface in its `Region` and in the `offers` of its provider, and no
/// instance of the nested member in either.
#[test]
fn the_request_of_a_nested_system_lists_the_outer_interface_in_its_region() {
    let out = tempfile::tempdir().unwrap();
    let (code, stderr) = build(&nested_system(), out.path(), "codegen-request");
    assert_eq!(code, 0, "{stderr}");
    let text = std::fs::read_to_string(out.path().join("app.codegen-request.json")).unwrap();
    let request: serde_json::Value = serde_json::from_str(&text).unwrap();
    let regions = request["deployment"]["regions"].as_array().unwrap();
    assert_eq!(regions.len(), 1, "{regions:?}");
    let names: Vec<&str> = regions[0]["interfaces"]
        .as_array()
        .unwrap()
        .iter()
        .map(|interface| interface["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["Screen"]);
    let offers: Vec<&serde_json::Value> = request["deployment"]["instances"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|instance| instance["offers"].as_array().unwrap())
        .collect();
    assert_eq!(offers.len(), 1, "{offers:?}");
    assert_eq!(offers[0]["number"], 1, "{offers:?}");
    assert_eq!(offers[0]["name"], "Screen", "{offers:?}");
}

/// A TypeScript emit beside a deployment emit writes both, for a system whose
/// service nests an interface.
#[test]
fn a_typescript_emit_beside_a_deployment_writes_both() {
    let out = tempfile::tempdir().unwrap();
    let (code, stderr) = build(&nested_system(), out.path(), "deployment,typescript");
    assert_eq!(code, 0, "{stderr}");
    assert!(!stderr.contains("RIDL-167"), "{stderr}");
    assert_eq!(files_ending(out.path(), ".deployment.binfb").len(), 1);
    assert!(files_ending(out.path(), ".ts").contains(&"app.ts".to_owned()));
}

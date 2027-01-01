use ridl_diff::{Category, UnitVerdicts, Verdict, diff_sets};
use ridl_ir::{
    catalog_hash::{catalog_hash, interface_hash, reduced_unit},
    v2::{self, Package},
};
use std::fs;

fn compile(imports: &str, body: &str) -> Vec<Package> {
    fixture(imports, body, false)
}

fn fixture(imports: &str, body: &str, invalid: bool) -> Vec<Package> {
    let root = std::env::temp_dir().join(format!(
        "contract-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("ridl.toml"),
        r#"[workspace]
members = ["a","b","u","result"]
"#,
    )
    .unwrap();
    let app = format!("import t.a.Count\n{imports}\ninterface Api {{ {body} }}");
    let packages = [
        (
            "a",
            "t.a",
            "type Count: integer [0..100]\nconst limit: Count = 10\nconst MAX_LEVEL: Count = 10\nenum Mode { OFF = 0 ON = 1 }",
        ),
        (
            "b",
            "t.b",
            "import t.a.Count\nconst limit: Count = 20\nconst LIMIT: Count = 20\nenum Mode { OFF = 0 ON = 1 }",
        ),
        (
            "result",
            "result",
            "import t.a.Count\nconst min: Count = 10",
        ),
        ("u", "u", app.as_str()),
    ];
    for (dir, name, source) in packages {
        let path = root.join(dir);
        fs::create_dir_all(&path).unwrap();
        fs::write(
            path.join("ridl.toml"),
            format!("[package]\nname = \"{name}\"\nversion = \"1.0.0\"\n"),
        )
        .unwrap();
        fs::write(path.join("api.ridl"), format!("package {name}\n{source}\n")).unwrap();
    }
    let output = ridlc::compile_workspace(&mut ridl_core::RidlDatabase::default(), &root).unwrap();
    fs::remove_dir_all(root).unwrap();
    let errors: Vec<_> = output
        .diagnostics
        .iter()
        .filter(|d| d.severity == ridl_core::diag::Severity::Error)
        .collect();
    assert_eq!(!errors.is_empty(), invalid, "{errors:?}");
    ["u", "t.a", "t.b", "result"]
        .map(|name| {
            output
                .checked
                .iter()
                .find(|p| p.ir.name == name)
                .unwrap()
                .ir
                .clone()
        })
        .to_vec()
}

fn command(import: &str, expr: &str) -> Vec<Package> {
    compile(
        import,
        &format!("command set(level: Count) [require {expr}] @[..50ms]"),
    )
}

fn hashes(p: &[Package]) -> ([u8; 32], [u8; 32]) {
    let all = p.iter().collect::<Vec<_>>();
    (
        catalog_hash("u", &all),
        interface_hash(&p[0], &p[0].shapes().next().unwrap(), &all),
    )
}

fn changed(a: &[Package], b: &[Package]) {
    assert_ne!(hashes(a).0, hashes(b).0);
    assert_ne!(hashes(a).1, hashes(b).1);
}

fn breaking(a: &[Package], b: &[Package]) {
    assert!(
        diff_sets(a, b)
            .changes
            .iter()
            .any(|c| c.category == Category::ContractChanged && c.verdict == Verdict::Breaking)
    );
}

fn legacy(p: &[Package]) -> Vec<Package> {
    let mut old = p.to_vec();
    let json = v2::to_json_pretty(&old[0]).unwrap();
    let mut value: serde_json::Value = serde_json::from_str(&json).unwrap();
    fn strip(v: &mut serde_json::Value) {
        match v {
            serde_json::Value::Object(o) => {
                o.remove("tree");
                for child in o.values_mut() {
                    strip(child)
                }
            }
            serde_json::Value::Array(a) => a.iter_mut().for_each(strip),
            _ => {}
        }
    }
    strip(&mut value);
    old[0] = v2::from_json(&value.to_string()).unwrap();
    assert_eq!(v2::from_binary(&v2::to_binary(&old[0])).unwrap(), old[0]);
    old
}

#[test]
fn aliases_and_targets() {
    let a = command("import t.a.limit as cap", "level <= cap");
    let mut edit = a.clone();
    let Some(v2::decl::Kind::ConstDef(limit)) = &mut edit[1]
        .decls
        .iter_mut()
        .find(|d| d.name == "limit")
        .unwrap()
        .kind
    else {
        panic!()
    };
    limit.value = "11".into();
    changed(&a, &edit);
    let alias = command("import t.a.limit as bound", "level <= bound");
    assert_eq!(hashes(&a), hashes(&alias));
    breaking(&a, &alias);
    let a = command("import t.a.limit", "level <= limit");
    let b = command("import t.b.limit", "level <= limit");
    changed(&a, &b);
    breaking(&a, &b);
    let mut edit = a.clone();
    edit[2].decls.clear();
    assert_eq!(hashes(&a), hashes(&edit));
}

#[test]
fn enum_targets() {
    let a = command("import t.a.Mode as State", "State.ON != State.OFF");
    let mut edit = a.clone();
    let Some(v2::decl::Kind::EnumDef(mode)) = &mut edit[1]
        .decls
        .iter_mut()
        .find(|d| d.name == "Mode")
        .unwrap()
        .kind
    else {
        panic!()
    };
    mode.open = true;
    changed(&a, &edit);
    let reduced = reduced_unit("u", &a.iter().collect::<Vec<_>>());
    assert!(
        v2::to_json_pretty(&reduced)
            .unwrap()
            .contains("@{t.a.Mode}.ON != @{t.a.Mode}.OFF")
    );
    let b = command("import t.b.Mode as State", "State.ON != State.OFF");
    changed(&a, &b);
    breaking(&a, &b);
}

#[test]
fn exchange() {
    let pair = |first, second| {
        let mut p = command(first, "level <= limit");
        let mut q = command(second, "level <= limit").remove(0);
        p[0].name = "u.p".into();
        q.name = "u.q".into();
        p.push(q);
        p
    };
    let a = "import t.a.limit";
    let b = "import t.b.limit";
    let x = pair(a, b);
    let y = pair(b, a);
    assert_ne!(hashes(&x).0, hashes(&y).0);
    breaking(&x, &y);
}

#[test]
fn snapshots() {
    for (import, expr) in [
        ("const LOCAL: Count = 10", "level <= LOCAL"),
        ("import t.a.MAX_LEVEL", "level <= MAX_LEVEL"),
        ("import t.a.limit", "level <= limit"),
    ] {
        let p = command(import, expr);
        let old = legacy(&p);
        let expected = match expr {
            "level <= LOCAL" => [
                156, 203, 55, 107, 65, 207, 153, 67, 151, 180, 203, 24, 119, 138, 160, 68, 154,
                156, 109, 92, 187, 33, 71, 41, 41, 6, 225, 212, 208, 16, 99, 163,
            ],
            "level <= MAX_LEVEL" => [
                97, 198, 96, 206, 48, 120, 170, 96, 219, 229, 166, 147, 74, 63, 249, 49, 149, 189,
                20, 118, 89, 28, 150, 203, 163, 152, 1, 232, 150, 35, 58, 165,
            ],
            "level <= limit" => [
                151, 221, 238, 221, 254, 1, 248, 194, 129, 218, 149, 157, 171, 198, 107, 177, 159,
                71, 117, 156, 141, 246, 177, 170, 165, 105, 153, 11, 69, 60, 169, 139,
            ],
            _ => unreachable!(),
        };
        assert_eq!(hashes(&old).0, expected);
        if import.starts_with("const") {
            assert_eq!(hashes(&p), hashes(&old));
        }
        let report = diff_sets(&old, &p);
        assert!(report.changes.is_empty());
        if expr.contains("MAX_LEVEL") {
            assert_eq!(
                hashes(&p).0,
                [
                    144, 27, 106, 164, 100, 201, 120, 69, 94, 121, 17, 41, 208, 212, 167, 85, 78,
                    46, 253, 179, 120, 253, 206, 69, 149, 27, 252, 224, 226, 17, 80, 221
                ]
            );
        }
        assert_eq!(
            UnitVerdicts::new(&report, &old, &p).history_verdict("u"),
            if import.starts_with("const") {
                Verdict::Identical
            } else {
                Verdict::Breaking
            }
        );
    }
}

#[test]
fn old_alias() {
    let a = legacy(&command("import t.a.MAX_LEVEL as LIMIT", "level <= LIMIT"));
    let b = command("import t.b.LIMIT", "level <= LIMIT");
    changed(&a, &b);
    let report = diff_sets(&a, &b);
    assert!(report.changes.is_empty());
    assert_eq!(
        UnitVerdicts::new(&report, &a, &b).history_verdict("u"),
        Verdict::Breaking
    );
}

#[test]
fn structure() {
    for expr in [
        "(level + 1) * 2 % 3 / 4 - -5 >= 0 && !false || true",
        &vec!["true"; 128].join(" || "),
    ] {
        let p = command("", expr);
        let json = v2::to_json_pretty(&p[0]).unwrap();
        assert!(json.contains("\"tree\""));
        assert_eq!(v2::from_json(&json).unwrap(), p[0]);
        let Some(v2::decl::Kind::CommandDef(c)) =
            &p[0].shapes().next().unwrap().interface.interactions[0].kind
        else {
            panic!()
        };
        let tree = c.contracts[0].tree.as_ref().unwrap();
        let decoded = v2::from_binary(&v2::to_binary(&p[0]));
        if expr.starts_with('(') {
            assert_eq!(decoded.unwrap(), p[0]);
            assert_eq!(
                tree.nodes().map(|n| n.token.as_str()).collect::<Vec<_>>(),
                [
                    "||", "&&", ">=", "-", "/", "%", "*", "+", "level", "1", "2", "3", "4", "-",
                    "5", "0", "!", "false", "true"
                ]
            );
        } else {
            // The binary reader has a separate limit of 100 messages (IR §5).
            assert!(decoded.is_err());
            assert_eq!(
                std::iter::successors(Some(tree), |n| n.operands.first()).count(),
                128
            );
        }
        for n in tree.nodes() {
            assert!(c.contracts[0].source[n.offset as usize..].starts_with(&n.token));
        }
    }
}

#[test]
fn locals() {
    let p = compile(
        "",
        "signal limit: Count @10ms command set(min: Count) [require min <= limit] @[..50ms]",
    );
    let reduced = reduced_unit("u", &p.iter().collect::<Vec<_>>());
    assert_eq!(reduced.decls.len(), 1);
    assert!(
        v2::to_json_pretty(&reduced)
            .unwrap()
            .contains("min <= limit")
    );
    let old = legacy(&p);
    changed(&old, &p);
    let report = diff_sets(&old, &p);
    assert!(report.changes.is_empty());
    assert_eq!(
        UnitVerdicts::new(&report, &old, &p).history_verdict("u"),
        Verdict::Breaking
    );
}

#[test]
fn markers() {
    let query = |expr: &str| {
        compile(
            "import result.min",
            &format!("query bounds(): (min: Count, max: Count) [ensure {expr}] @[..50ms]"),
        )
    };
    let a = query("result.min <= min");
    let b = query("min <= result.min");
    changed(&a, &b);
    let reduced = reduced_unit("u", &a.iter().collect::<Vec<_>>());
    assert!(
        v2::to_json_pretty(&reduced)
            .unwrap()
            .contains("result.min <= @{result.min}")
    );
}

#[test]
fn shadow() {
    let a = command("import t.a.limit", "level <= limit");
    let b = compile(
        "import t.a.limit",
        "command set(level: Count) [require level <= limit] @[..50ms] signal limit: Count @10ms",
    );
    breaking(&a, &b);
    let old = legacy(&a);
    let report = diff_sets(&old, &b);
    assert_eq!(
        UnitVerdicts::new(&report, &old, &b).history_verdict("u"),
        Verdict::Breaking
    );
}

#[test]
fn literal_and_name_offsets() {
    // Strings parse as literals but have no comparable domain. Inspect
    // partial IR so this test also checks the position after a quoted marker.
    let p = fixture(
        "import t.a.limit",
        r#"command set(level: Count) [require "@{min}" == "limit" && level <= limit] @[..50ms]"#,
        true,
    );
    let reduced = reduced_unit("u", &p.iter().collect::<Vec<_>>());
    assert!(!reduced.decls.iter().any(|d| d.name == "result.min"));
    let Some(v2::decl::Kind::CommandDef(c)) =
        &reduced.shapes().next().unwrap().interface.interactions[0].kind
    else {
        panic!()
    };
    assert_eq!(
        c.contracts[0].source,
        r#""@{min}" == "limit" && level <= @{t.a.limit}"#
    );
}

#[test]
fn newly_local_binding() {
    let a = legacy(&command("import t.a.MAX_LEVEL as LIMIT", "level <= LIMIT"));
    let b = command("const LIMIT: Count = 20", "level <= LIMIT");
    changed(&a, &b);
    let report = diff_sets(&a, &b);
    assert_eq!(
        UnitVerdicts::new(&report, &a, &b).history_verdict("u"),
        Verdict::Breaking
    );
    assert_eq!(
        UnitVerdicts::new(&diff_sets(&b, &a), &b, &a).history_verdict("u"),
        Verdict::Breaking
    );
}

#[test]
fn remote_context_includes_clause_only_dependencies() {
    let p = command("import t.b.limit as cap", "level <= cap");
    assert!(v2::referenced_packages(&p[0]).contains("t.b"));
    assert!(!v2::referenced_packages(&legacy(&p)[0]).contains("t.b"));
}

#[test]
fn legacy_local_binding_survives_an_unrelated_append() {
    let local = "const LOCAL: Count = 10";
    let old = legacy(&command(local, "level <= LOCAL"));
    let new = compile(
        "type Extra: integer [0..5]\nconst LOCAL: Count = 10",
        "command set(level: Count) [require level <= LOCAL] @[..50ms] signal extra: Extra @10ms",
    );
    let report = diff_sets(&old, &new);
    let verdicts = UnitVerdicts::new(&report, &old, &new);
    assert_eq!(verdicts.verdict("u"), Verdict::Compatible);
    assert_eq!(verdicts.history_verdict("u"), Verdict::Compatible);
}

/// `signal_refs` is recorded with and without a tree, so a signal that takes
/// the name of a constant is proved against an older snapshot too.
#[test]
fn a_signal_that_hides_a_constant_is_breaking_against_an_older_snapshot() {
    let clause = "command set(level: Count) [require level <= limit] @[..50ms]";
    let constant = legacy(&compile("import t.a.limit", clause));
    let signal = compile("", &format!("{clause} signal limit: Count @10ms"));
    breaking(&constant, &signal);
}

/// An interface that moves to another package of its unit keeps its number and
/// is compatible, so its clauses are compared with the older snapshot's too.
#[test]
fn an_older_clause_is_uncertain_after_its_interface_moved() {
    let at = |mut packages: Vec<Package>, name: &str, other: &str| {
        let holder = &mut packages[0];
        holder.name = name.to_string();
        holder.unit = "u".to_string();
        holder.interfaces[0].number = 1;
        holder.interfaces[0].provisional = false;
        packages.push(Package {
            name: other.to_string(),
            unit: "u".to_string(),
            ..Package::default()
        });
        packages
    };
    let old = command("import t.a.MAX_LEVEL as LIMIT", "level <= LIMIT");
    let old = at(legacy(&old), "u", "u.q");
    let new = at(command("import t.b.LIMIT", "level <= LIMIT"), "u.q", "u");
    let report = diff_sets(&old, &new);
    assert_eq!(report.verdict, Verdict::Compatible, "{report:?}");
    let verdicts = UnitVerdicts::new(&report, &old, &new);
    assert_eq!(verdicts.history_verdict("u"), Verdict::Breaking);
}

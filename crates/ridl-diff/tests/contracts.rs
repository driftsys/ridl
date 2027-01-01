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
    source(&format!("{imports}\ninterface Api {{ {body} }}"), invalid)
}

/// The body of an inline service.
fn inline(imports: &str, body: &str) -> Vec<Package> {
    source(&format!("{imports}\nservice Api {{ {body} }}"), false)
}

fn source(body: &str, invalid: bool) -> Vec<Package> {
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
    let app = format!("import t.a.Count\n{body}");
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

/// No other package declares `BOUND`, and `u` declares an unrelated constant, so
/// only the name itself shows that the older text did not mean a local constant.
#[test]
fn newly_local_binding() {
    let other = "const OTHER: Count = 5";
    let a = command(
        &format!("import t.a.MAX_LEVEL as BOUND\n{other}"),
        "level <= BOUND",
    );
    let b = command(
        &format!("const BOUND: Count = 20\n{other}"),
        "level <= BOUND",
    );
    for (old, new) in [(legacy(&a), b.clone()), (b, legacy(&a))] {
        changed(&old, &new);
        assert_eq!(history(&old, &new), Verdict::Breaking);
    }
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

/// The packages with `from` written as `to` in every string of the IR.
fn renamed(packages: &[Package], from: &str, to: &str) -> Vec<Package> {
    let rename = |p| v2::from_json(&v2::to_json_pretty(p).unwrap().replace(from, to)).unwrap();
    packages.iter().map(rename).collect()
}

/// The first package under the name `name` in the unit `u`, with its interface
/// at the frozen number `number`.
fn held(mut packages: Vec<Package>, name: &str, number: u32) -> Vec<Package> {
    let holder = &mut packages[0];
    holder.name = name.to_string();
    holder.unit = "u".to_string();
    holder.interfaces[0].number = number;
    holder.interfaces[0].provisional = false;
    packages
}

fn history(old: &[Package], new: &[Package]) -> Verdict {
    UnitVerdicts::new(&diff_sets(old, new), old, new).history_verdict("u")
}

/// An interface that moves to another package of its unit keeps its number and
/// is compatible, so its clauses are compared with the older snapshot's too.
/// The constant `CEILING` of the package it left does not prove what `LIMIT`
/// meant there.
#[test]
fn an_older_clause_is_uncertain_after_its_interface_moved() {
    let ceiling = Package {
        name: "u".to_string(),
        unit: "u".to_string(),
        ..renamed(&command("const CEILING: Count = 5", "true"), "Api", "Other").remove(0)
    };
    let mut old = legacy(&command("import t.a.MAX_LEVEL as LIMIT", "level <= LIMIT"));
    old[0].decls = ceiling.decls.clone();
    let old = held(old, "u", 1);
    let imported = command("import t.b.LIMIT", "level <= LIMIT");
    for new in [
        imported.clone(),
        renamed(&imported, "t.b.LIMIT", "u.CEILING"),
    ] {
        let mut new = held(new, "u.q", 1);
        new.push(Package {
            interfaces: Vec::new(),
            ..ceiling.clone()
        });
        assert_eq!(diff_sets(&old, &new).verdict, Verdict::Compatible);
        assert_eq!(history(&old, &new), Verdict::Breaking);
    }
}

/// The interface moves and now reads the constant of its new package. The
/// package it left declares a constant of the same name, which is another one
/// and which an interface that stayed still reads.
#[test]
fn an_older_clause_is_uncertain_when_the_new_package_declares_the_name() {
    let body = "command set(level: Count) [require level <= LIMIT] @[..50ms]";
    let old = compile("const LIMIT: Count = 10", body);
    let stayed = held(renamed(&old, "Api", "Stayed"), "u", 2).remove(0);
    let mut before = held(legacy(&old), "u", 1);
    let other = legacy(std::slice::from_ref(&stayed)).remove(0);
    before[0].interfaces.extend(other.interfaces);
    let after = compile("const LIMIT: Count = 20", body);
    let mut after = held(renamed(&after, "u.LIMIT", "u.q.LIMIT"), "u.q", 1);
    after.push(stayed);
    assert_eq!(diff_sets(&before, &after).verdict, Verdict::Compatible);
    assert_eq!(history(&before, &after), Verdict::Breaking);
}

/// Two packages of one unit can each declare an interface of one name. Each is
/// compared with its own earlier body.
#[test]
fn interfaces_of_one_name_in_two_packages_keep_their_history() {
    let unit = |clause: &str| {
        let body = format!("command set(level: Count) [require level <= LOCAL] @[..50ms]{clause}");
        let one = compile("const LOCAL: Count = 10", &body);
        let mut all = held(renamed(&one, "u.LOCAL", "u.p.LOCAL"), "u.p", 1);
        all.push(held(renamed(&one, "u.LOCAL", "u.q.LOCAL"), "u.q", 2).remove(0));
        all
    };
    let mut old = legacy(&unit(""));
    old[4] = legacy(&old[4..])[0].clone();
    let new = unit(" signal more: Count @10ms");
    assert_eq!(history(&old, &new), Verdict::Compatible);
}

/// `signal_refs` holds the interface name. A compatible rename keeps the clause.
#[test]
fn a_renamed_interface_keeps_a_clause_that_reads_a_signal() {
    let body =
        "signal speed: Count @10ms command set(level: Count) [require level <= speed] @[..50ms]";
    let old = held(compile("", body), "u", 1);
    let new = renamed(&old, "Api", "Control");
    for old in [old.clone(), legacy(&old)] {
        let report = diff_sets(&old, &new);
        assert_eq!(report.verdict, Verdict::Compatible, "{report:?}");
        assert!(
            report
                .changes
                .iter()
                .all(|c| c.category != Category::ContractChanged)
        );
        assert_eq!(history(&old, &new), Verdict::Compatible);
    }
}

/// A query and an inline service carry clauses as a command of an interface does.
#[test]
fn clauses_of_a_query_and_of_an_inline_service() {
    let set = "command set(level: Count) [require level <= LIMIT] @[..50ms]";
    let get = "query get(level: Count): Count [require level <= LIMIT] @[..50ms]";
    let (from, to) = ("import t.a.MAX_LEVEL as LIMIT", "import t.b.LIMIT");
    for build in [compile, inline] {
        for body in [set, get] {
            let (old, new) = (build(from, body), build(to, body));
            changed(&old, &new);
            breaking(&old, &new);
            assert!(v2::referenced_packages(&new[0]).contains("t.b"));
            let report = diff_sets(&old, &new);
            let change = &report.changes[0];
            let meaning = |text: &Option<String>| text.clone().unwrap();
            assert!(meaning(&change.before).contains("LIMIT is t.a.MAX_LEVEL"));
            assert!(meaning(&change.after).contains("LIMIT is t.b.LIMIT"));
            let old = legacy(&old);
            assert_eq!(diff_sets(&old, &new).verdict, Verdict::Identical);
            assert_eq!(history(&old, &new), Verdict::Breaking);
            assert_eq!(history(&new, &old), Verdict::Breaking);
        }
    }
}

/// A postcondition that becomes a precondition is breaking with the same text.
#[test]
fn an_ensure_that_becomes_a_require_is_breaking() {
    let query = |kind: &str| {
        compile(
            "",
            &format!("query get(level: Count): Count [{kind} level <= 10] @[..50ms]"),
        )
    };
    breaking(&query("ensure"), &query("require"));
}

/// A name of another package of the same unit is marked too: the catalog hash
/// covers the whole unit, so exchanged imports must move it.
#[test]
fn exchanged_imports_inside_one_unit_move_the_catalog_hash() {
    let pair = |first: &str, second: &str| {
        let mut all = held(command(first, "level <= limit"), "u.p", 1);
        all.push(held(command(second, "level <= limit"), "u.q", 2).remove(0));
        let mut all = renamed(&renamed(&all, "t.a", "u.a"), "t.b", "u.b");
        all.iter_mut().for_each(|p| p.unit = "u".to_string());
        all
    };
    let (a, b) = ("import t.a.limit", "import t.b.limit");
    assert_ne!(hashes(&pair(a, b)).0, hashes(&pair(b, a)).0);
}

/// A remote declaration that only a clause names is judged as a used type is.
#[test]
fn a_remote_declaration_that_a_clause_names_is_compared() {
    for (import, expr, from, to) in [
        (
            "import t.b.LIMIT",
            "require level <= LIMIT",
            "\"20\"",
            "\"5\"",
        ),
        (
            "import t.b.LIMIT as CAP",
            "require level <= CAP",
            "\"20\"",
            "\"5\"",
        ),
        (
            "import t.b.Mode",
            "require Mode.ON != Mode.OFF",
            "\"ON\"",
            "\"RUN\"",
        ),
        (
            "import t.b.LIMIT",
            "require level <= 50, require level <= LIMIT",
            "\"20\"",
            "\"5\"",
        ),
        (
            "import t.b.LIMIT\nimport t.a.MAX_LEVEL",
            "require level <= MAX_LEVEL && level <= LIMIT",
            "\"20\"",
            "\"5\"",
        ),
    ] {
        let clauses = format!("command set(level: Count) [{expr}] @[..50ms]");
        let old = compile(import, &clauses);
        let mut new = old.clone();
        new[2] = renamed(&old[2..3], from, to).remove(0);
        assert_ne!(old, new);
        let compare = |new: &[Package]| {
            let (old, new): (Vec<_>, Vec<_>) = (old.iter().collect(), new.iter().collect());
            let (report, issues) = ridl_diff::diff_refs_with_contexts_partial(
                &old[..1],
                &new[..1],
                &old[1..],
                &new[1..],
                &[],
            );
            assert!(issues.is_empty(), "{issues:?}");
            report
        };
        assert_eq!(compare(&old).verdict, Verdict::Identical);
        let report = compare(&new);
        assert_eq!(report.verdict, Verdict::Breaking, "{import}");
        assert!(
            report.changes.iter().all(|c| c.path == "u/Api/set"),
            "{report:?}"
        );
    }
}

/// A local enum keeps the history of an older snapshot, and so does a clause
/// next to another one of a different text.
#[test]
fn local_names_of_several_clauses_keep_an_older_history() {
    let body = "command set(level: Count) [require level <= LOCAL, require State.ON != State.OFF] @[..50ms]";
    let imports = "const LOCAL: Count = 10\nenum State { OFF = 0 ON = 1 }";
    let old = legacy(&compile(imports, body));
    let new = compile(imports, &format!("{body} signal more: Count @10ms"));
    assert_eq!(history(&old, &new), Verdict::Compatible);
}

/// A tree that does not describe its text is hashed, not dropped.
#[test]
fn a_tree_with_a_wrong_offset_still_moves_the_hash() {
    for offset in [0, 999] {
        let wrong = |import: &str| {
            let mut p = command(import, "level <= limit");
            let Some(v2::decl::Kind::CommandDef(c)) = &mut p[0].interfaces[0].interactions[0].kind
            else {
                panic!()
            };
            c.contracts[0].tree.as_mut().unwrap().operands[1].offset = offset;
            let reduced = reduced_unit("u", &p.iter().collect::<Vec<_>>());
            reduced.interfaces
        };
        assert_ne!(wrong("import t.a.limit"), wrong("import t.b.limit"));
    }
}

/// A tuple field spelled like a constant names no declaration.
#[test]
fn a_tuple_field_spelled_like_a_constant_reaches_nothing() {
    let p = compile(
        "const min: Count = 3",
        "query bounds(): (min: Count, max: Count) [ensure result.min < result.max] @[..50ms]",
    );
    let reduced = reduced_unit("u", &p.iter().collect::<Vec<_>>());
    assert!(reduced.decls.iter().all(|d| d.name != "u.min"));
}

/// The longest chain of operators that the binary reader accepts (IR §5).
#[test]
fn the_longest_operator_chain_that_the_binary_reader_accepts() {
    for (build, longest) in [
        (compile as fn(&str, &str) -> Vec<Package>, 95),
        (inline, 93),
    ] {
        let reads = |operators: usize| {
            let expr = vec!["true"; operators + 1].join(" || ");
            let p = build(
                "",
                &format!("command set(level: Count) [require {expr}] @[..50ms]"),
            );
            v2::from_binary(&v2::to_binary(&p[0])).is_ok()
        };
        assert!(reads(longest));
        assert!(!reads(longest + 1));
    }
}

/// One unproved clause restarts the history, also after a proved clause, a
/// proved command, and an interface that is retired in the same change.
#[test]
fn an_unproved_clause_is_found_behind_proved_ones() {
    let imports = "import t.a.MAX_LEVEL";
    let set = "command set(level: Count) [require level <= MAX_LEVEL] @[..50ms]";
    for body in [
        "command set(level: Count) [require level <= 10, require level <= MAX_LEVEL] @[..50ms]",
        &format!("command first(level: Count) [require level <= 10] @[..50ms] {set}"),
    ] {
        let old = legacy(&compile(imports, body));
        let new = compile(imports, &format!("{body} signal more: Count @10ms"));
        assert_eq!(history(&old, &new), Verdict::Breaking);
    }
    let mut new = held(compile(imports, set), "u", 2);
    let mut old = legacy(&new);
    let mut gone = old[0].interfaces[0].clone();
    gone.name = "Gone".to_string();
    gone.number = 1;
    gone.interactions.clear();
    old[0].interfaces.insert(0, gone);
    new[0].retired.push(v2::RetiredInterface {
        name: "Gone".to_string(),
        number: 1,
    });
    assert_eq!(diff_sets(&old, &new).verdict, Verdict::Compatible);
    assert_eq!(history(&old, &new), Verdict::Breaking);
}

/// A clause that is added is a change of its own. It does not make the clauses
/// that stay uncertain.
#[test]
fn an_added_ensure_with_an_imported_name_keeps_an_older_history() {
    let query = |more: &str| {
        let body =
            format!("query get(level: Count): Count [require level <= LOCAL{more}] @[..50ms]");
        compile("import t.a.MAX_LEVEL\nconst LOCAL: Count = 5", &body)
    };
    let old = legacy(&query(""));
    let new = query(", ensure result <= MAX_LEVEL");
    assert_eq!(history(&old, &new), Verdict::Compatible);
}

/// Every snapshot records the parameters and the signals that a clause reads.
#[test]
fn a_parameter_or_another_signal_is_breaking_against_an_older_snapshot() {
    let clause = "[require level <= limit] @[..50ms]";
    let constant = compile(
        "import t.a.limit",
        &format!("command set(level: Count, other: Count) {clause}"),
    );
    let parameter = compile(
        "",
        &format!("command set(level: Count, limit: Count) {clause}"),
    );
    breaking(&legacy(&constant), &parameter);
    let reads = |constant: &str, signal: &str| {
        let body = format!("command set(level: Count) [require lo <= hi] @[..50ms] {signal}");
        compile(&format!("const {constant}: Count = 1"), &body)
    };
    let high = reads("lo", "signal hi: Count @10ms");
    breaking(
        &legacy(&high),
        &reads("hi", "reserved hi signal lo: Count @10ms"),
    );
}

/// An unproved clause in one unit leaves the history of another unit alone.
#[test]
fn an_unproved_clause_concerns_its_own_unit_only() {
    let pair = |import: &str| {
        let mut all = held(command(import, "level <= LIMIT"), "u", 1);
        let local = command("const LOCAL: Count = 5", "level <= LOCAL");
        let mut other = held(renamed(&local, "u.LOCAL", "v.LOCAL"), "v", 1).remove(0);
        other.unit = "v".to_string();
        all.push(other);
        all
    };
    let before = pair("import t.a.MAX_LEVEL as LIMIT");
    let mut old = legacy(&before);
    old[4] = legacy(&before[4..]).remove(0);
    let new = pair("import t.b.LIMIT");
    let report = diff_sets(&old, &new);
    let verdicts = UnitVerdicts::new(&report, &old, &new);
    assert_eq!(verdicts.history_verdict("u"), Verdict::Breaking);
    assert_eq!(verdicts.history_verdict("v"), Verdict::Identical);
}

/// The line of a changed binding says what each name meant and means.
#[test]
fn a_changed_binding_is_printed() {
    let clause = "[require level <= limit && Mode.ON != Mode.OFF] @[..50ms]";
    let constant = compile(
        "import t.a.limit\nimport t.a.Mode",
        &format!("command set(level: Count) {clause}"),
    );
    let signal = compile(
        "import t.a.Mode",
        &format!("command set(level: Count) {clause} signal limit: Count @10ms"),
    );
    let report = diff_sets(&constant, &signal);
    let change = report
        .changes
        .iter()
        .find(|c| c.category == Category::ContractChanged)
        .unwrap();
    let text = "[require level <= limit && Mode.ON != Mode.OFF] where level is a parameter";
    let side = |limit: &str| Some(format!("{text}, limit is {limit}, Mode is t.a.Mode"));
    assert_eq!(change.before, side("t.a.limit"));
    assert_eq!(change.after, side("a signal"));
}

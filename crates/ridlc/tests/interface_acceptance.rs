use ridl_descriptor::acceptance::{Verdict, decide};
use serde::Deserialize;
use std::collections::BTreeMap;

type Tree = BTreeMap<String, String>;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    format: u32,
    cases: Vec<Case>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    name: String,
    platform: Tree,
    app: Tree,
    uses: Vec<Usage>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Usage {
    name: String,
    role: String,
    expected: String,
}

fn compile(tree: Tree) -> Vec<u8> {
    let root = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    for (name, text) in tree {
        assert!(
            std::path::Path::new(&name)
                .components()
                .all(|part| matches!(part, std::path::Component::Normal(_)))
        );
        std::fs::create_dir_all(root.path().join(&name).parent().unwrap()).unwrap();
        std::fs::write(root.path().join(name), text).unwrap();
    }
    let run = ridlc::run_build(
        root.path(),
        out.path(),
        &[ridlc::Emit::Catalog],
        false.into(),
    )
    .unwrap();
    assert!(!run.has_error(), "{:?}", run.diagnostics);
    std::fs::read(out.path().join("demo.catalog.binfb")).unwrap()
}

#[test]
fn source_vectors() {
    let file: File =
        serde_json::from_str(include_str!("../../ridl-descriptor/vectors/sources.json")).unwrap();
    assert_eq!(file.format, 1);
    let mut errors = vec![];
    for case in file.cases {
        let platform = compile(case.platform);
        let app = compile(case.app);
        let platform = ridl_descriptor::verify(&platform).unwrap();
        let app = ridl_descriptor::verify(&app).unwrap();
        assert_eq!(platform.name().unwrap(), app.name().unwrap());
        assert_ne!(
            platform.hash().unwrap(),
            app.hash().unwrap(),
            "{}",
            case.name
        );
        let rows = app.interfaces().unwrap();
        for usage in case.uses {
            let row = rows
                .iter()
                .map(Result::unwrap)
                .find(|r| r.name().unwrap() == usage.name)
                .unwrap_or_else(|| panic!("missing {}", usage.name));
            let number = row.number().unwrap();
            if case.name == "retired" {
                assert!(
                    platform
                        .retired()
                        .unwrap()
                        .iter()
                        .any(|r| r.unwrap().number().unwrap() == number)
                );
            }
            let required = match usage.role.as_str() {
                "required" => true,
                "provided" | "both" | "unknown" => false,
                _ => panic!("invalid role"),
            };
            let hash = row.hash().unwrap().unwrap().try_into().unwrap();
            let actual = decide(
                platform,
                app.hash().unwrap().try_into().unwrap(),
                true,
                number,
                Some(hash),
                required,
            );
            let expected = match usage.expected.as_str() {
                "accepted" => Verdict::Accepted,
                "refused" => Verdict::Refused,
                _ => panic!("invalid verdict"),
            };
            if actual != expected {
                errors.push(format!(
                    "{} {}: {actual:?} expected {expected:?}",
                    case.name, usage.name
                ));
            }
        }
    }
    assert!(errors.is_empty(), "{errors:?}");
}

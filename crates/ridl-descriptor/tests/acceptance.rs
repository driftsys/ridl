use ridl_descriptor::{
    Catalog, EarlierCatalog, Interface, NestedOf, RetiredInterface, SCHEMA_VERSION,
    acceptance::{Verdict, decide},
    finish, verify,
};
use serde::Deserialize;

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
    platform: PlatformTable,
    app: AppTable,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AppTable {
    hash: u8,
    interfaces: Vec<App>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PlatformTable {
    hash: u8,
    interfaces: Vec<Platform>,
    retired: Vec<u32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Platform {
    number: u32,
    hash: Option<u8>,
    compatible: Vec<u8>,
    outer: Option<u32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct App {
    number: u32,
    hash: Option<u8>,
    role: Role,
    expected: Expected,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Role {
    Required,
    Provided,
    Both,
    Unknown,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Expected {
    Accepted,
    Refused,
    Whole,
}

const RULES: &str = include_str!("../vectors/rules.json");

#[test]
fn rejects_unrecognised_fields_and_roles() {
    let file: serde_json::Value = serde_json::from_str(RULES).unwrap();
    for (row, key) in [
        ("/cases/0/app/interfaces/0", "role"),
        ("/cases/0/app/interfaces/0", "extra"),
        ("/cases/0/app", "extra"),
        ("/cases/0/platform/interfaces/0", "extra"),
        ("/cases/0/platform", "extra"),
        ("/cases/0", "extra"),
        ("", "extra"),
    ] {
        let mut invalid = file.clone();
        invalid.pointer_mut(row).unwrap()[key] = "other".into();
        assert!(serde_json::from_value::<File>(invalid).is_err(), "{row}");
    }
}

#[test]
fn rule_vectors() {
    let file: File = serde_json::from_str(RULES).unwrap();
    assert_eq!(file.format, 1);
    let mut errors = vec![];
    for Case {
        name,
        platform,
        app,
    } in file.cases
    {
        let bytes = finish(&Catalog {
            version: SCHEMA_VERSION,
            hash: vec![platform.hash; 32],
            interfaces: platform
                .interfaces
                .into_iter()
                .map(|row| Interface {
                    number: row.number,
                    hash: row.hash.map(|h| vec![h; 32]),
                    compatible: Some(
                        row.compatible
                            .into_iter()
                            .map(|h| EarlierCatalog { hash: vec![h; 32] })
                            .collect(),
                    ),
                    nested_in: row.outer.map(|outer| {
                        Box::new(NestedOf {
                            outer,
                            ..Default::default()
                        })
                    }),
                    ..Default::default()
                })
                .collect(),
            retired: platform
                .retired
                .into_iter()
                .map(|number| RetiredInterface {
                    number,
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        });
        let catalog = verify(&bytes).unwrap();
        let hashes = app.interfaces.iter().any(|row| row.hash.is_some());
        for row in app.interfaces {
            let actual = decide(
                catalog,
                &[app.hash; 32],
                hashes,
                row.number,
                row.hash.map(|h| [h; 32]).as_ref(),
                matches!(row.role, Role::Required),
            );
            let expected = match row.expected {
                Expected::Accepted => Verdict::Accepted,
                Expected::Refused => Verdict::Refused,
                Expected::Whole => Verdict::WholeCatalog,
            };
            if actual != expected {
                errors.push(format!(
                    "{name} {}: {actual:?} expected {expected:?}",
                    row.number
                ));
            }
        }
    }
    assert!(errors.is_empty(), "{errors:?}");
}

//! The deployment verifier refuses what it cannot read, and the catalog
//! verifier refuses a deployment descriptor.

mod deployment_common;

use deployment_common::{catalog_bytes, deployment, valid, with_nested_instances};
use ridl_descriptor::deployment::{
    Attribute, AttributeValue, Deployment, FILE_IDENTIFIER, MAX_ATTRIBUTE_DEPTH, NestedOf,
    SCHEMA_VERSION, VerifyError, finish, verify,
};

#[test]
fn a_short_buffer_is_refused() {
    assert!(matches!(verify(&[0; 7]), Err(VerifyError::TooShort(7))));
}

#[test]
fn a_catalog_descriptor_is_refused() {
    let err = verify(&catalog_bytes()).unwrap_err();
    assert!(matches!(err, VerifyError::WrongIdentifier(id) if &id == b"RDLC"));
}

#[test]
fn a_wrong_version_is_refused() {
    let bytes = finish(&deployment(2, catalog_bytes()));
    assert!(matches!(verify(&bytes), Err(VerifyError::WrongVersion(2))));
}

#[test]
fn a_truncated_buffer_is_refused() {
    let bytes = finish(&valid());
    let cut = &bytes[..bytes.len() - 8];
    assert!(matches!(verify(cut), Err(VerifyError::Invalid(_))));
}

#[test]
fn an_embedded_catalog_that_is_not_a_catalog_is_refused() {
    let bytes = finish(&deployment(SCHEMA_VERSION, vec![0u8; 16]));
    match verify(&bytes) {
        Err(VerifyError::EmbeddedCatalog { catalog, source }) => {
            assert_eq!(catalog, "veh");
            assert!(matches!(
                *source,
                ridl_descriptor::VerifyError::WrongIdentifier(_)
            ));
        }
        other => panic!("expected an embedded catalog error, got {other:?}"),
    }
}

#[test]
fn a_stored_hash_that_differs_from_the_embedded_catalog_is_refused() {
    let mut owned = deployment(SCHEMA_VERSION, catalog_bytes());
    owned.catalogs[0].hash[0] ^= 1;
    match verify(&finish(&owned)) {
        Err(VerifyError::CatalogHashMismatch { catalog }) => assert_eq!(catalog, "veh"),
        other => panic!("expected a hash mismatch, got {other:?}"),
    }
}

#[test]
fn the_catalog_verifier_refuses_a_deployment_descriptor() {
    let bytes = finish(&valid());
    let err = ridl_descriptor::verify(&bytes).unwrap_err();
    assert!(matches!(err, ridl_descriptor::VerifyError::WrongIdentifier(id) if &id == b"RDLD"));
}

#[test]
fn the_foreign_identifier_message_names_rdld() {
    let message = verify(&catalog_bytes()).unwrap_err().to_string();
    assert!(message.contains("RDLD"), "{message}");
    assert!(message.contains("RDLC"), "{message}");
    assert_eq!(FILE_IDENTIFIER, *b"RDLD");
}

/// A value whose lists nest `levels` deep, the innermost being a scalar.
fn nested(levels: usize) -> AttributeValue {
    let mut value = AttributeValue {
        scalar: Some("leaf".to_owned()),
        list: None,
    };
    for _ in 1..levels {
        value = AttributeValue {
            scalar: None,
            list: Some(vec![value]),
        };
    }
    value
}

fn with_value(value: AttributeValue) -> Vec<u8> {
    let mut d = valid();
    d.attributes = vec![Attribute {
        ns: "rust".to_owned(),
        key: "k".to_owned(),
        value: Some(Box::new(value)),
    }];
    finish(&d)
}

#[test]
fn a_list_nested_at_the_limit_is_accepted() {
    verify(&with_value(nested(MAX_ATTRIBUTE_DEPTH))).expect("verifies");
}

#[test]
fn a_list_nested_one_level_past_the_limit_is_refused() {
    let bytes = with_value(nested(MAX_ATTRIBUTE_DEPTH + 1));
    assert!(matches!(verify(&bytes), Err(VerifyError::TooDeep)));
}

#[test]
fn a_value_with_both_scalar_and_list_is_refused() {
    let both = AttributeValue {
        scalar: Some("x".to_owned()),
        list: Some(vec![]),
    };
    assert!(matches!(
        verify(&with_value(both)),
        Err(VerifyError::MalformedAttributeValue)
    ));
}

#[test]
fn a_value_with_neither_scalar_nor_list_is_refused() {
    let neither = AttributeValue {
        scalar: None,
        list: None,
    };
    assert!(matches!(
        verify(&with_value(neither)),
        Err(VerifyError::MalformedAttributeValue)
    ));
}

/// A buffer whose lists share child tables: two levels of `fan` references to
/// one table each. The buffer is a few kilobytes, and an unbounded walk makes
/// `fan * fan` visits.
#[test]
fn lists_that_share_one_child_many_times_are_refused() {
    use planus::{Builder, Offset};
    use ridl_descriptor::deployment::{Deployment, EmbeddedCatalog};

    fn empty<T>() -> Vec<Offset<T>> {
        Vec::new()
    }

    let fan = 2_000;
    let mut builder = Builder::new();
    let leaf = AttributeValue::create(
        &mut builder,
        Some("leaf"),
        None::<Vec<Offset<AttributeValue>>>,
    );
    let middle = AttributeValue::create(&mut builder, None::<&str>, Some(vec![leaf; fan]));
    let top = AttributeValue::create(&mut builder, None::<&str>, Some(vec![middle; fan]));
    let attribute = Attribute::create(&mut builder, "rust", "k", Some(top));
    let catalog = EmbeddedCatalog::create(&mut builder, "veh", vec![7u8; 32], catalog_bytes());
    let root = Deployment::create(
        &mut builder,
        SCHEMA_VERSION,
        "veh.Vehicle",
        "Prod",
        "veh",
        vec![catalog],
        empty(),
        empty(),
        empty(),
        empty(),
        empty(),
        empty(),
        empty(),
        vec![attribute],
        empty(),
    );
    let mut bytes = builder.finish(root, Some(FILE_IDENTIFIER)).to_vec();
    // The header swap that `finish` performs.
    let from_byte_4 = u32::from_le_bytes(bytes[4..8].try_into().unwrap());
    bytes[0..4].copy_from_slice(&(from_byte_4 + 4).to_le_bytes());
    bytes[4..8].copy_from_slice(&FILE_IDENTIFIER);

    assert!(
        bytes.len() < 100_000,
        "the buffer stays small: {}",
        bytes.len()
    );
    let started = std::time::Instant::now();
    let result = verify(&bytes);
    assert!(matches!(result, Err(VerifyError::TooManyAttributeValues)));
    assert!(started.elapsed() < std::time::Duration::from_secs(2));
}

/// A deployment that embeds two catalogs, `aaa` and `veh`, in that order.
fn two_catalogs(second: Vec<u8>, second_hash: Vec<u8>) -> Vec<u8> {
    let mut owned = valid();
    owned.catalogs.insert(
        0,
        ridl_descriptor::deployment::EmbeddedCatalog {
            name: "aaa".to_owned(),
            hash: vec![7u8; 32],
            bytes: catalog_bytes(),
        },
    );
    owned.catalogs[1].bytes = second;
    owned.catalogs[1].hash = second_hash;
    finish(&owned)
}

#[test]
fn a_second_embedded_catalog_that_is_not_a_catalog_is_refused() {
    let bytes = two_catalogs(vec![0u8; 16], vec![7u8; 32]);
    match verify(&bytes) {
        Err(VerifyError::EmbeddedCatalog { catalog, .. }) => assert_eq!(catalog, "veh"),
        other => panic!("expected an embedded catalog error, got {other:?}"),
    }
}

#[test]
fn a_second_embedded_catalog_with_a_wrong_stored_hash_is_refused() {
    let bytes = two_catalogs(catalog_bytes(), vec![1u8; 32]);
    match verify(&bytes) {
        Err(VerifyError::CatalogHashMismatch { catalog }) => assert_eq!(catalog, "veh"),
        other => panic!("expected a hash mismatch, got {other:?}"),
    }
}

/// Writes `value` over each byte of a valid buffer in turn and collects the
/// message of the error `verify` gives, if any.
fn refusals_after_overwriting(value: u8) -> Vec<String> {
    let bytes = finish(&valid());
    let mut messages = Vec::new();
    for at in 8..bytes.len() {
        let mut damaged = bytes.clone();
        damaged[at] = value;
        if let Err(error) = verify(&damaged) {
            messages.push(format!("{error:?}"));
        }
    }
    messages
}

#[test]
fn an_unknown_crossing_is_refused_by_verify() {
    let messages = refusals_after_overwriting(0x7f);
    assert!(
        messages
            .iter()
            .any(|message| message.contains("method: \"crossing\"")),
        "no overwritten byte was refused as a crossing"
    );
}

#[test]
fn an_unknown_surface_direction_is_refused_by_verify() {
    let messages = refusals_after_overwriting(0x7f);
    assert!(
        messages
            .iter()
            .any(|message| message.contains("method: \"direction\"")),
        "no overwritten byte was refused as a surface direction"
    );
}

/// The promise of `verify`: when it returns a view, reading every field of it
/// cannot fail. Overwriting any one byte must give either a refusal or a
/// buffer that converts to the owned form.
#[test]
fn a_verified_buffer_reads_in_full_whatever_byte_was_damaged() {
    // The third buffer has no table that shares the vtable of a `NestedOf`.
    for input in [
        valid(),
        with_nested_instances(),
        only_interface_rows(with_nested_instances()),
    ] {
        let bytes = finish(&input);
        for value in [0x00, 0x01, 0x7f, 0xff] {
            for at in 8..bytes.len() {
                let mut damaged = bytes.clone();
                damaged[at] = value;
                if let Ok(view) = verify(&damaged) {
                    ridl_descriptor::deployment::Deployment::try_from(view).unwrap_or_else(
                        |error| {
                            panic!(
                                "byte {at} set to {value:#x} verified but does not read: {error}"
                            )
                        },
                    );
                }
            }
        }
    }
}

fn with_instance_number(number: i32) -> Vec<u8> {
    let mut d = valid();
    d.instances[0].number = number;
    finish(&d)
}

#[test]
fn the_verifier_refuses_a_number_that_is_not_positive() {
    for number in [0, -1] {
        match verify(&with_instance_number(number)) {
            Err(VerifyError::InstanceNumber {
                component,
                instance,
                number: found,
            }) => {
                assert_eq!(
                    (component.as_str(), instance.as_str()),
                    ("Climate", "Climate0")
                );
                assert_eq!(found, number);
            }
            other => panic!("number {number}: expected InstanceNumber, got {other:?}"),
        }
    }
    let message = verify(&with_instance_number(0)).unwrap_err().to_string();
    assert_eq!(
        message,
        "instance `Climate/Climate0` has the number 0; an instance number is 1 to 2147483647"
    );
}

/// A descriptor whose instances are placed in the order of `numbers`; the
/// instance at position `at` is named `Climate{at}`.
fn with_instance_numbers(numbers: &[i32]) -> Vec<u8> {
    let mut d = valid();
    let template = d.instances[0].clone();
    d.instances = numbers
        .iter()
        .enumerate()
        .map(|(at, number)| {
            let mut instance = template.clone();
            instance.component = format!("Component{at}");
            instance.instance = format!("Climate{at}");
            instance.number = *number;
            instance
        })
        .collect();
    finish(&d)
}

#[test]
fn the_verifier_refuses_two_instances_with_the_same_number() {
    match verify(&with_instance_numbers(&[7, 8, 7])) {
        Err(VerifyError::DuplicateInstanceNumber {
            number,
            first_component,
            first_instance,
            second_component,
            second_instance,
        }) => {
            assert_eq!(number, 7);
            assert_eq!(
                (first_component.as_str(), first_instance.as_str()),
                ("Component0", "Climate0")
            );
            assert_eq!(
                (second_component.as_str(), second_instance.as_str()),
                ("Component2", "Climate2")
            );
        }
        other => panic!("expected DuplicateInstanceNumber, got {other:?}"),
    }
    let message = verify(&with_instance_numbers(&[7, 7]))
        .unwrap_err()
        .to_string();
    assert_eq!(
        message,
        "instances `Component0/Climate0` and `Component1/Climate1` have the same number 7; \
         an instance number is unique within a deployment"
    );
}

#[test]
fn the_verifier_accepts_instances_with_distinct_numbers() {
    verify(&with_instance_numbers(&[7, 8, 9])).expect("verifies");
}

#[test]
fn a_repeated_number_that_is_not_positive_is_reported_as_out_of_range() {
    match verify(&with_instance_numbers(&[0, 0])) {
        Err(VerifyError::InstanceNumber { number: 0, .. }) => {}
        other => panic!("expected InstanceNumber, got {other:?}"),
    }
}

#[test]
fn the_verifier_accepts_the_largest_number() {
    verify(&with_instance_number(i32::MAX)).expect("verifies");
}

fn with_surface_link(link: u32) -> Vec<u8> {
    let mut d = valid();
    d.surface[0].link = link;
    finish(&d)
}

/// The schema defines `Surface.link` as an index into `Deployment.links`; the
/// fixture has one link, so 0 is the only index the verifier accepts.
#[test]
fn the_verifier_refuses_a_surface_link_past_the_last_link() {
    verify(&with_surface_link(0)).expect("verifies");
    for link in [1, u32::MAX] {
        match verify(&with_surface_link(link)) {
            Err(VerifyError::SurfaceLink {
                index,
                link: found,
                links,
            }) => assert_eq!((index, found, links), (0, link, 1)),
            other => panic!("link {link}: expected SurfaceLink, got {other:?}"),
        }
    }
    assert_eq!(
        verify(&with_surface_link(1)).unwrap_err().to_string(),
        "surface entry 0 names link 1, but the deployment has 1 links"
    );
}

/// `input` with every list but its interface rows emptied, so that no other
/// table has the vtable of a `NestedOf`: a damaged entry of a shared vtable
/// is read through every table that shares it, which hides a missing read.
fn only_interface_rows(mut input: Deployment) -> Deployment {
    input.catalogs.clear();
    input.machines.clear();
    input.components.clear();
    input.instances.clear();
    input.links.clear();
    input.routes.clear();
    input.surface.clear();
    input.system_attributes.clear();
    input.attributes.clear();
    input
}

/// A deployment with one nested instance row, whose `NestedOf` has the
/// `member` entry of its vtable cleared.
fn without_member() -> Vec<u8> {
    let mut input = valid();
    input.interfaces[0].nested_in = Some(Box::new(NestedOf {
        outer: 1,
        member: "slots".to_owned(),
        index: Some(0),
    }));
    let input = only_interface_rows(input);
    let mut bytes = finish(&input);
    assert!(verify(&bytes).is_ok(), "the intact buffer verifies");

    // Slot 5 of the deployment is `interfaces`, slot 6 of a row is
    // `nested_in`, and slot 1 of a `NestedOf` is `member`.
    let u32_at = |bytes: &[u8], at: usize| {
        u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize
    };
    let slot = |bytes: &[u8], table: usize, slot: usize| {
        let back = i32::from_le_bytes(bytes[table..table + 4].try_into().unwrap());
        let vtable = (table as i64 - i64::from(back)) as usize;
        let entry = vtable + 4 + 2 * slot;
        let offset = u16::from_le_bytes(bytes[entry..entry + 2].try_into().unwrap()) as usize;
        (entry, table + offset)
    };
    let root = u32_at(&bytes, 0);
    let (_, rows) = slot(&bytes, root, 5);
    let rows = rows + u32_at(&bytes, rows);
    let row = rows + 4;
    let row = row + u32_at(&bytes, row);
    let (_, nested) = slot(&bytes, row, 6);
    let nested = nested + u32_at(&bytes, nested);
    let (entry, _) = slot(&bytes, nested, 1);
    bytes[entry..entry + 2].copy_from_slice(&[0, 0]);
    bytes
}

#[test]
fn a_nested_in_with_no_member_is_refused() {
    let err = verify(&without_member()).unwrap_err();
    assert!(matches!(err, VerifyError::Invalid(_)), "{err:?}");
    assert!(format!("{err:?}").contains("NestedOf"), "{err:?}");
}

/// A descriptor of the schema as it was before `nested_in` existed
/// (`tests/fixtures/deployment-v1-no-nested.binfb`).
#[test]
fn a_descriptor_without_nested_in_verifies() {
    let bytes = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/deployment-v1-no-nested.binfb"),
    )
    .expect("the fixture is checked in");
    let view = verify(&bytes).expect("a file written before the field verifies");
    let rows = view.interfaces().unwrap();
    assert!(!rows.is_empty());
    for row in rows {
        assert!(row.unwrap().nested_in().unwrap().is_none());
    }
}

/// The fixture was written with the builder's vtable, string and byte-vector
/// caches, which the `dedup` feature turns on. Without that feature the same
/// descriptor has other bytes, so the comparison runs only with it.
#[test]
#[cfg(feature = "dedup")]
fn a_descriptor_without_nested_members_keeps_its_bytes() {
    let bytes = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/deployment-v1-no-nested.binfb"),
    )
    .expect("the fixture is checked in");
    assert_eq!(
        finish(&valid()),
        bytes,
        "a descriptor without nested members keeps its bytes"
    );
}

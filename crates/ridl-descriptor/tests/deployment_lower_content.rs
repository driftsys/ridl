//! The content of a lowered deployment descriptor, checked against values
//! written out independently of the lowering: several catalogs, several
//! requirements with distinct attributes, links of every crossing and
//! surface entries that name a later link.

#![cfg(feature = "std")]

use std::collections::BTreeMap;

use ridl_descriptor::deployment::{
    Attribute, AttributeValue, Component, Crossing, DeployedInterface, Deployment,
    DeploymentLowerError, EmbeddedCatalog, Endpoint, Instance, InterfaceKey, Link, Machine,
    NestedOf, Route, SCHEMA_VERSION, Surface, SurfaceDirection, lower, to_json, verify,
};
use ridl_descriptor::{Catalog, finish};
use ridl_descriptor::{Interface, NestedOf as CatalogNestedOf};
use ridl_ir::v2;
use serde_json::json;

const VEH_HASH: [u8; 32] = [9; 32];
const NAV_HASH: [u8; 32] = [5; 32];

fn catalog_bytes(name: &str, hash: &[u8; 32]) -> Vec<u8> {
    finish(&Catalog {
        version: ridl_descriptor::SCHEMA_VERSION,
        name: name.to_owned(),
        hash: hash.to_vec(),
        toolchain: "0.0.0".to_owned(),
        interfaces: vec![],
        retired: vec![],
        compatible: None,
    })
}

fn catalogs() -> BTreeMap<String, Vec<u8>> {
    BTreeMap::from([
        ("nav".to_owned(), catalog_bytes("nav", &NAV_HASH)),
        ("veh".to_owned(), catalog_bytes("veh", &VEH_HASH)),
    ])
}

fn scalar(text: &str) -> v2::AttributeValue {
    v2::AttributeValue {
        kind: Some(v2::attribute_value::Kind::Scalar(text.to_owned())),
    }
}

fn attr(namespace: &str, key: &str, value: &str) -> v2::Attribute {
    v2::Attribute {
        namespace: namespace.to_owned(),
        key: key.to_owned(),
        value: Some(scalar(value)),
    }
}

fn owned_attr(ns: &str, key: &str, value: &str) -> Attribute {
    Attribute {
        ns: ns.to_owned(),
        key: key.to_owned(),
        value: Some(Box::new(AttributeValue {
            scalar: Some(value.to_owned()),
            list: None,
        })),
    }
}

fn ep(component: &str, instance: &str, machine: &str) -> v2::Endpoint {
    v2::Endpoint {
        component: component.to_owned(),
        instance: instance.to_owned(),
        machine: machine.to_owned(),
    }
}

fn owned_ep(component: &str, instance: &str, machine: &str) -> Endpoint {
    Endpoint {
        component: component.to_owned(),
        instance: instance.to_owned(),
        machine: machine.to_owned(),
    }
}

fn iface(catalog: &str, name: &str, inline: bool) -> v2::InterfaceRef {
    v2::InterfaceRef {
        catalog: catalog.to_owned(),
        name: name.to_owned(),
        inline,
    }
}

fn region_interface(
    name: &str,
    inline: bool,
    number: u32,
    provisional: bool,
    service: &str,
) -> v2::RegionInterface {
    v2::RegionInterface {
        name: name.to_owned(),
        inline,
        number,
        provisional,
        service: service.to_owned(),
    }
}

fn require(interface: v2::InterfaceRef, service: &str, producer: &str, qos: &str) -> v2::Require {
    v2::Require {
        interface: Some(interface),
        service: service.to_owned(),
        producer: producer.to_owned(),
        attributes: vec![attr("net", "qos", qos)],
        ..Default::default()
    }
}

fn link(
    interface: v2::InterfaceRef,
    service: &str,
    producer: v2::Endpoint,
    crossing: v2::Crossing,
) -> v2::Link {
    v2::Link {
        interface: Some(interface),
        service: service.to_owned(),
        consumer: Some(ep("veh.Consumer", "c0", "ui")),
        producer: Some(producer),
        crossing: crossing as i32,
    }
}

/// The number the fixture gives each instance; `o0` is the only provisional one.
fn instance_number(instance: &str) -> i32 {
    match instance {
        "p0" => 1,
        "o0" => 2,
        "c0" => 3,
        other => panic!("no number for instance {other}"),
    }
}

fn instance_provisional(instance: &str) -> bool {
    instance == "o0"
}

fn component(name: &str, instances: &[&str]) -> v2::Component {
    v2::Component {
        numbers: instances
            .iter()
            .map(|instance| v2::InstanceNumber {
                instance: (*instance).to_owned(),
                number: instance_number(instance),
                provisional: instance_provisional(instance),
            })
            .collect(),
        name: name.to_owned(),
        package: "veh".to_owned(),
        instances: instances.iter().map(|i| (*i).to_owned()).collect(),
        ..Default::default()
    }
}

fn placement(component: &str, instance: &str, machine: &str) -> v2::Placement {
    v2::Placement {
        component: component.to_owned(),
        instance: instance.to_owned(),
        machine: machine.to_owned(),
        ..Default::default()
    }
}

/// Three components over two catalogs. The provider offers two services, so
/// it offers three interfaces across both catalogs; the consumer requires
/// three interfaces with different attributes and maps both catalogs.
fn system() -> v2::System {
    let climate = iface("veh", "Climate", false);
    let map = iface("nav", "Map", false);
    let seat = iface("veh", "Seat", false);
    let links = vec![
        link(
            climate.clone(),
            "veh.ClimateService",
            ep("veh.Provider", "p0", "hpc"),
            v2::Crossing::SameMachine,
        ),
        link(
            map.clone(),
            "nav.MapService",
            ep("veh.Provider", "p0", "hpc"),
            v2::Crossing::OffBoard,
        ),
        link(
            seat.clone(),
            "veh.SeatService",
            ep("veh.Other", "o0", "hpc"),
            v2::Crossing::DifferentMachine,
        ),
    ];
    let mut provider = component("Provider", &["p0"]);
    provider.labels = vec!["core".to_owned(), "safe".to_owned()];
    provider.external = true;
    provider.attributes = vec![attr("c", "role", "provider")];
    provider.offers = ["veh.ClimateService", "nav.MapService"]
        .iter()
        .map(|service| v2::Offer {
            service: (*service).to_owned(),
            ..Default::default()
        })
        .collect();
    let mut other = component("Other", &["o0"]);
    other.implicit = true;
    other.offers = vec![v2::Offer {
        service: "veh.SeatService".to_owned(),
        ..Default::default()
    }];
    let mut consumer = component("Consumer", &["c0"]);
    consumer.requires = vec![
        require(climate, "veh.ClimateService", "veh.Provider", "high"),
        require(map, "nav.MapService", "veh.Provider", "low"),
        require(seat, "veh.SeatService", "veh.Other", "mid"),
    ];
    v2::System {
        name: "Vehicle".to_owned(),
        package: "veh".to_owned(),
        attributes: vec![attr("sys", "tier", "system-value")],
        components: vec![other, consumer, provider],
        grants: vec![v2::Grant {
            component: "veh.Consumer".to_owned(),
            external: false,
            regions: vec!["nav".to_owned(), "veh".to_owned()],
        }],
        regions: vec![
            v2::Region {
                catalog: "nav".to_owned(),
                hash: NAV_HASH.to_vec(),
                interfaces: vec![region_interface("Map", false, 1, false, "nav.MapService")],
            },
            v2::Region {
                catalog: "veh".to_owned(),
                hash: VEH_HASH.to_vec(),
                interfaces: vec![
                    region_interface("Climate", false, 1, false, "veh.ClimateService"),
                    region_interface("Seat", false, 2, true, "veh.SeatService"),
                    region_interface("veh.ClimateService", true, 3, false, "veh.ClimateService"),
                ],
            },
        ],
        deployments: vec![v2::Deployment {
            name: "Prod".to_owned(),
            package: "veh".to_owned(),
            attributes: vec![attr("dep", "site", "deployment-value")],
            machines: vec![
                v2::Machine {
                    name: "hpc".to_owned(),
                    external: true,
                    labels: vec!["fast".to_owned(), "gen3".to_owned()],
                    attributes: vec![attr("m", "cores", "8")],
                    ..Default::default()
                },
                v2::Machine {
                    name: "ui".to_owned(),
                    ..Default::default()
                },
            ],
            placements: vec![
                placement("veh.Provider", "p0", "hpc"),
                placement("veh.Other", "o0", "hpc"),
                placement("veh.Consumer", "c0", "ui"),
            ],
            routes: vec![v2::Route {
                catalog: "veh".to_owned(),
                interface_number: 2,
                member_ordinal: 4,
                interface: "Seat".to_owned(),
                member: "recline".to_owned(),
                service: "veh.SeatService".to_owned(),
                producers: vec![
                    ep("veh.Other", "o0", "hpc"),
                    ep("veh.Provider", "p0", "hpc"),
                ],
            }],
            surface: vec![
                v2::Surface {
                    link: Some(links[2].clone()),
                    direction: v2::SurfaceDirection::ExternalOffers as i32,
                },
                v2::Surface {
                    link: Some(links[1].clone()),
                    direction: v2::SurfaceDirection::ExternalConsumes as i32,
                },
            ],
            links,
            ..Default::default()
        }],
        ..Default::default()
    }
}

fn owned_of(bytes: &[u8]) -> Deployment {
    Deployment::try_from(verify(bytes).expect("verifies")).expect("converts")
}

fn lowered() -> Vec<u8> {
    lower(&system(), "Prod", &[], &catalogs()).expect("lowers")
}

fn owned_link(
    catalog: &str,
    number: u32,
    service: &str,
    producer: Endpoint,
    crossing: Crossing,
    qos: &str,
) -> Link {
    Link {
        catalog: catalog.to_owned(),
        number,
        service: service.to_owned(),
        consumer: Box::new(owned_ep("veh.Consumer", "c0", "ui")),
        producer: Box::new(producer),
        crossing,
        attributes: vec![owned_attr("net", "qos", qos)],
    }
}

fn expected() -> Deployment {
    let catalogs = catalogs();
    let interface =
        |catalog: &str, number, name: &str, inline, provisional, service: &str| DeployedInterface {
            catalog: catalog.to_owned(),
            number,
            name: name.to_owned(),
            inline,
            provisional,
            service: service.to_owned(),
            nested_in: None,
        };
    let key = |catalog: &str, number| InterfaceKey {
        catalog: catalog.to_owned(),
        number,
    };
    Deployment {
        version: SCHEMA_VERSION,
        system: "veh.Vehicle".to_owned(),
        name: "Prod".to_owned(),
        package: "veh".to_owned(),
        catalogs: vec![
            EmbeddedCatalog {
                name: "nav".to_owned(),
                hash: NAV_HASH.to_vec(),
                bytes: catalogs["nav"].clone(),
            },
            EmbeddedCatalog {
                name: "veh".to_owned(),
                hash: VEH_HASH.to_vec(),
                bytes: catalogs["veh"].clone(),
            },
        ],
        interfaces: vec![
            interface("nav", 1, "Map", false, false, "nav.MapService"),
            interface("veh", 1, "Climate", false, false, "veh.ClimateService"),
            interface("veh", 2, "Seat", false, true, "veh.SeatService"),
            interface(
                "veh",
                3,
                "veh.ClimateService",
                true,
                false,
                "veh.ClimateService",
            ),
        ],
        machines: vec![
            Machine {
                name: "hpc".to_owned(),
                external: true,
                labels: vec!["fast".to_owned(), "gen3".to_owned()],
                attributes: vec![owned_attr("m", "cores", "8")],
            },
            Machine {
                name: "ui".to_owned(),
                external: false,
                labels: vec![],
                attributes: vec![],
            },
        ],
        components: vec![
            Component {
                name: "veh.Other".to_owned(),
                implicit: true,
                external: false,
                instances: vec!["o0".to_owned()],
                labels: vec![],
                attributes: vec![],
            },
            Component {
                name: "veh.Consumer".to_owned(),
                implicit: false,
                external: false,
                instances: vec!["c0".to_owned()],
                labels: vec![],
                attributes: vec![],
            },
            Component {
                name: "veh.Provider".to_owned(),
                implicit: false,
                external: true,
                instances: vec!["p0".to_owned()],
                labels: vec!["core".to_owned(), "safe".to_owned()],
                attributes: vec![owned_attr("c", "role", "provider")],
            },
        ],
        instances: vec![
            Instance {
                component: "veh.Provider".to_owned(),
                instance: "p0".to_owned(),
                machine: "hpc".to_owned(),
                external: true,
                attributes: vec![],
                offers: vec![key("nav", 1), key("veh", 1), key("veh", 3)],
                maps: vec![],
                number: 1,
                provisional: false,
            },
            Instance {
                component: "veh.Other".to_owned(),
                instance: "o0".to_owned(),
                machine: "hpc".to_owned(),
                external: false,
                attributes: vec![],
                offers: vec![key("veh", 2)],
                maps: vec![],
                number: 2,
                provisional: true,
            },
            Instance {
                component: "veh.Consumer".to_owned(),
                instance: "c0".to_owned(),
                machine: "ui".to_owned(),
                external: false,
                attributes: vec![],
                offers: vec![],
                maps: vec!["nav".to_owned(), "veh".to_owned()],
                number: 3,
                provisional: false,
            },
        ],
        links: vec![
            owned_link(
                "veh",
                1,
                "veh.ClimateService",
                owned_ep("veh.Provider", "p0", "hpc"),
                Crossing::SameMachine,
                "high",
            ),
            owned_link(
                "nav",
                1,
                "nav.MapService",
                owned_ep("veh.Provider", "p0", "hpc"),
                Crossing::OffBoard,
                "low",
            ),
            owned_link(
                "veh",
                2,
                "veh.SeatService",
                owned_ep("veh.Other", "o0", "hpc"),
                Crossing::DifferentMachine,
                "mid",
            ),
        ],
        routes: vec![Route {
            catalog: "veh".to_owned(),
            number: 2,
            ordinal: 4,
            interface: "Seat".to_owned(),
            member: "recline".to_owned(),
            service: "veh.SeatService".to_owned(),
            producers: vec![
                owned_ep("veh.Other", "o0", "hpc"),
                owned_ep("veh.Provider", "p0", "hpc"),
            ],
        }],
        surface: vec![
            Surface {
                link: 2,
                direction: SurfaceDirection::ExternalOffers,
            },
            Surface {
                link: 1,
                direction: SurfaceDirection::ExternalConsumes,
            },
        ],
        system_attributes: vec![owned_attr("sys", "tier", "system-value")],
        attributes: vec![owned_attr("dep", "site", "deployment-value")],
    }
}

#[test]
fn the_whole_descriptor_equals_the_independently_written_value() {
    assert_eq!(owned_of(&lowered()), expected());
}

#[test]
fn offers_and_maps_equal_the_codegen_section_for_every_placement() {
    let system = system();
    let descriptor = owned_of(&lowered());
    compare_with_the_codegen_section(&system, &descriptor);
    // The comparison is not vacuous: one instance offers three interfaces
    // and one maps two catalogs.
    let section = ridl_ir::codegen::lower_deployment(&system, "Prod", &[]).expect("section");
    assert!(section.instances.iter().any(|i| i.offers.len() == 3));
    assert!(section.instances.iter().any(|i| i.maps.len() == 2));
}

/// The nested fixture lists instance keys that the section does not hold, so
/// the filter of the comparison removes rows here.
#[test]
fn offers_equal_the_codegen_section_once_instance_keys_are_set_aside() {
    let rows = [
        Row("Screen", 1, None),
        Row("Screen.slots.0", 2, Some((1, "slots", Some(0)))),
    ];
    let (system, catalogs) =
        nested_fixture(&[("Screen", 1, "app.Display")], &rows, &["app.Display"]);
    let descriptor = owned_of(&lower(&system, "Prod", &[], &catalogs).expect("lowers"));
    let panel = descriptor
        .instances
        .iter()
        .find(|instance| instance.component == "app.Panel")
        .expect("placed");
    assert_eq!(panel.offers.len(), 2);
    compare_with_the_codegen_section(&system, &descriptor);
}

fn compare_with_the_codegen_section(system: &v2::System, descriptor: &Deployment) {
    let section = ridl_ir::codegen::lower_deployment(system, "Prod", &[]).expect("section");
    assert_eq!(section.instances.len(), descriptor.instances.len());
    for from_section in &section.instances {
        let instance = descriptor
            .instances
            .iter()
            .find(|candidate| {
                candidate.component == from_section.component
                    && candidate.instance == from_section.instance
            })
            .expect("the placement is in the descriptor");
        let offers: Vec<(String, u32)> = from_section
            .offers
            .iter()
            .map(|key| (key.catalog.clone(), key.number))
            .collect();
        let written: Vec<(String, u32)> = instance
            .offers
            .iter()
            .filter(|key| {
                !descriptor.interfaces.iter().any(|row| {
                    row.nested_in.is_some()
                        && row.catalog == key.catalog
                        && row.number == key.number
                })
            })
            .map(|key| (key.catalog.clone(), key.number))
            .collect();
        assert_eq!(written, offers, "{}", from_section.instance);
        assert_eq!(
            instance.maps, from_section.maps,
            "{}",
            from_section.instance
        );
        assert_eq!(
            (instance.number, instance.provisional),
            (from_section.number, from_section.provisional),
            "{}",
            from_section.instance
        );
    }
}

#[test]
fn an_unspecified_surface_direction_is_an_internal_error() {
    let mut system = system();
    system.deployments[0].surface[0].direction = v2::SurfaceDirection::Unspecified as i32;
    let error = lower(&system, "Prod", &[], &catalogs()).unwrap_err();
    assert!(matches!(error, DeploymentLowerError::Internal(text) if text.contains("direction")));
}

#[test]
fn a_surface_link_absent_from_a_nonempty_list_is_an_internal_error() {
    let mut system = system();
    let stranger = link(
        iface("veh", "Stranger", false),
        "veh.Other",
        ep("veh.Other", "o0", "hpc"),
        v2::Crossing::SameMachine,
    );
    system.deployments[0].surface[1].link = Some(stranger);
    let error = lower(&system, "Prod", &[], &catalogs()).unwrap_err();
    assert!(matches!(error, DeploymentLowerError::Internal(text) if text.contains("surface")));
}

#[test]
fn a_link_whose_interface_no_region_holds_is_an_internal_error() {
    let mut system = system();
    system.deployments[0].links[0].interface = Some(iface("veh", "Stranger", false));
    let error = lower(&system, "Prod", &[], &catalogs()).unwrap_err();
    assert!(
        matches!(&error, DeploymentLowerError::Internal(text) if text.contains("`Stranger`")),
        "{error:?}"
    );
}

/// Clears one part of a link.
type ClearPart = fn(&mut v2::Link);

#[test]
fn a_link_missing_a_part_is_an_internal_error() {
    let parts: [(&str, ClearPart); 3] = [
        ("interface", |link| link.interface = None),
        ("consumer", |link| link.consumer = None),
        ("producer", |link| link.producer = None),
    ];
    for (part, clear) in parts {
        let mut system = system();
        clear(&mut system.deployments[0].links[0]);
        let error = lower(&system, "Prod", &[], &catalogs()).unwrap_err();
        assert!(
            matches!(&error, DeploymentLowerError::Internal(text)
                if text.contains(&format!("has no {part}"))),
            "{part}: {error:?}"
        );
    }
}

/// A link's number is looked up in the region of its own catalog, among the
/// interfaces with its own inline flag. The `nav` region, which comes first,
/// gets a `Climate` of its own, and the `veh` region gets an inline `Seat`
/// before the declared one: neither may give its number to a link.
#[test]
fn a_link_takes_the_number_of_its_own_catalog_and_inline_flag() {
    let mut system = system();
    system.regions[0].interfaces.push(region_interface(
        "Climate",
        false,
        7,
        false,
        "nav.MapService",
    ));
    system.regions[1].interfaces.insert(
        0,
        region_interface("Seat", true, 9, false, "veh.SeatService"),
    );
    let bytes = lower(&system, "Prod", &[], &catalogs()).expect("lowers");
    let numbers: Vec<(String, u32, String)> = owned_of(&bytes)
        .links
        .iter()
        .map(|link| (link.catalog.clone(), link.number, link.service.clone()))
        .collect();
    assert_eq!(
        numbers,
        [
            ("veh".to_owned(), 1, "veh.ClimateService".to_owned()),
            ("nav".to_owned(), 1, "nav.MapService".to_owned()),
            ("veh".to_owned(), 2, "veh.SeatService".to_owned()),
        ]
    );
}

#[test]
fn the_json_view_equals_the_independently_written_value() {
    let bytes = lowered();
    let value = to_json(verify(&bytes).expect("verifies")).expect("renders");
    let attribute = |ns: &str, key: &str, text: &str| json!({ "ns": ns, "key": key, "value": { "scalar": text, "list": null } });
    let endpoint = |component: &str, instance: &str, machine: &str| json!({ "component": component, "instance": instance, "machine": machine });
    let link = |catalog: &str,
                number: u32,
                service: &str,
                producer: (&str, &str, &str),
                crossing: &str,
                qos: &str| {
        json!({
            "catalog": catalog,
            "number": number,
            "service": service,
            "consumer": endpoint("veh.Consumer", "c0", "ui"),
            "producer": endpoint(producer.0, producer.1, producer.2),
            "crossing": crossing,
            "attributes": [attribute("net", "qos", qos)],
        })
    };
    assert_eq!(value["version"], 1);
    assert_eq!(value["system"], "veh.Vehicle");
    assert_eq!(value["name"], "Prod");
    assert_eq!(value["package"], "veh");
    assert_eq!(
        value["links"],
        json!([
            link(
                "veh",
                1,
                "veh.ClimateService",
                ("veh.Provider", "p0", "hpc"),
                "SameMachine",
                "high"
            ),
            link(
                "nav",
                1,
                "nav.MapService",
                ("veh.Provider", "p0", "hpc"),
                "OffBoard",
                "low"
            ),
            link(
                "veh",
                2,
                "veh.SeatService",
                ("veh.Other", "o0", "hpc"),
                "DifferentMachine",
                "mid"
            ),
        ])
    );
    assert_eq!(
        value["routes"],
        json!([{
            "catalog": "veh",
            "number": 2,
            "ordinal": 4,
            "interface": "Seat",
            "member": "recline",
            "service": "veh.SeatService",
            "producers": [endpoint("veh.Other", "o0", "hpc"), endpoint("veh.Provider", "p0", "hpc")],
        }])
    );
    assert_eq!(
        value["surface"],
        json!([
            { "link": 2, "direction": "ExternalOffers" },
            { "link": 1, "direction": "ExternalConsumes" },
        ])
    );
    assert_eq!(
        value["machines"],
        json!([
            {
                "name": "hpc",
                "external": true,
                "labels": ["fast", "gen3"],
                "attributes": [attribute("m", "cores", "8")],
            },
            { "name": "ui", "external": false, "labels": [], "attributes": [] },
        ])
    );
    assert_eq!(
        value["instances"][0],
        json!({
            "component": "veh.Provider",
            "instance": "p0",
            "machine": "hpc",
            "external": true,
            "attributes": [],
            "offers": [
                { "catalog": "nav", "number": 1 },
                { "catalog": "veh", "number": 1 },
                { "catalog": "veh", "number": 3 },
            ],
            "maps": [],
            "number": 1,
            "provisional": false,
        })
    );
    assert_eq!(value["instances"][2]["maps"], json!(["nav", "veh"]));
    assert_eq!(
        value["interfaces"][2],
        json!({
            "catalog": "veh",
            "number": 2,
            "name": "Seat",
            "inline": false,
            "provisional": true,
            "service": "veh.SeatService",
        })
    );
    assert_eq!(value["components"][2]["labels"], json!(["core", "safe"]));
    assert_eq!(value["components"][0]["implicit"], true);
    assert_eq!(
        value["system_attributes"],
        json!([attribute("sys", "tier", "system-value")])
    );
    assert_eq!(
        value["attributes"],
        json!([attribute("dep", "site", "deployment-value")])
    );
    assert_eq!(value["catalogs"][0]["name"], "nav");
    assert_eq!(value["catalogs"][1]["name"], "veh");
    assert_eq!(value["catalogs"][1]["catalog"]["name"], "veh");
    assert_eq!(value["catalogs"][0]["hash"], json!(NAV_HASH.to_vec()));
}

/// One row of a catalog for the nested fixtures: an outer interface, or an
/// instance of `(outer, member, index)`.
struct Row(&'static str, u32, Option<(u32, &'static str, Option<u32>)>);

fn nested_catalog_bytes(name: &str, hash: &[u8; 32], rows: &[Row]) -> Vec<u8> {
    finish(&Catalog {
        version: ridl_descriptor::SCHEMA_VERSION,
        name: name.to_owned(),
        hash: hash.to_vec(),
        toolchain: "0.0.0".to_owned(),
        interfaces: rows
            .iter()
            .map(|Row(name, number, of)| Interface {
                name: (*name).to_owned(),
                number: *number,
                provisional: *number == 3,
                members: vec![],
                reserved_ordinals: vec![],
                hash: None,
                compatible: None,
                nested_in: of.map(|(outer, member, index)| {
                    Box::new(CatalogNestedOf {
                        outer,
                        member: member.to_owned(),
                        index,
                    })
                }),
            })
            .collect(),
        retired: vec![],
        compatible: None,
    })
}

const APP_HASH: [u8; 32] = [3; 32];
const LIB_HASH: [u8; 32] = [4; 32];

/// Catalog `app` holds the outer interfaces `outer` (name, number, service)
/// and the instance rows `rows`; catalog `lib` holds an outer interface and
/// an instance of it whose numbers equal numbers of `app` rows. `Panel`
/// offers every service of `offered`; `Reader` requires `app.Screen`.
fn nested_fixture(
    outer: &[(&str, u32, &str)],
    rows: &[Row],
    offered: &[&str],
) -> (v2::System, BTreeMap<String, Vec<u8>>) {
    let lib_rows = [
        Row("Aux", 1, None),
        Row("Aux.slots.0", 5, Some((1, "slots", Some(0)))),
    ];
    let catalogs = BTreeMap::from([
        (
            "app".to_owned(),
            nested_catalog_bytes("app", &APP_HASH, rows),
        ),
        (
            "lib".to_owned(),
            nested_catalog_bytes("lib", &LIB_HASH, &lib_rows),
        ),
    ]);
    let screen = iface("app", "Screen", false);
    let link = v2::Link {
        interface: Some(screen.clone()),
        service: "app.Display".to_owned(),
        consumer: Some(ep("app.Reader", "r0", "m")),
        producer: Some(ep("app.Panel", "p0", "m")),
        crossing: v2::Crossing::SameMachine as i32,
    };
    let numbered = |name: &str, instance: &str, number: i32| v2::Component {
        name: name.to_owned(),
        package: "app".to_owned(),
        instances: vec![instance.to_owned()],
        numbers: vec![v2::InstanceNumber {
            instance: instance.to_owned(),
            number,
            provisional: false,
        }],
        ..Default::default()
    };
    let mut panel = numbered("Panel", "p0", 1);
    panel.offers = offered
        .iter()
        .map(|service| v2::Offer {
            service: (*service).to_owned(),
            ..Default::default()
        })
        .collect();
    let mut reader = numbered("Reader", "r0", 2);
    reader.requires = vec![v2::Require {
        interface: Some(screen),
        service: "app.Display".to_owned(),
        producer: "app.Panel".to_owned(),
        ..Default::default()
    }];
    let system = v2::System {
        name: "Sys".to_owned(),
        package: "app".to_owned(),
        components: vec![panel, reader],
        grants: vec![v2::Grant {
            component: "app.Reader".to_owned(),
            external: false,
            regions: vec!["app".to_owned()],
        }],
        regions: vec![
            v2::Region {
                catalog: "app".to_owned(),
                hash: APP_HASH.to_vec(),
                interfaces: outer
                    .iter()
                    .map(|(name, number, service)| {
                        region_interface(name, false, *number, false, service)
                    })
                    .collect(),
            },
            v2::Region {
                catalog: "lib".to_owned(),
                hash: LIB_HASH.to_vec(),
                interfaces: vec![region_interface("Aux", false, 1, false, "lib.AuxService")],
            },
        ],
        deployments: vec![v2::Deployment {
            name: "Prod".to_owned(),
            package: "app".to_owned(),
            machines: vec![v2::Machine {
                name: "m".to_owned(),
                ..Default::default()
            }],
            placements: vec![
                placement("app.Panel", "p0", "m"),
                placement("app.Reader", "r0", "m"),
            ],
            routes: vec![v2::Route {
                catalog: "app".to_owned(),
                interface_number: 1,
                member_ordinal: 0,
                interface: "Screen".to_owned(),
                member: "show".to_owned(),
                service: "app.Display".to_owned(),
                producers: vec![ep("app.Panel", "p0", "m")],
            }],
            links: vec![link],
            ..Default::default()
        }],
        ..Default::default()
    };
    (system, catalogs)
}

/// The fixture of the brief: `Screen` is listed, `Other` is not, and its
/// instance numbers 2, 3 and 4 follow the outer number 1.
fn nested() -> Deployment {
    nested_offering(&["app.Display"])
}

fn nested_offering(offered: &[&str]) -> Deployment {
    let rows = [
        Row("Screen", 1, None),
        Row("Screen.slots.0", 3, Some((1, "slots", Some(0)))),
        Row("Screen.slots.1", 2, Some((1, "slots", Some(1)))),
        Row("Screen.slot0", 4, Some((1, "slot0", None))),
        Row("Other", 5, None),
        Row("Other.slots.0", 6, Some((5, "slots", Some(0)))),
    ];
    let (system, catalogs) = nested_fixture(&[("Screen", 1, "app.Display")], &rows, offered);
    owned_of(&lower(&system, "Prod", &[], &catalogs).expect("lowers"))
}

fn rows_of(descriptor: &Deployment, catalog: &str) -> Vec<(u32, String)> {
    descriptor
        .interfaces
        .iter()
        .filter(|row| row.catalog == catalog)
        .map(|row| (row.number, row.name.clone()))
        .collect()
}

#[test]
fn an_instance_row_follows_the_catalog_row() {
    let descriptor = nested();
    assert_eq!(
        rows_of(&descriptor, "app"),
        [
            (1, "Screen".to_owned()),
            (2, "Screen.slots.1".to_owned()),
            (3, "Screen.slots.0".to_owned()),
            (4, "Screen.slot0".to_owned()),
        ]
    );
    let of = |member: &str, index| {
        Some(Box::new(NestedOf {
            outer: 1,
            member: member.to_owned(),
            index,
        }))
    };
    let app: Vec<&DeployedInterface> = descriptor
        .interfaces
        .iter()
        .filter(|row| row.catalog == "app")
        .collect();
    assert_eq!(app[0].nested_in, None);
    let expected = [
        (2, of("slots", Some(1)), false),
        (3, of("slots", Some(0)), true),
        (4, of("slot0", None), false),
    ];
    for (row, (number, nested_in, provisional)) in app[1..].iter().zip(expected) {
        assert_eq!(row.number, number, "{}", row.name);
        assert_eq!(row.service, "app.Display", "{}", row.name);
        assert!(!row.inline, "{}", row.name);
        assert_eq!(row.provisional, provisional, "{}", row.name);
        assert_eq!(row.nested_in, nested_in, "{}", row.name);
    }
}

/// The descriptor copies the catalog name of an instance row and does not
/// build it from the name of the outer row. The rows of this fixture make the
/// two differ: the instance names have the form that the catalog gives to an
/// inline service, under an outer row that is not inline. A compiled system
/// has no such pair.
#[test]
fn an_instance_row_keeps_the_name_the_catalog_wrote() {
    let rows = [
        Row("Screen", 1, None),
        Row(
            "service:app.Display.slots.0",
            2,
            Some((1, "slots", Some(0))),
        ),
        Row("service:app.Display.slot0", 3, Some((1, "slot0", None))),
    ];
    let (system, catalogs) =
        nested_fixture(&[("Screen", 1, "app.Display")], &rows, &["app.Display"]);
    let descriptor = owned_of(&lower(&system, "Prod", &[], &catalogs).expect("lowers"));
    assert_eq!(
        rows_of(&descriptor, "app"),
        [
            (1, "Screen".to_owned()),
            (2, "service:app.Display.slots.0".to_owned()),
            (3, "service:app.Display.slot0".to_owned()),
        ]
    );
}

#[test]
fn an_instance_of_an_unlisted_outer_interface_is_not_written() {
    let descriptor = nested();
    // The unlisted outer interface is number 5 and its instance number 6.
    for number in [5, 6] {
        assert!(
            descriptor
                .interfaces
                .iter()
                .all(|row| row.catalog != "app" || row.number != number),
            "{number}"
        );
    }
}

#[test]
fn the_provider_offers_each_instance_key_of_its_own_catalog() {
    let descriptor = nested();
    let offers = |component: &str| -> Vec<(String, u32)> {
        descriptor
            .instances
            .iter()
            .find(|instance| instance.component == component)
            .expect("placed")
            .offers
            .iter()
            .map(|key| (key.catalog.clone(), key.number))
            .collect()
    };
    // `lib` holds an outer interface number 1 and an instance number 5 of
    // it, which the provider does not offer.
    assert_eq!(
        offers("app.Panel"),
        (1..=4).map(|n| ("app".to_owned(), n)).collect::<Vec<_>>()
    );
    assert!(offers("app.Reader").is_empty());
    let reader = descriptor
        .instances
        .iter()
        .find(|instance| instance.component == "app.Reader")
        .expect("placed");
    assert_eq!(reader.maps, ["app"]);
    assert_eq!(
        rows_of(&descriptor, "lib"),
        [(1, "Aux".to_owned()), (5, "Aux.slots.0".to_owned())]
    );
}

/// Two outer interfaces of one catalog have instances, and the provider
/// offers one of the two: it offers no instance key of the other one.
#[test]
fn a_provider_offers_no_instance_key_of_an_interface_it_does_not_offer() {
    let rows = [
        Row("Screen", 1, None),
        Row("Screen.slots.0", 2, Some((1, "slots", Some(0)))),
        Row("Gauge", 4, None),
        Row("Gauge.dial", 5, Some((4, "dial", None))),
    ];
    let (system, catalogs) = nested_fixture(
        &[("Screen", 1, "app.Display"), ("Gauge", 4, "app.Gauges")],
        &rows,
        &["app.Display"],
    );
    let descriptor = owned_of(&lower(&system, "Prod", &[], &catalogs).expect("lowers"));
    assert_eq!(
        rows_of(&descriptor, "app").len(),
        4,
        "the descriptor lists both outer interfaces and their instances"
    );
    let panel = descriptor
        .instances
        .iter()
        .find(|instance| instance.component == "app.Panel")
        .expect("placed");
    let offered: Vec<(&str, u32)> = panel
        .offers
        .iter()
        .map(|key| (key.catalog.as_str(), key.number))
        .collect();
    assert_eq!(offered, [("app", 1), ("app", 2)]);
}

/// One provider offers a service in each catalog, and the instance key 5 of
/// `lib` falls after keys of `app`: the list is every key of the first region
/// by number, then every key of the second.
#[test]
fn offers_are_ordered_by_region_and_then_by_number() {
    let descriptor = nested_offering(&["app.Display", "lib.AuxService"]);
    let panel = descriptor
        .instances
        .iter()
        .find(|instance| instance.component == "app.Panel")
        .expect("placed");
    let offered: Vec<(&str, u32)> = panel
        .offers
        .iter()
        .map(|key| (key.catalog.as_str(), key.number))
        .collect();
    assert_eq!(
        offered,
        [
            ("app", 1),
            ("app", 2),
            ("app", 3),
            ("app", 4),
            ("lib", 1),
            ("lib", 5)
        ]
    );
}

#[test]
fn routes_and_links_stay_at_the_outer_interface() {
    let descriptor = nested();
    assert_eq!(descriptor.routes.len(), 1);
    assert_eq!(descriptor.links.len(), 1);
    assert!(descriptor.routes.iter().all(|route| route.number == 1));
    assert!(descriptor.links.iter().all(|link| link.number == 1));
}

/// Instance numbers sit on both sides of the number of a second outer
/// interface; the rows and the offers follow the number, not the order of
/// the catalog or the name.
#[test]
fn instance_numbers_interleave_with_outer_numbers() {
    let rows = [
        Row("Screen", 1, None),
        Row("Gauge", 5, None),
        Row("Screen.slots.0", 6, Some((1, "slots", Some(0)))),
        Row("Gauge.dial", 7, Some((5, "dial", None))),
        Row("Screen.slots.1", 4, Some((1, "slots", Some(1)))),
    ];
    let (mut system, catalogs) = nested_fixture(
        &[("Screen", 1, "app.Display"), ("Gauge", 5, "app.Gauges")],
        &rows,
        &["app.Display", "app.Gauges"],
    );
    system.regions[0].interfaces[1].inline = true;
    let descriptor = owned_of(&lower(&system, "Prod", &[], &catalogs).expect("lowers"));
    assert_eq!(
        rows_of(&descriptor, "app"),
        [
            (1, "Screen".to_owned()),
            (4, "Screen.slots.1".to_owned()),
            (5, "Gauge".to_owned()),
            (6, "Screen.slots.0".to_owned()),
            (7, "Gauge.dial".to_owned()),
        ]
    );
    let panel = &descriptor.instances[0];
    let offered: Vec<(&str, u32)> = panel
        .offers
        .iter()
        .map(|key| (key.catalog.as_str(), key.number))
        .collect();
    assert_eq!(
        offered,
        [("app", 1), ("app", 4), ("app", 5), ("app", 6), ("app", 7)]
    );
    // The instance row takes its service and inline flag from the outer row
    // of its own number, not from the first row of the region.
    let dial = descriptor
        .interfaces
        .iter()
        .find(|row| row.name == "Gauge.dial")
        .expect("row");
    assert_eq!(dial.nested_in.as_ref().map(|of| of.outer), Some(5));
    assert_eq!(dial.service, "app.Gauges");
    assert!(dial.inline);
}

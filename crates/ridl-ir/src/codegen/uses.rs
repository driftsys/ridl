//! The interface set of each component of a system.
//!
//! The set is derived from the system IR alone: the services a component
//! offers select the region entries it provides, and its `requires` lines
//! select the region entries it requires. Both resolve to the same
//! [`v1::InterfaceKey`] the deployment section uses.

use super::v1;
use crate::v2;

/// One interface a component uses.
#[derive(Clone, Debug, PartialEq)]
pub struct UsedInterface {
    /// The interface, with the number the region map assigns it.
    pub key: v1::InterfaceKey,
    /// True when the component offers the service that lists the interface.
    pub provided: bool,
    /// True when a `requires` line of the component names the interface.
    pub required: bool,
}

/// The interfaces of one component of the closure.
#[derive(Clone, Debug, PartialEq)]
pub struct ComponentInterfaces {
    /// The component's qualified name.
    pub component: String,
    /// The interfaces the component provides or requires, in region order and
    /// then interface number order, with no key twice.
    pub interfaces: Vec<UsedInterface>,
}

/// The interface set of every component of `system`, one entry per component
/// of `system.components` and in that order.
///
/// A `requires` line that matches no region entry gives no entry.
pub fn component_interfaces(system: &v2::System) -> Vec<ComponentInterfaces> {
    system
        .components
        .iter()
        .map(|component| ComponentInterfaces {
            component: component.qualified_name(),
            interfaces: interfaces_of(system, component),
        })
        .collect()
}

fn interfaces_of(system: &v2::System, component: &v2::Component) -> Vec<UsedInterface> {
    let mut used = Vec::new();
    for region in &system.regions {
        for interface in &region.interfaces {
            let provided = component
                .offers
                .iter()
                .any(|offer| offer.service == interface.service);
            let required = component.requires.iter().any(|require| {
                require.interface.as_ref().is_some_and(|reference| {
                    reference.catalog == region.catalog
                        && reference.name == interface.name
                        && reference.inline == interface.inline
                })
            });
            if provided || required {
                used.push(UsedInterface {
                    key: v1::InterfaceKey {
                        catalog: region.catalog.clone(),
                        number: interface.number,
                        name: interface.name.clone(),
                        inline: interface.inline,
                    },
                    provided,
                    required,
                });
            }
        }
    }
    used
}

#[cfg(test)]
mod tests {
    use super::{UsedInterface, component_interfaces};
    use crate::codegen::v1;
    use crate::v2;

    fn entry(name: &str, number: u32, inline: bool, service: &str) -> v2::RegionInterface {
        v2::RegionInterface {
            name: name.to_string(),
            number,
            inline,
            service: service.to_string(),
            ..Default::default()
        }
    }

    fn region(catalog: &str, interfaces: Vec<v2::RegionInterface>) -> v2::Region {
        v2::Region {
            catalog: catalog.to_string(),
            interfaces,
            ..Default::default()
        }
    }

    fn requires(catalog: &str, name: &str, inline: bool) -> v2::Require {
        v2::Require {
            interface: Some(v2::InterfaceRef {
                catalog: catalog.to_string(),
                name: name.to_string(),
                inline,
            }),
            ..Default::default()
        }
    }

    fn component(offers: &[&str], requires: Vec<v2::Require>) -> v2::Component {
        v2::Component {
            name: "Unit".to_string(),
            package: "veh.cabin".to_string(),
            offers: offers
                .iter()
                .map(|service| v2::Offer {
                    service: service.to_string(),
                    ..Default::default()
                })
                .collect(),
            requires,
            ..Default::default()
        }
    }

    fn system(regions: Vec<v2::Region>, components: Vec<v2::Component>) -> v2::System {
        v2::System {
            regions,
            components,
            ..Default::default()
        }
    }

    fn key(catalog: &str, number: u32, name: &str, inline: bool) -> v1::InterfaceKey {
        v1::InterfaceKey {
            catalog: catalog.to_string(),
            number,
            name: name.to_string(),
            inline,
        }
    }

    fn used(key: v1::InterfaceKey, provided: bool, required: bool) -> UsedInterface {
        UsedInterface {
            key,
            provided,
            required,
        }
    }

    #[test]
    fn provided_interfaces_are_those_of_the_offered_services() {
        let system = system(
            vec![region(
                "veh.cabin",
                vec![
                    entry("A", 1, false, "veh.cabin.Control"),
                    entry("B", 2, false, "veh.cabin.Control"),
                    entry("C", 3, false, "veh.cabin.Other"),
                ],
            )],
            vec![component(&["veh.cabin.Control"], vec![])],
        );
        let sets = component_interfaces(&system);
        assert_eq!(sets.len(), 1);
        assert_eq!(sets[0].component, "veh.cabin.Unit");
        assert_eq!(
            sets[0].interfaces,
            vec![
                used(key("veh.cabin", 1, "A", false), true, false),
                used(key("veh.cabin", 2, "B", false), true, false),
            ]
        );
    }

    #[test]
    fn a_required_interface_is_resolved_to_its_number() {
        let system = system(
            vec![region(
                "veh.cabin",
                vec![entry("Horn", 7, false, "veh.cabin.Signals")],
            )],
            vec![component(&[], vec![requires("veh.cabin", "Horn", false)])],
        );
        assert_eq!(
            component_interfaces(&system)[0].interfaces,
            vec![used(key("veh.cabin", 7, "Horn", false), false, true)]
        );
    }

    #[test]
    fn an_interface_offered_and_required_is_one_entry() {
        let system = system(
            vec![region(
                "veh.cabin",
                vec![entry("Horn", 7, false, "veh.cabin.Signals")],
            )],
            vec![component(
                &["veh.cabin.Signals"],
                vec![requires("veh.cabin", "Horn", false)],
            )],
        );
        assert_eq!(
            component_interfaces(&system)[0].interfaces,
            vec![used(key("veh.cabin", 7, "Horn", false), true, true)]
        );
    }

    #[test]
    fn two_requires_lines_for_one_interface_give_one_entry() {
        let system = system(
            vec![region(
                "veh.cabin",
                vec![entry("Horn", 7, false, "veh.cabin.Signals")],
            )],
            vec![component(
                &[],
                vec![
                    requires("veh.cabin", "Horn", false),
                    requires("veh.cabin", "Horn", false),
                ],
            )],
        );
        assert_eq!(
            component_interfaces(&system)[0].interfaces,
            vec![used(key("veh.cabin", 7, "Horn", false), false, true)]
        );
    }

    #[test]
    fn an_inline_interface_keeps_its_flag() {
        let regions = vec![region(
            "veh.cabin",
            vec![entry("veh.cabin.Signals", 1, true, "veh.cabin.Signals")],
        )];
        let matching = system(
            regions.clone(),
            vec![component(
                &[],
                vec![requires("veh.cabin", "veh.cabin.Signals", true)],
            )],
        );
        assert_eq!(
            component_interfaces(&matching)[0].interfaces,
            vec![used(
                key("veh.cabin", 1, "veh.cabin.Signals", true),
                false,
                true
            )]
        );
        let other_flag = system(
            regions,
            vec![component(
                &[],
                vec![requires("veh.cabin", "veh.cabin.Signals", false)],
            )],
        );
        assert!(component_interfaces(&other_flag)[0].interfaces.is_empty());
    }

    #[test]
    fn a_requires_line_without_a_region_gives_no_entry() {
        let system = system(
            vec![region(
                "veh.cabin",
                vec![entry("Horn", 7, false, "veh.cabin.Signals")],
            )],
            vec![component(
                &[],
                vec![requires("veh.cabin", "Missing", false)],
            )],
        );
        assert!(component_interfaces(&system)[0].interfaces.is_empty());
    }

    #[test]
    fn a_component_without_interfaces_has_an_empty_list() {
        let system = system(
            vec![region(
                "veh.cabin",
                vec![entry("Horn", 7, false, "veh.cabin.Signals")],
            )],
            vec![component(&[], vec![])],
        );
        let sets = component_interfaces(&system);
        assert_eq!(sets.len(), 1);
        assert!(sets[0].interfaces.is_empty());
    }

    #[test]
    fn entries_follow_region_order_then_number() {
        // The offered interface (`R`) is in the last region, after the
        // required ones, so the order is not "offered first".
        let system = system(
            vec![
                region(
                    "aaa.first",
                    vec![
                        entry("P", 1, false, "other.Service"),
                        entry("Q", 4, false, "other.Service"),
                    ],
                ),
                region("bbb.second", vec![entry("R", 2, false, "bbb.second.S")]),
            ],
            vec![component(
                &["bbb.second.S"],
                // The lines are written in the reverse of the region order.
                vec![
                    requires("aaa.first", "Q", false),
                    requires("aaa.first", "P", false),
                ],
            )],
        );
        let numbers: Vec<(String, u32)> = component_interfaces(&system)[0]
            .interfaces
            .iter()
            .map(|used| (used.key.catalog.clone(), used.key.number))
            .collect();
        assert_eq!(
            numbers,
            vec![
                ("aaa.first".to_string(), 1),
                ("aaa.first".to_string(), 4),
                ("bbb.second".to_string(), 2),
            ]
        );
    }

    #[test]
    fn a_requires_line_matches_only_the_catalog_it_names() {
        let system = system(
            vec![
                region(
                    "aaa.first",
                    vec![entry("Horn", 1, false, "aaa.first.Signals")],
                ),
                region(
                    "bbb.second",
                    vec![entry("Horn", 2, false, "bbb.second.Signals")],
                ),
            ],
            vec![component(
                &[],
                vec![
                    requires("bbb.second", "Horn", false),
                    requires("ccc.third", "Horn", false),
                ],
            )],
        );
        assert_eq!(
            component_interfaces(&system)[0].interfaces,
            vec![used(key("bbb.second", 2, "Horn", false), false, true)]
        );
    }
}

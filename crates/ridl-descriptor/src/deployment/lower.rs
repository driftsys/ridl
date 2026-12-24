//! Lowers one deployment of a system, and the catalog descriptors of its
//! closure, into a deployment descriptor buffer.
//!
//! Most lists are a direct projection of a field of the system IR, in the
//! order the IR holds it. The interface rows of a region are its region
//! interfaces and the instance rows of its embedded catalog whose outer
//! interface the region lists, together in (number, name) order. The `maps`
//! of an instance is the list of the codegen deployment section
//! ([`ridl_ir::codegen::lower_deployment`]). Its `offers` is the section's
//! list plus the keys of the instances of each offered outer key, in region
//! order and then number order.

use std::collections::BTreeMap;
use std::fmt;

use ridl_ir::v2;

use super::{
    Attribute, AttributeValue, Component, Crossing, DeployedInterface, Deployment, EmbeddedCatalog,
    Endpoint, Instance, InterfaceKey, Link, MAX_ATTRIBUTE_DEPTH, Machine, NestedOf, Route,
    SCHEMA_VERSION, Surface, SurfaceDirection, finish, verify,
};

/// Why a deployment cannot be lowered.
#[derive(Debug)]
pub enum DeploymentLowerError {
    /// The system has no deployment of this name.
    UnknownDeployment(String),
    /// The caller gave no catalog descriptor for this region.
    MissingCatalog(String),
    /// The catalog descriptor given for this region is not a valid catalog
    /// descriptor.
    InvalidCatalog {
        catalog: String,
        source: crate::VerifyError,
    },
    /// The hash of the catalog descriptor given for this region is not the
    /// region's hash. Both come from one build, so this is an internal error.
    HashMismatch { catalog: String },
    /// A backend key's value nests lists deeper than the verifier accepts
    /// ([`MAX_ATTRIBUTE_DEPTH`]). `ns` and `key` name the attribute.
    AttributeTooDeep { ns: String, key: String },
    /// The system IR holds a value the deployment schema cannot express. The
    /// text names what was found.
    Internal(String),
}

impl fmt::Display for DeploymentLowerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownDeployment(name) => write!(f, "the system has no deployment `{name}`"),
            Self::MissingCatalog(name) => {
                write!(f, "no catalog descriptor was given for region `{name}`")
            }
            Self::InvalidCatalog { catalog, source } => write!(
                f,
                "the catalog descriptor of `{catalog}` is refused: {source}"
            ),
            Self::HashMismatch { catalog } => write!(
                f,
                "the catalog descriptor of `{catalog}` does not carry the hash of its region"
            ),
            Self::AttributeTooDeep { ns, key } => write!(
                f,
                "the value of the backend key `{ns}.{key}` nests lists deeper than \
                 {MAX_ATTRIBUTE_DEPTH} levels"
            ),
            Self::Internal(what) => write!(f, "internal error: {what}"),
        }
    }
}

impl std::error::Error for DeploymentLowerError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::InvalidCatalog { source, .. } => Some(source),
            _ => None,
        }
    }
}

/// Builds the descriptor of the deployment of `system` named `deployment`.
///
/// `packages` is what [`ridl_ir::codegen::lower_deployment`] takes.
/// `catalogs` maps each region's catalog name to the bytes of its catalog
/// descriptor; the bytes are embedded unchanged, after a check that the
/// catalog's hash is the region's hash.
pub fn lower(
    system: &v2::System,
    deployment: &str,
    packages: &[&v2::Package],
    catalogs: &BTreeMap<String, Vec<u8>>,
) -> Result<Vec<u8>, DeploymentLowerError> {
    let declared = system
        .deployments
        .iter()
        .find(|candidate| candidate.name == deployment)
        .ok_or_else(|| DeploymentLowerError::UnknownDeployment(deployment.to_owned()))?;
    let section = ridl_ir::codegen::lower_deployment(system, deployment, packages)
        .ok_or_else(|| DeploymentLowerError::UnknownDeployment(deployment.to_owned()))?;

    let mut embedded = Vec::new();
    let mut interfaces = Vec::new();
    // The instance numbers of each outer interface, by (catalog, outer number).
    let mut nested: BTreeMap<(String, u32), Vec<u32>> = BTreeMap::new();
    for region in &system.regions {
        let bytes = catalogs
            .get(&region.catalog)
            .ok_or_else(|| DeploymentLowerError::MissingCatalog(region.catalog.clone()))?;
        let mismatch = || DeploymentLowerError::HashMismatch {
            catalog: region.catalog.clone(),
        };
        let view = crate::verify(bytes).map_err(|source| DeploymentLowerError::InvalidCatalog {
            catalog: region.catalog.clone(),
            source,
        })?;
        if view.hash().map_err(|_| mismatch())? != region.hash.as_slice() {
            return Err(mismatch());
        }
        embedded.push(EmbeddedCatalog {
            name: region.catalog.clone(),
            hash: region.hash.clone(),
            bytes: bytes.clone(),
        });
        let outer: BTreeMap<u32, &v2::RegionInterface> = region
            .interfaces
            .iter()
            .map(|interface| (interface.number, interface))
            .collect();
        let rows =
            instance_rows(view, &outer).map_err(|source| DeploymentLowerError::InvalidCatalog {
                catalog: region.catalog.clone(),
                source,
            })?;
        let start = interfaces.len();
        for interface in &region.interfaces {
            interfaces.push(DeployedInterface {
                catalog: region.catalog.clone(),
                number: interface.number,
                name: interface.name.clone(),
                inline: interface.inline,
                provisional: interface.provisional,
                service: interface.service.clone(),
                nested_in: None,
            });
        }
        for InstanceRow {
            name,
            number,
            provisional,
            of,
            owner,
        } in rows
        {
            nested
                .entry((region.catalog.clone(), of.outer))
                .or_default()
                .push(number);
            interfaces.push(DeployedInterface {
                catalog: region.catalog.clone(),
                number,
                name,
                inline: owner.inline,
                provisional,
                service: owner.service.clone(),
                nested_in: Some(Box::new(of)),
            });
        }
        // The interfaces of a region are already in number order, so this sort
        // moves no row of a system without nested members. It places each
        // instance row at its own number between the outer interfaces.
        interfaces[start..].sort_by(|a, b| (a.number, &a.name).cmp(&(b.number, &b.name)));
    }

    let instances = section
        .instances
        .iter()
        .zip(&declared.placements)
        .map(|(instance, placement)| {
            if instance.number <= 0 {
                return Err(DeploymentLowerError::Internal(format!(
                    "instance `{}/{}` has no positive number in the system",
                    instance.component, instance.instance
                )));
            }
            Ok(Instance {
                component: instance.component.clone(),
                instance: instance.instance.clone(),
                machine: instance.machine.clone(),
                external: instance.external,
                attributes: attributes(&placement.attributes)?,
                offers: offers_with_instances(system, &nested, &instance.offers),
                maps: instance.maps.clone(),
                number: instance.number,
                provisional: instance.provisional,
            })
        })
        .collect::<Result<Vec<_>, DeploymentLowerError>>()?;

    let descriptor = Deployment {
        version: SCHEMA_VERSION,
        system: section.system,
        name: declared.name.clone(),
        package: declared.package.clone(),
        catalogs: embedded,
        interfaces,
        machines: declared
            .machines
            .iter()
            .map(|machine| {
                Ok(Machine {
                    name: machine.name.clone(),
                    external: machine.external,
                    labels: machine.labels.clone(),
                    attributes: attributes(&machine.attributes)?,
                })
            })
            .collect::<Result<_, DeploymentLowerError>>()?,
        components: system
            .components
            .iter()
            .map(|component| {
                Ok(Component {
                    name: component.qualified_name(),
                    implicit: component.implicit,
                    external: component.external,
                    instances: component.instances.clone(),
                    labels: component.labels.clone(),
                    attributes: attributes(&component.attributes)?,
                })
            })
            .collect::<Result<_, DeploymentLowerError>>()?,
        instances,
        links: declared
            .links
            .iter()
            .map(|link| lower_link(system, link))
            .collect::<Result<_, _>>()?,
        routes: declared
            .routes
            .iter()
            .map(|route| Route {
                catalog: route.catalog.clone(),
                number: route.interface_number,
                ordinal: route.member_ordinal,
                interface: route.interface.clone(),
                member: route.member.clone(),
                service: route.service.clone(),
                producers: route.producers.iter().map(endpoint).collect(),
            })
            .collect(),
        surface: declared
            .surface
            .iter()
            .map(|surface| lower_surface(declared, surface))
            .collect::<Result<_, _>>()?,
        system_attributes: attributes(&system.attributes)?,
        attributes: attributes(&declared.attributes)?,
    };
    let bytes = finish(&descriptor);
    // The reader refuses what the verifier refuses, so a buffer that fails
    // here would be written and then be unreadable.
    verify(&bytes).map_err(|error| DeploymentLowerError::Internal(error.to_string()))?;
    Ok(bytes)
}

/// One row of a nested instance.
struct InstanceRow<'a> {
    name: String,
    number: u32,
    provisional: bool,
    /// The reference to the outer interface, the member and the index.
    of: NestedOf,
    /// The region interface of the outer interface.
    owner: &'a v2::RegionInterface,
}

/// The instance rows of one verified catalog whose outer number is a key of
/// `outer`, each with its outer interface, in catalog order.
fn instance_rows<'a>(
    view: crate::CatalogRef<'_>,
    outer: &BTreeMap<u32, &'a v2::RegionInterface>,
) -> Result<Vec<InstanceRow<'a>>, crate::VerifyError> {
    let invalid = crate::VerifyError::Invalid;
    let mut rows = Vec::new();
    for interface in view.interfaces().map_err(invalid)? {
        let interface = interface.map_err(invalid)?;
        let Some(of) = interface.nested_in().map_err(invalid)? else {
            continue;
        };
        let of = NestedOf {
            outer: of.outer().map_err(invalid)?,
            member: of.member().map_err(invalid)?.to_owned(),
            index: of.index().map_err(invalid)?,
        };
        if let Some(owner) = outer.get(&of.outer) {
            rows.push(InstanceRow {
                name: interface.name().map_err(invalid)?.to_owned(),
                number: interface.number().map_err(invalid)?,
                provisional: interface.provisional().map_err(invalid)?,
                of,
                owner,
            });
        }
    }
    Ok(rows)
}

/// The keys the codegen section lists, and the instance keys of each offered
/// outer interface, in region order and then number order.
fn offers_with_instances(
    system: &v2::System,
    nested: &BTreeMap<(String, u32), Vec<u32>>,
    section: &[ridl_ir::codegen::v1::InterfaceKey],
) -> Vec<InterfaceKey> {
    let mut offers: Vec<InterfaceKey> = section
        .iter()
        .flat_map(|key| {
            let instances = nested
                .get(&(key.catalog.clone(), key.number))
                .into_iter()
                .flatten();
            std::iter::once(key.number)
                .chain(instances.copied())
                .map(|number| InterfaceKey {
                    catalog: key.catalog.clone(),
                    number,
                })
        })
        .collect();
    let region = |key: &InterfaceKey| {
        system
            .regions
            .iter()
            .position(|region| region.catalog == key.catalog)
    };
    // The section lists the keys in region order and then number order, so
    // this sort moves no key of a system without nested members. It places
    // each instance key at its own number.
    offers.sort_by_key(|key| (region(key), key.number));
    offers
}

fn endpoint(endpoint: &v2::Endpoint) -> Endpoint {
    Endpoint {
        component: endpoint.component.clone(),
        instance: endpoint.instance.clone(),
        machine: endpoint.machine.clone(),
    }
}

/// The link's catalog and name come from its interface reference; the number
/// is read from the region map, which carries the identity the routing key
/// uses. The attributes are those of the consumer's `requires` line, which is
/// the link's attribute site.
///
/// A link with no interface, no consumer or no producer, or whose interface
/// is in no region, is refused with [`DeploymentLowerError::Internal`]: the
/// lowering fails instead of choosing a default.
fn lower_link(system: &v2::System, link: &v2::Link) -> Result<Link, DeploymentLowerError> {
    let missing = |what: &str| {
        DeploymentLowerError::Internal(format!("the link of `{}` has no {what}", link.service))
    };
    let interface = link.interface.clone().ok_or_else(|| missing("interface"))?;
    let consumer = link.consumer.clone().ok_or_else(|| missing("consumer"))?;
    let producer = link.producer.clone().ok_or_else(|| missing("producer"))?;
    let number = system
        .regions
        .iter()
        .filter(|region| region.catalog == interface.catalog)
        .flat_map(|region| &region.interfaces)
        .find(|candidate| candidate.name == interface.name && candidate.inline == interface.inline)
        .map(|candidate| candidate.number)
        .ok_or_else(|| {
            DeploymentLowerError::Internal(format!(
                "the link of `{}` names interface `{}` of catalog `{}`, which no region holds",
                link.service, interface.name, interface.catalog
            ))
        })?;
    let line = system
        .components
        .iter()
        .find(|component| component.qualified_name() == consumer.component)
        .into_iter()
        .flat_map(|component| &component.requires)
        .find(|require| {
            require.interface.as_ref() == link.interface.as_ref()
                && require.service == link.service
                && (require.producer.is_empty() || require.producer == producer.component)
        });
    let crossing = match v2::Crossing::try_from(link.crossing) {
        Ok(v2::Crossing::SameMachine) => Crossing::SameMachine,
        Ok(v2::Crossing::DifferentMachine) => Crossing::DifferentMachine,
        Ok(v2::Crossing::OffBoard) => Crossing::OffBoard,
        Ok(v2::Crossing::Unspecified) | Err(_) => {
            return Err(DeploymentLowerError::Internal(format!(
                "the link of `{}` from `{}` to `{}` has the crossing value {}, which the \
                 deployment schema cannot express",
                link.service, consumer.component, producer.component, link.crossing
            )));
        }
    };
    Ok(Link {
        catalog: interface.catalog,
        number,
        service: link.service.clone(),
        consumer: Box::new(endpoint(&consumer)),
        producer: Box::new(endpoint(&producer)),
        crossing,
        attributes: line.map_or_else(|| Ok(Vec::new()), |line| attributes(&line.attributes))?,
    })
}

/// `link` is the index of the equal link in the deployment's link list.
fn lower_surface(
    deployment: &v2::Deployment,
    surface: &v2::Surface,
) -> Result<Surface, DeploymentLowerError> {
    let index = surface
        .link
        .as_ref()
        .and_then(|link| {
            deployment
                .links
                .iter()
                .position(|candidate| candidate == link)
        })
        .ok_or_else(|| {
            DeploymentLowerError::Internal(format!(
                "a surface entry of deployment `{}` names a link that is not in its link list",
                deployment.name
            ))
        })?;
    let link = u32::try_from(index).map_err(|_| {
        DeploymentLowerError::Internal(format!(
            "link index {index} of deployment `{}` does not fit in 32 bits",
            deployment.name
        ))
    })?;
    let direction = match v2::SurfaceDirection::try_from(surface.direction) {
        Ok(v2::SurfaceDirection::ExternalConsumes) => SurfaceDirection::ExternalConsumes,
        Ok(v2::SurfaceDirection::ExternalOffers) => SurfaceDirection::ExternalOffers,
        Ok(v2::SurfaceDirection::Unspecified) | Err(_) => {
            return Err(DeploymentLowerError::Internal(format!(
                "a surface entry of deployment `{}` has the direction value {}, which the \
                 deployment schema cannot express",
                deployment.name, surface.direction
            )));
        }
    };
    Ok(Surface { link, direction })
}

fn attributes(attributes: &[v2::Attribute]) -> Result<Vec<Attribute>, DeploymentLowerError> {
    attributes
        .iter()
        .map(|attribute| {
            let value = attribute
                .value
                .as_ref()
                .map(|value| attribute_value(value, 1, attribute).map(Box::new))
                .transpose()?;
            Ok(Attribute {
                ns: attribute.namespace.clone(),
                key: attribute.key.clone(),
                value,
            })
        })
        .collect()
}

/// `depth` counts the way the verifier does: the value of an attribute is at
/// depth 1 and each list wrapper adds 1, so a scalar inside 15 lists is at
/// depth 16, the deepest the verifier accepts.
fn attribute_value(
    value: &v2::AttributeValue,
    depth: usize,
    owner: &v2::Attribute,
) -> Result<AttributeValue, DeploymentLowerError> {
    if depth > MAX_ATTRIBUTE_DEPTH {
        return Err(DeploymentLowerError::AttributeTooDeep {
            ns: owner.namespace.clone(),
            key: owner.key.clone(),
        });
    }
    match &value.kind {
        Some(v2::attribute_value::Kind::Scalar(text)) => Ok(AttributeValue {
            scalar: Some(text.clone()),
            list: None,
        }),
        Some(v2::attribute_value::Kind::List(list)) => Ok(AttributeValue {
            scalar: None,
            list: Some(
                list.items
                    .iter()
                    .map(|item| attribute_value(item, depth + 1, owner))
                    .collect::<Result<_, _>>()?,
            ),
        }),
        None => Err(DeploymentLowerError::Internal(format!(
            "the value of the backend key `{}.{}` is neither a scalar nor a list",
            owner.namespace, owner.key
        ))),
    }
}

//! The table of interfaces a component provides and requires.
//!
//! Generated code describes each component of a system as a type that
//! implements [`Component`]. Its [`Component::CATALOGS`] constant lists, per
//! catalog the component uses, the catalog reference, the bytes of the catalog
//! descriptor, and one [`InterfaceUse`] per interface with the [`Role`] the
//! component has on it. A runtime client reads the table to learn what to
//! attach for a component.
//!
//! The structs are `#[non_exhaustive]` and have `const` constructors, because
//! generated code builds them in a `const` from another crate.

use crate::contract::{CatalogRef, Interface, InterfaceNo, Member};

/// The role a component has on an interface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Role {
    /// The component provides the interface.
    Provided,
    /// The component requires the interface.
    Required,
    /// The component both provides and requires the interface.
    Both,
}

/// One interface a component uses, with the constants of its descriptor and
/// the component's role on it.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct InterfaceUse {
    /// The catalog that holds the interface.
    pub catalog: &'static CatalogRef,
    /// The interface's number in its catalog.
    pub number: InterfaceNo,
    /// The interface's name.
    pub name: &'static str,
    /// The interface's members.
    pub members: &'static [Member],
    /// The component's role on the interface.
    pub role: Role,
}

impl InterfaceUse {
    /// Builds the entry of interface `I` for a component with the given
    /// `role`, copying the constants of `I`.
    pub const fn of<I: Interface>(role: Role) -> Self {
        Self {
            catalog: I::CATALOG,
            number: I::NUMBER,
            name: I::NAME,
            members: I::MEMBERS,
            role,
        }
    }
}

/// One catalog a component uses, with the interfaces it uses from that
/// catalog.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct CatalogUse {
    /// The catalog reference.
    pub catalog: &'static CatalogRef,
    /// The bytes of the catalog descriptor.
    pub descriptor: &'static [u8],
    /// The interfaces the component uses from the catalog.
    pub interfaces: &'static [InterfaceUse],
}

impl CatalogUse {
    /// Builds the entry of one catalog.
    pub const fn new(
        catalog: &'static CatalogRef,
        descriptor: &'static [u8],
        interfaces: &'static [InterfaceUse],
    ) -> Self {
        Self {
            catalog,
            descriptor,
            interfaces,
        }
    }
}

/// A component of a system, as generated code describes it.
pub trait Component {
    /// One entry per catalog the component uses.
    const CATALOGS: &'static [CatalogUse];
}

#[cfg(test)]
mod tests {
    use super::{CatalogUse, InterfaceUse, Role};
    use crate::contract::{
        CatalogHash, CatalogRef, Interface, InterfaceNo, Kind, Member, Ordinal, PayloadInfo,
    };

    static CATALOG: CatalogRef = CatalogRef {
        name: "vehicle",
        hash: CatalogHash([1; 32]),
    };

    struct Speed;

    impl Interface for Speed {
        const CATALOG: &'static CatalogRef = &CATALOG;
        const NUMBER: InterfaceNo = InterfaceNo(7);
        const PROVISIONAL: bool = false;
        const NAME: &'static str = "Speed";
        const MEMBERS: &'static [Member] = &[Member {
            ordinal: Ordinal(1),
            kind: Kind::Signal,
            name: "current",
            timing: None,
            payloads: &[PayloadInfo { type_name: "Kmh" }],
            streams: &[],
        }];
    }

    #[test]
    fn an_interface_use_copies_the_interface_constants() {
        let u = InterfaceUse::of::<Speed>(Role::Required);
        assert_eq!(u.number, InterfaceNo(7));
        assert_eq!(u.name, Speed::NAME);
        assert_eq!(u.members.len(), 1);
        assert_eq!(u.catalog.name, "vehicle");
        assert_eq!(u.role, Role::Required);
    }

    #[test]
    fn a_table_is_usable_in_a_const() {
        const T: &[CatalogUse] = &[CatalogUse::new(
            Speed::CATALOG,
            b"x",
            &[InterfaceUse::of::<Speed>(Role::Both)],
        )];
        assert_eq!(T[0].catalog.name, "vehicle");
        assert_eq!(T[0].descriptor, b"x");
        assert_eq!(T[0].interfaces[0].role, Role::Both);
    }
}

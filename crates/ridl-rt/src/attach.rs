//! The table of interfaces a component provides and requires.
//!
//! Generated code describes each component of a system as a type that
//! implements [`Component`]. Its [`Component::CATALOGS`] constant lists, per
//! catalog the component uses, the catalog reference, the bytes of the catalog
//! descriptor, and one [`InterfaceUse`] per interface with the [`Role`] the
//! component has on it. A runtime client reads the table to learn what to
//! attach for a component.
//!
//! A component's start-up code obtains typed faces from a [`PortSource`]
//! through the provided methods of [`Component`].
//! Generated code implements [`Provides`] and [`Requires`] for each interface
//! the system declares the component provides or requires, and the methods
//! accept only those interfaces.
//!
//! The structs are `#[non_exhaustive]` and have `const` constructors, because
//! generated code builds them in a `const` from another crate.

use crate::contract::{CatalogRef, Interface, InterfaceHash, InterfaceNo, Member, NestedInstance};
use crate::face::{Bind, ConsumerFace, ProviderFace};

/// The role a component has on an interface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Role {
    /// The component provides the interface.
    Provided,
    /// The component requires the interface.
    Required,
    /// The component both provides and requires the interface. In generated
    /// code this is a component that requires an interface listed by a service
    /// it offers.
    Both,
}

/// One interface a component uses, with the constants of its descriptor and
/// the component's role on it.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct InterfaceUse {
    /// The interface hash. The outer interface hash covers nested instance rows.
    pub hash: Option<InterfaceHash>,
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
            hash: I::HASH,
            number: I::NUMBER,
            name: I::NAME,
            members: I::MEMBERS,
            role,
        }
    }

    /// Builds the entry of one instance of a nested member of interface `I`
    /// for a component with the given `role`: the catalog of `I`, and the
    /// number, the name and the members of `instance`.
    pub const fn instance<I: Interface>(instance: &'static NestedInstance, role: Role) -> Self {
        Self {
            catalog: I::CATALOG,
            hash: None,
            number: instance.number,
            name: instance.name,
            members: instance.members,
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

/// Hands out ports. The source holds no session, connection set-up or retry of
/// its own; whether a call attaches is the source's own matter. A source that
/// wraps an attached runtime hands out a port of it, and a source that
/// attaches on each call (the node source of `ridl-loopback` does) returns the
/// port of that attachment.
pub trait PortSource {
    /// The port the source hands out.
    type Port;
    /// The error the source returns when it cannot hand out a port.
    type Error;

    /// The port that provides interface `I`.
    fn producer<I: Interface>(&self) -> Result<Self::Port, Self::Error>;

    /// A port that consumes from `catalog`. Each call returns its own port.
    fn consumer(&self, catalog: &CatalogRef) -> Result<Self::Port, Self::Error>;

    /// Opens a consumer port for `I`. By default this requests its whole catalog.
    fn consumer_for<I: Interface>(&self) -> Result<Self::Port, Self::Error> {
        self.consumer(I::CATALOG)
    }
}

/// The system declares that the component provides `I`.
pub trait Provides<I: Interface> {}

/// The system declares that the component requires `I`.
pub trait Requires<I: Interface> {}

/// A component of a system, as generated code describes it.
///
/// The four provided methods bind faces and ports from a [`PortSource`]. Each
/// accepts only an interface for which the component implements [`Provides`]
/// or [`Requires`], and the two that bind a face accept only a face of the
/// matching side: [`ProviderFace`] for `provide` and [`ConsumerFace`] for
/// `require`. The examples on each method show a call that compiles and the
/// calls that do not.
pub trait Component {
    /// One entry per catalog the component uses.
    const CATALOGS: &'static [CatalogUse];

    /// Binds a provider face (a publisher) of an interface the component
    /// provides, over the producer port `source` hands out for it.
    ///
    /// The face must be a [`ProviderFace`] of an interface the component
    /// [`Provides`]. In the examples, `Cruise` provides `Brake` and requires
    /// `Speed`. The first binds a publisher of `Brake`. The second does not
    /// compile, because a client is a consumer face. The third does not
    /// compile, because `Cruise` does not provide `Speed`.
    ///
    /// ```
    /// # use ridl_rt::attach::{CatalogUse, Component, PortSource, Provides, Requires};
    /// # use ridl_rt::contract::{CatalogHash, CatalogRef, Interface, InterfaceNo, Member};
    /// # use ridl_rt::face::{Bind, ConsumerFace, Face, ProviderFace};
    /// # static C: CatalogRef = CatalogRef { name: "c", hash: CatalogHash([0; 32]) };
    /// # struct Speed;
    /// # struct Brake;
    /// # impl Interface for Speed { const CATALOG: &'static CatalogRef = &C; const NUMBER: InterfaceNo = InterfaceNo(1); const PROVISIONAL: bool = false; const NAME: &'static str = "Speed"; const MEMBERS: &'static [Member] = &[]; }
    /// # impl Interface for Brake { const CATALOG: &'static CatalogRef = &C; const NUMBER: InterfaceNo = InterfaceNo(2); const PROVISIONAL: bool = false; const NAME: &'static str = "Brake"; const MEMBERS: &'static [Member] = &[]; }
    /// # struct S;
    /// # impl PortSource for S { type Port = (); type Error = (); fn producer<I: Interface>(&self) -> Result<(), ()> { Ok(()) } fn consumer(&self, _: &CatalogRef) -> Result<(), ()> { Ok(()) } }
    /// # macro_rules! face { ($f:ident, $i:ident, $side:ident) => {
    /// #     struct $f<P>(P);
    /// #     impl<P> Bind for $f<P> { type Port = P; fn new(p: P) -> Self { $f(p) } }
    /// #     impl<P> Face for $f<P> { type Interface = $i; }
    /// #     impl<P> $side for $f<P> {}
    /// # }; }
    /// # face!(SpeedPub, Speed, ProviderFace);
    /// # face!(SpeedCli, Speed, ConsumerFace);
    /// # face!(BrakePub, Brake, ProviderFace);
    /// # face!(BrakeCli, Brake, ConsumerFace);
    /// # struct Cruise;
    /// # impl Component for Cruise { const CATALOGS: &'static [CatalogUse] = &[]; }
    /// # impl Requires<Speed> for Cruise {}
    /// # impl Provides<Brake> for Cruise {}
    /// # let s = S;
    /// let _p = Cruise::provide::<BrakePub<_>, _>(&s).unwrap();
    /// ```
    ///
    /// ```compile_fail
    /// # use ridl_rt::attach::{CatalogUse, Component, PortSource, Provides, Requires};
    /// # use ridl_rt::contract::{CatalogHash, CatalogRef, Interface, InterfaceNo, Member};
    /// # use ridl_rt::face::{Bind, ConsumerFace, Face, ProviderFace};
    /// # static C: CatalogRef = CatalogRef { name: "c", hash: CatalogHash([0; 32]) };
    /// # struct Speed;
    /// # struct Brake;
    /// # impl Interface for Speed { const CATALOG: &'static CatalogRef = &C; const NUMBER: InterfaceNo = InterfaceNo(1); const PROVISIONAL: bool = false; const NAME: &'static str = "Speed"; const MEMBERS: &'static [Member] = &[]; }
    /// # impl Interface for Brake { const CATALOG: &'static CatalogRef = &C; const NUMBER: InterfaceNo = InterfaceNo(2); const PROVISIONAL: bool = false; const NAME: &'static str = "Brake"; const MEMBERS: &'static [Member] = &[]; }
    /// # struct S;
    /// # impl PortSource for S { type Port = (); type Error = (); fn producer<I: Interface>(&self) -> Result<(), ()> { Ok(()) } fn consumer(&self, _: &CatalogRef) -> Result<(), ()> { Ok(()) } }
    /// # macro_rules! face { ($f:ident, $i:ident, $side:ident) => {
    /// #     struct $f<P>(P);
    /// #     impl<P> Bind for $f<P> { type Port = P; fn new(p: P) -> Self { $f(p) } }
    /// #     impl<P> Face for $f<P> { type Interface = $i; }
    /// #     impl<P> $side for $f<P> {}
    /// # }; }
    /// # face!(SpeedPub, Speed, ProviderFace);
    /// # face!(SpeedCli, Speed, ConsumerFace);
    /// # face!(BrakePub, Brake, ProviderFace);
    /// # face!(BrakeCli, Brake, ConsumerFace);
    /// # struct Cruise;
    /// # impl Component for Cruise { const CATALOGS: &'static [CatalogUse] = &[]; }
    /// # impl Requires<Speed> for Cruise {}
    /// # impl Provides<Brake> for Cruise {}
    /// # let s = S;
    /// let _p = Cruise::provide::<BrakeCli<_>, _>(&s).unwrap();
    /// ```
    ///
    /// ```compile_fail
    /// # use ridl_rt::attach::{CatalogUse, Component, PortSource, Provides, Requires};
    /// # use ridl_rt::contract::{CatalogHash, CatalogRef, Interface, InterfaceNo, Member};
    /// # use ridl_rt::face::{Bind, ConsumerFace, Face, ProviderFace};
    /// # static C: CatalogRef = CatalogRef { name: "c", hash: CatalogHash([0; 32]) };
    /// # struct Speed;
    /// # struct Brake;
    /// # impl Interface for Speed { const CATALOG: &'static CatalogRef = &C; const NUMBER: InterfaceNo = InterfaceNo(1); const PROVISIONAL: bool = false; const NAME: &'static str = "Speed"; const MEMBERS: &'static [Member] = &[]; }
    /// # impl Interface for Brake { const CATALOG: &'static CatalogRef = &C; const NUMBER: InterfaceNo = InterfaceNo(2); const PROVISIONAL: bool = false; const NAME: &'static str = "Brake"; const MEMBERS: &'static [Member] = &[]; }
    /// # struct S;
    /// # impl PortSource for S { type Port = (); type Error = (); fn producer<I: Interface>(&self) -> Result<(), ()> { Ok(()) } fn consumer(&self, _: &CatalogRef) -> Result<(), ()> { Ok(()) } }
    /// # macro_rules! face { ($f:ident, $i:ident, $side:ident) => {
    /// #     struct $f<P>(P);
    /// #     impl<P> Bind for $f<P> { type Port = P; fn new(p: P) -> Self { $f(p) } }
    /// #     impl<P> Face for $f<P> { type Interface = $i; }
    /// #     impl<P> $side for $f<P> {}
    /// # }; }
    /// # face!(SpeedPub, Speed, ProviderFace);
    /// # face!(SpeedCli, Speed, ConsumerFace);
    /// # face!(BrakePub, Brake, ProviderFace);
    /// # face!(BrakeCli, Brake, ConsumerFace);
    /// # struct Cruise;
    /// # impl Component for Cruise { const CATALOGS: &'static [CatalogUse] = &[]; }
    /// # impl Requires<Speed> for Cruise {}
    /// # impl Provides<Brake> for Cruise {}
    /// # let s = S;
    /// let _p = Cruise::provide::<SpeedPub<_>, _>(&s).unwrap();
    /// ```
    fn provide<F, S>(source: &S) -> Result<F, S::Error>
    where
        S: PortSource,
        F: Bind<Port = S::Port> + ProviderFace,
        Self: Provides<F::Interface>,
    {
        source.producer::<F::Interface>().map(F::new)
    }

    /// Binds a consumer face (a client) of an interface the component
    /// requires, over a new consumer port for the interface.
    ///
    /// The face must be a [`ConsumerFace`] of an interface the component
    /// [`Requires`]. In the examples, `Cruise` provides `Brake` and requires
    /// `Speed`. The first binds a client of `Speed`. The second does not
    /// compile, because a publisher is a provider face. The third does not
    /// compile, because `Cruise` does not require `Brake`.
    ///
    /// ```
    /// # use ridl_rt::attach::{CatalogUse, Component, PortSource, Provides, Requires};
    /// # use ridl_rt::contract::{CatalogHash, CatalogRef, Interface, InterfaceNo, Member};
    /// # use ridl_rt::face::{Bind, ConsumerFace, Face, ProviderFace};
    /// # static C: CatalogRef = CatalogRef { name: "c", hash: CatalogHash([0; 32]) };
    /// # struct Speed;
    /// # struct Brake;
    /// # impl Interface for Speed { const CATALOG: &'static CatalogRef = &C; const NUMBER: InterfaceNo = InterfaceNo(1); const PROVISIONAL: bool = false; const NAME: &'static str = "Speed"; const MEMBERS: &'static [Member] = &[]; }
    /// # impl Interface for Brake { const CATALOG: &'static CatalogRef = &C; const NUMBER: InterfaceNo = InterfaceNo(2); const PROVISIONAL: bool = false; const NAME: &'static str = "Brake"; const MEMBERS: &'static [Member] = &[]; }
    /// # struct S;
    /// # impl PortSource for S { type Port = (); type Error = (); fn producer<I: Interface>(&self) -> Result<(), ()> { Ok(()) } fn consumer(&self, _: &CatalogRef) -> Result<(), ()> { Ok(()) } }
    /// # macro_rules! face { ($f:ident, $i:ident, $side:ident) => {
    /// #     struct $f<P>(P);
    /// #     impl<P> Bind for $f<P> { type Port = P; fn new(p: P) -> Self { $f(p) } }
    /// #     impl<P> Face for $f<P> { type Interface = $i; }
    /// #     impl<P> $side for $f<P> {}
    /// # }; }
    /// # face!(SpeedPub, Speed, ProviderFace);
    /// # face!(SpeedCli, Speed, ConsumerFace);
    /// # face!(BrakePub, Brake, ProviderFace);
    /// # face!(BrakeCli, Brake, ConsumerFace);
    /// # struct Cruise;
    /// # impl Component for Cruise { const CATALOGS: &'static [CatalogUse] = &[]; }
    /// # impl Requires<Speed> for Cruise {}
    /// # impl Provides<Brake> for Cruise {}
    /// # let s = S;
    /// let _c = Cruise::require::<SpeedCli<_>, _>(&s).unwrap();
    /// ```
    ///
    /// ```compile_fail
    /// # use ridl_rt::attach::{CatalogUse, Component, PortSource, Provides, Requires};
    /// # use ridl_rt::contract::{CatalogHash, CatalogRef, Interface, InterfaceNo, Member};
    /// # use ridl_rt::face::{Bind, ConsumerFace, Face, ProviderFace};
    /// # static C: CatalogRef = CatalogRef { name: "c", hash: CatalogHash([0; 32]) };
    /// # struct Speed;
    /// # struct Brake;
    /// # impl Interface for Speed { const CATALOG: &'static CatalogRef = &C; const NUMBER: InterfaceNo = InterfaceNo(1); const PROVISIONAL: bool = false; const NAME: &'static str = "Speed"; const MEMBERS: &'static [Member] = &[]; }
    /// # impl Interface for Brake { const CATALOG: &'static CatalogRef = &C; const NUMBER: InterfaceNo = InterfaceNo(2); const PROVISIONAL: bool = false; const NAME: &'static str = "Brake"; const MEMBERS: &'static [Member] = &[]; }
    /// # struct S;
    /// # impl PortSource for S { type Port = (); type Error = (); fn producer<I: Interface>(&self) -> Result<(), ()> { Ok(()) } fn consumer(&self, _: &CatalogRef) -> Result<(), ()> { Ok(()) } }
    /// # macro_rules! face { ($f:ident, $i:ident, $side:ident) => {
    /// #     struct $f<P>(P);
    /// #     impl<P> Bind for $f<P> { type Port = P; fn new(p: P) -> Self { $f(p) } }
    /// #     impl<P> Face for $f<P> { type Interface = $i; }
    /// #     impl<P> $side for $f<P> {}
    /// # }; }
    /// # face!(SpeedPub, Speed, ProviderFace);
    /// # face!(SpeedCli, Speed, ConsumerFace);
    /// # face!(BrakePub, Brake, ProviderFace);
    /// # face!(BrakeCli, Brake, ConsumerFace);
    /// # struct Cruise;
    /// # impl Component for Cruise { const CATALOGS: &'static [CatalogUse] = &[]; }
    /// # impl Requires<Speed> for Cruise {}
    /// # impl Provides<Brake> for Cruise {}
    /// # let s = S;
    /// let _c = Cruise::require::<SpeedPub<_>, _>(&s).unwrap();
    /// ```
    ///
    /// ```compile_fail
    /// # use ridl_rt::attach::{CatalogUse, Component, PortSource, Provides, Requires};
    /// # use ridl_rt::contract::{CatalogHash, CatalogRef, Interface, InterfaceNo, Member};
    /// # use ridl_rt::face::{Bind, ConsumerFace, Face, ProviderFace};
    /// # static C: CatalogRef = CatalogRef { name: "c", hash: CatalogHash([0; 32]) };
    /// # struct Speed;
    /// # struct Brake;
    /// # impl Interface for Speed { const CATALOG: &'static CatalogRef = &C; const NUMBER: InterfaceNo = InterfaceNo(1); const PROVISIONAL: bool = false; const NAME: &'static str = "Speed"; const MEMBERS: &'static [Member] = &[]; }
    /// # impl Interface for Brake { const CATALOG: &'static CatalogRef = &C; const NUMBER: InterfaceNo = InterfaceNo(2); const PROVISIONAL: bool = false; const NAME: &'static str = "Brake"; const MEMBERS: &'static [Member] = &[]; }
    /// # struct S;
    /// # impl PortSource for S { type Port = (); type Error = (); fn producer<I: Interface>(&self) -> Result<(), ()> { Ok(()) } fn consumer(&self, _: &CatalogRef) -> Result<(), ()> { Ok(()) } }
    /// # macro_rules! face { ($f:ident, $i:ident, $side:ident) => {
    /// #     struct $f<P>(P);
    /// #     impl<P> Bind for $f<P> { type Port = P; fn new(p: P) -> Self { $f(p) } }
    /// #     impl<P> Face for $f<P> { type Interface = $i; }
    /// #     impl<P> $side for $f<P> {}
    /// # }; }
    /// # face!(SpeedPub, Speed, ProviderFace);
    /// # face!(SpeedCli, Speed, ConsumerFace);
    /// # face!(BrakePub, Brake, ProviderFace);
    /// # face!(BrakeCli, Brake, ConsumerFace);
    /// # struct Cruise;
    /// # impl Component for Cruise { const CATALOGS: &'static [CatalogUse] = &[]; }
    /// # impl Requires<Speed> for Cruise {}
    /// # impl Provides<Brake> for Cruise {}
    /// # let s = S;
    /// let _c = Cruise::require::<BrakeCli<_>, _>(&s).unwrap();
    /// ```
    fn require<F, S>(source: &S) -> Result<F, S::Error>
    where
        S: PortSource,
        F: Bind<Port = S::Port> + ConsumerFace,
        Self: Requires<F::Interface>,
    {
        source.consumer_for::<F::Interface>().map(F::new)
    }

    /// The producer port of `I`, for `serve`, which takes the user's provider.
    ///
    /// The component must implement [`Provides`] for `I`. In the examples,
    /// `Cruise` provides `Brake` and requires `Speed`: the port of `Brake` is
    /// returned, and the port of `Speed` does not compile.
    ///
    /// ```
    /// # use ridl_rt::attach::{CatalogUse, Component, PortSource, Provides, Requires};
    /// # use ridl_rt::contract::{CatalogHash, CatalogRef, Interface, InterfaceNo, Member};
    /// # use ridl_rt::face::{Bind, ConsumerFace, Face, ProviderFace};
    /// # static C: CatalogRef = CatalogRef { name: "c", hash: CatalogHash([0; 32]) };
    /// # struct Speed;
    /// # struct Brake;
    /// # impl Interface for Speed { const CATALOG: &'static CatalogRef = &C; const NUMBER: InterfaceNo = InterfaceNo(1); const PROVISIONAL: bool = false; const NAME: &'static str = "Speed"; const MEMBERS: &'static [Member] = &[]; }
    /// # impl Interface for Brake { const CATALOG: &'static CatalogRef = &C; const NUMBER: InterfaceNo = InterfaceNo(2); const PROVISIONAL: bool = false; const NAME: &'static str = "Brake"; const MEMBERS: &'static [Member] = &[]; }
    /// # struct S;
    /// # impl PortSource for S { type Port = (); type Error = (); fn producer<I: Interface>(&self) -> Result<(), ()> { Ok(()) } fn consumer(&self, _: &CatalogRef) -> Result<(), ()> { Ok(()) } }
    /// # macro_rules! face { ($f:ident, $i:ident, $side:ident) => {
    /// #     struct $f<P>(P);
    /// #     impl<P> Bind for $f<P> { type Port = P; fn new(p: P) -> Self { $f(p) } }
    /// #     impl<P> Face for $f<P> { type Interface = $i; }
    /// #     impl<P> $side for $f<P> {}
    /// # }; }
    /// # face!(SpeedPub, Speed, ProviderFace);
    /// # face!(SpeedCli, Speed, ConsumerFace);
    /// # face!(BrakePub, Brake, ProviderFace);
    /// # face!(BrakeCli, Brake, ConsumerFace);
    /// # struct Cruise;
    /// # impl Component for Cruise { const CATALOGS: &'static [CatalogUse] = &[]; }
    /// # impl Requires<Speed> for Cruise {}
    /// # impl Provides<Brake> for Cruise {}
    /// # let s = S;
    /// let _p = Cruise::producer_port::<Brake, _>(&s).unwrap();
    /// ```
    ///
    /// ```compile_fail
    /// # use ridl_rt::attach::{CatalogUse, Component, PortSource, Provides, Requires};
    /// # use ridl_rt::contract::{CatalogHash, CatalogRef, Interface, InterfaceNo, Member};
    /// # use ridl_rt::face::{Bind, ConsumerFace, Face, ProviderFace};
    /// # static C: CatalogRef = CatalogRef { name: "c", hash: CatalogHash([0; 32]) };
    /// # struct Speed;
    /// # struct Brake;
    /// # impl Interface for Speed { const CATALOG: &'static CatalogRef = &C; const NUMBER: InterfaceNo = InterfaceNo(1); const PROVISIONAL: bool = false; const NAME: &'static str = "Speed"; const MEMBERS: &'static [Member] = &[]; }
    /// # impl Interface for Brake { const CATALOG: &'static CatalogRef = &C; const NUMBER: InterfaceNo = InterfaceNo(2); const PROVISIONAL: bool = false; const NAME: &'static str = "Brake"; const MEMBERS: &'static [Member] = &[]; }
    /// # struct S;
    /// # impl PortSource for S { type Port = (); type Error = (); fn producer<I: Interface>(&self) -> Result<(), ()> { Ok(()) } fn consumer(&self, _: &CatalogRef) -> Result<(), ()> { Ok(()) } }
    /// # macro_rules! face { ($f:ident, $i:ident, $side:ident) => {
    /// #     struct $f<P>(P);
    /// #     impl<P> Bind for $f<P> { type Port = P; fn new(p: P) -> Self { $f(p) } }
    /// #     impl<P> Face for $f<P> { type Interface = $i; }
    /// #     impl<P> $side for $f<P> {}
    /// # }; }
    /// # face!(SpeedPub, Speed, ProviderFace);
    /// # face!(SpeedCli, Speed, ConsumerFace);
    /// # face!(BrakePub, Brake, ProviderFace);
    /// # face!(BrakeCli, Brake, ConsumerFace);
    /// # struct Cruise;
    /// # impl Component for Cruise { const CATALOGS: &'static [CatalogUse] = &[]; }
    /// # impl Requires<Speed> for Cruise {}
    /// # impl Provides<Brake> for Cruise {}
    /// # let s = S;
    /// let _p = Cruise::producer_port::<Speed, _>(&s).unwrap();
    /// ```
    fn producer_port<I, S>(source: &S) -> Result<S::Port, S::Error>
    where
        I: Interface,
        S: PortSource,
        Self: Provides<I>,
    {
        source.producer::<I>()
    }

    /// A consumer port for `I`, for code that uses the port traits directly.
    ///
    /// The component must implement [`Requires`] for `I`. In the examples,
    /// `Cruise` provides `Brake` and requires `Speed`: the port of `Speed` is
    /// returned, and the port of `Brake` does not compile.
    ///
    /// ```
    /// # use ridl_rt::attach::{CatalogUse, Component, PortSource, Provides, Requires};
    /// # use ridl_rt::contract::{CatalogHash, CatalogRef, Interface, InterfaceNo, Member};
    /// # use ridl_rt::face::{Bind, ConsumerFace, Face, ProviderFace};
    /// # static C: CatalogRef = CatalogRef { name: "c", hash: CatalogHash([0; 32]) };
    /// # struct Speed;
    /// # struct Brake;
    /// # impl Interface for Speed { const CATALOG: &'static CatalogRef = &C; const NUMBER: InterfaceNo = InterfaceNo(1); const PROVISIONAL: bool = false; const NAME: &'static str = "Speed"; const MEMBERS: &'static [Member] = &[]; }
    /// # impl Interface for Brake { const CATALOG: &'static CatalogRef = &C; const NUMBER: InterfaceNo = InterfaceNo(2); const PROVISIONAL: bool = false; const NAME: &'static str = "Brake"; const MEMBERS: &'static [Member] = &[]; }
    /// # struct S;
    /// # impl PortSource for S { type Port = (); type Error = (); fn producer<I: Interface>(&self) -> Result<(), ()> { Ok(()) } fn consumer(&self, _: &CatalogRef) -> Result<(), ()> { Ok(()) } }
    /// # macro_rules! face { ($f:ident, $i:ident, $side:ident) => {
    /// #     struct $f<P>(P);
    /// #     impl<P> Bind for $f<P> { type Port = P; fn new(p: P) -> Self { $f(p) } }
    /// #     impl<P> Face for $f<P> { type Interface = $i; }
    /// #     impl<P> $side for $f<P> {}
    /// # }; }
    /// # face!(SpeedPub, Speed, ProviderFace);
    /// # face!(SpeedCli, Speed, ConsumerFace);
    /// # face!(BrakePub, Brake, ProviderFace);
    /// # face!(BrakeCli, Brake, ConsumerFace);
    /// # struct Cruise;
    /// # impl Component for Cruise { const CATALOGS: &'static [CatalogUse] = &[]; }
    /// # impl Requires<Speed> for Cruise {}
    /// # impl Provides<Brake> for Cruise {}
    /// # let s = S;
    /// let _p = Cruise::consumer_port::<Speed, _>(&s).unwrap();
    /// ```
    ///
    /// ```compile_fail
    /// # use ridl_rt::attach::{CatalogUse, Component, PortSource, Provides, Requires};
    /// # use ridl_rt::contract::{CatalogHash, CatalogRef, Interface, InterfaceNo, Member};
    /// # use ridl_rt::face::{Bind, ConsumerFace, Face, ProviderFace};
    /// # static C: CatalogRef = CatalogRef { name: "c", hash: CatalogHash([0; 32]) };
    /// # struct Speed;
    /// # struct Brake;
    /// # impl Interface for Speed { const CATALOG: &'static CatalogRef = &C; const NUMBER: InterfaceNo = InterfaceNo(1); const PROVISIONAL: bool = false; const NAME: &'static str = "Speed"; const MEMBERS: &'static [Member] = &[]; }
    /// # impl Interface for Brake { const CATALOG: &'static CatalogRef = &C; const NUMBER: InterfaceNo = InterfaceNo(2); const PROVISIONAL: bool = false; const NAME: &'static str = "Brake"; const MEMBERS: &'static [Member] = &[]; }
    /// # struct S;
    /// # impl PortSource for S { type Port = (); type Error = (); fn producer<I: Interface>(&self) -> Result<(), ()> { Ok(()) } fn consumer(&self, _: &CatalogRef) -> Result<(), ()> { Ok(()) } }
    /// # macro_rules! face { ($f:ident, $i:ident, $side:ident) => {
    /// #     struct $f<P>(P);
    /// #     impl<P> Bind for $f<P> { type Port = P; fn new(p: P) -> Self { $f(p) } }
    /// #     impl<P> Face for $f<P> { type Interface = $i; }
    /// #     impl<P> $side for $f<P> {}
    /// # }; }
    /// # face!(SpeedPub, Speed, ProviderFace);
    /// # face!(SpeedCli, Speed, ConsumerFace);
    /// # face!(BrakePub, Brake, ProviderFace);
    /// # face!(BrakeCli, Brake, ConsumerFace);
    /// # struct Cruise;
    /// # impl Component for Cruise { const CATALOGS: &'static [CatalogUse] = &[]; }
    /// # impl Requires<Speed> for Cruise {}
    /// # impl Provides<Brake> for Cruise {}
    /// # let s = S;
    /// let _p = Cruise::consumer_port::<Brake, _>(&s).unwrap();
    /// ```
    fn consumer_port<I, S>(source: &S) -> Result<S::Port, S::Error>
    where
        I: Interface,
        S: PortSource,
        Self: Requires<I>,
    {
        source.consumer_for::<I>()
    }
}

#[cfg(test)]
mod tests {
    use super::{CatalogUse, InterfaceUse, Role};
    use crate::contract::{
        CatalogHash, CatalogRef, Interface, InterfaceNo, Kind, Member, NestedInstance, Ordinal,
        PayloadInfo,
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

    const SLOT_MEMBERS: &[Member] = &[Member {
        ordinal: Ordinal(1),
        kind: Kind::Command,
        name: "open",
        timing: None,
        payloads: &[],
        streams: &[],
    }];

    /// An interface with one nested instance, numbered apart from the outer
    /// interface, whose members are not the outer interface's.
    struct Seats;

    impl Interface for Seats {
        const HASH: Option<super::InterfaceHash> = Some(super::InterfaceHash([7; 32]));
        const CATALOG: &'static CatalogRef = &CATALOG;
        const NUMBER: InterfaceNo = InterfaceNo(4);
        const PROVISIONAL: bool = false;
        const NAME: &'static str = "S";
        const MEMBERS: &'static [Member] = &[];
        const NESTED: &'static [NestedInstance] = &[NestedInstance::new(
            InterfaceNo(7),
            "S.slots.0",
            SLOT_MEMBERS,
        )];
    }

    #[test]
    fn an_instance_use_copies_the_instance() {
        const U: InterfaceUse = InterfaceUse::instance::<Seats>(&Seats::NESTED[0], Role::Provided);
        assert_eq!(InterfaceUse::of::<Seats>(Role::Provided).hash, Seats::HASH);
        assert_eq!(U.hash, None);
        assert_eq!(U.number, InterfaceNo(7));
        assert_eq!(U.name, "S.slots.0");
        assert!(core::ptr::eq(U.members, SLOT_MEMBERS));
        assert!(core::ptr::eq(U.catalog, Seats::CATALOG));
        assert_eq!(U.role, Role::Provided);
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

    mod binds {
        use super::{Speed, CATALOG};
        use crate::attach::{Component, PortSource, Provides, Requires};
        use crate::contract::{CatalogHash, CatalogRef, Interface, InterfaceNo, Member};
        use crate::face::{Bind, ConsumerFace, Face, ProviderFace};
        use core::cell::Cell;

        static BRAKE_CATALOG: CatalogRef = CatalogRef {
            name: "chassis",
            hash: CatalogHash([2; 32]),
        };

        struct Brake;

        impl Interface for Brake {
            const CATALOG: &'static CatalogRef = &BRAKE_CATALOG;
            const NUMBER: InterfaceNo = InterfaceNo(3);
            const PROVISIONAL: bool = false;
            const NAME: &'static str = "Brake";
            const MEMBERS: &'static [Member] = &[];
        }

        /// The port the test source returns: which call produced it.
        #[derive(Debug, PartialEq, Eq)]
        enum Port {
            Producer(&'static str),
            Consumer(&'static str),
        }

        #[derive(Debug, PartialEq, Eq)]
        struct Failed;

        #[derive(Default)]
        struct Source {
            producers: Cell<u32>,
            consumers: Cell<u32>,
            last_catalog: Cell<Option<&'static str>>,
            fail: bool,
        }

        impl PortSource for Source {
            type Port = Port;
            type Error = Failed;

            fn producer<I: Interface>(&self) -> Result<Port, Failed> {
                self.producers.set(self.producers.get() + 1);
                if self.fail {
                    return Err(Failed);
                }
                Ok(Port::Producer(I::NAME))
            }

            fn consumer(&self, catalog: &CatalogRef) -> Result<Port, Failed> {
                self.consumers.set(self.consumers.get() + 1);
                let name = if catalog == Speed::CATALOG {
                    "vehicle"
                } else if catalog == Brake::CATALOG {
                    "chassis"
                } else {
                    "other"
                };
                self.last_catalog.set(Some(name));
                if self.fail {
                    return Err(Failed);
                }
                Ok(Port::Consumer(name))
            }
        }

        #[test]
        fn both_consumer_methods_request_the_interface() {
            struct PerInterface;
            impl PortSource for PerInterface {
                type Port = Port;
                type Error = Failed;
                fn producer<I: Interface>(&self) -> Result<Port, Failed> {
                    Err(Failed)
                }
                fn consumer(&self, _: &CatalogRef) -> Result<Port, Failed> {
                    Err(Failed)
                }
                fn consumer_for<I: Interface>(&self) -> Result<Port, Failed> {
                    Ok(Port::Consumer(I::NAME))
                }
            }
            let client = Cruise::require::<SpeedClient<Port>, _>(&PerInterface);
            assert_eq!(client.map(|c| c.0), Ok(Port::Consumer(Speed::NAME)));
            assert_eq!(
                Cruise::consumer_port::<Speed, _>(&PerInterface),
                Ok(Port::Consumer(Speed::NAME))
            );
        }

        struct SpeedClient<P>(P);

        impl<P> Bind for SpeedClient<P> {
            type Port = P;
            fn new(port: P) -> Self {
                SpeedClient(port)
            }
        }

        impl<P> Face for SpeedClient<P> {
            type Interface = Speed;
        }

        impl<P> ConsumerFace for SpeedClient<P> {}

        struct BrakePublisher<P>(P);

        impl<P> Bind for BrakePublisher<P> {
            type Port = P;
            fn new(port: P) -> Self {
                BrakePublisher(port)
            }
        }

        impl<P> Face for BrakePublisher<P> {
            type Interface = Brake;
        }

        impl<P> ProviderFace for BrakePublisher<P> {}

        struct Cruise;

        impl Component for Cruise {
            const CATALOGS: &'static [crate::attach::CatalogUse] = &[];
        }
        impl Requires<Speed> for Cruise {}
        impl Provides<Brake> for Cruise {}

        #[test]
        fn require_asks_the_source_for_a_consumer_port_of_the_catalog() {
            let s = Source::default();
            let c: SpeedClient<Port> = Cruise::require(&s).unwrap();
            assert_eq!(c.0, Port::Consumer(CATALOG.name));
            assert_eq!(s.consumers.get(), 1);
            assert_eq!(s.producers.get(), 0);
            assert_eq!(s.last_catalog.get(), Some("vehicle"));
        }

        #[test]
        fn provide_asks_the_source_for_the_producer_port_of_the_interface() {
            let s = Source::default();
            let p: BrakePublisher<Port> = Cruise::provide(&s).unwrap();
            assert_eq!(p.0, Port::Producer("Brake"));
            assert_eq!(s.producers.get(), 1);
            assert_eq!(s.consumers.get(), 0);
        }

        #[test]
        fn two_requires_get_two_ports() {
            let s = Source::default();
            let a: SpeedClient<Port> = Cruise::require(&s).unwrap();
            let b: SpeedClient<Port> = Cruise::require(&s).unwrap();
            assert_eq!(a.0, Port::Consumer("vehicle"));
            assert_eq!(b.0, Port::Consumer("vehicle"));
            assert_eq!(s.consumers.get(), 2);
        }

        #[test]
        fn a_source_error_is_returned() {
            let s = Source {
                fail: true,
                ..Source::default()
            };
            assert!(matches!(
                Cruise::require::<SpeedClient<Port>, _>(&s),
                Err(Failed)
            ));
            assert!(matches!(
                Cruise::provide::<BrakePublisher<Port>, _>(&s),
                Err(Failed)
            ));
            assert_eq!(Cruise::producer_port::<Brake, _>(&s), Err(Failed));
            assert_eq!(Cruise::consumer_port::<Speed, _>(&s), Err(Failed));
        }

        #[test]
        fn producer_port_and_consumer_port_return_the_raw_port() {
            let s = Source::default();
            assert_eq!(
                Cruise::producer_port::<Brake, _>(&s),
                Ok(Port::Producer("Brake"))
            );
            assert_eq!(
                Cruise::consumer_port::<Speed, _>(&s),
                Ok(Port::Consumer("vehicle"))
            );
            assert_eq!(s.producers.get(), 1);
            assert_eq!(s.consumers.get(), 1);
        }
    }
}

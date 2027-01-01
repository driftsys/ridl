//! Descriptor-based attachments to one machine's catalog stores.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard};

use attachment::Ports;
use ridl_descriptor::acceptance::{decide, Verdict};
use ridl_descriptor::deployment;
use ridl_rt::attach::PortSource;
use ridl_rt::contract::{
    CatalogHash, CatalogRef, InstanceNo, Interface, InterfaceNo, Ordinal, Signal, Tolerance,
};
use ridl_rt::port::{ScopedPort, Side};

use crate::{ClockSource, Loopback};
mod attachment;
pub use attachment::Attachment;

// Only unit tests can pause an attach after its conflict check.
#[cfg(test)]
std::thread_local! {
    static AFTER_CONFLICT_CHECK: std::cell::RefCell<Option<Box<dyn FnOnce()>>> =
        const { std::cell::RefCell::new(None) };
}

type CatalogKey = (&'static str, CatalogHash);
type Reservations = Arc<Mutex<BTreeMap<i32, usize>>>;

fn reservations(state: &Reservations) -> MutexGuard<'_, BTreeMap<i32, usize>> {
    state
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// A failure to construct a machine's node.
#[derive(Debug)]
#[non_exhaustive]
pub enum NodeError {
    /// The descriptor or an embedded catalog failed verification.
    InvalidDescriptor(deployment::VerifyError),
    /// The requested machine is absent from the descriptor.
    UnknownMachine,
    /// An offer or map names a catalog not embedded in the descriptor.
    MissingCatalog,
    /// A tolerance names a catalog that this node holds no store for.
    UnknownCatalog,
}
impl fmt::Display for NodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidDescriptor(e) => write!(f, "invalid deployment descriptor: {e}"),
            Self::UnknownMachine => f.write_str("unknown machine"),
            Self::MissingCatalog => f.write_str("an offer or map names a missing catalog"),
            Self::UnknownCatalog => f.write_str("the node holds no store for the catalog"),
        }
    }
}
impl std::error::Error for NodeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::InvalidDescriptor(e) => Some(e),
            _ => None,
        }
    }
}

/// A refusal to attach an identity to a catalog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum AttachError {
    /// The positive instance is not placed on this machine.
    UnknownInstance,
    /// No local store has this catalog name and hash.
    UnknownCatalog,
    /// The instance neither offers nor maps this catalog.
    CatalogNotGranted,
    /// An attachment of the opposite identity is still alive.
    IdentityConflict,
    /// No single granted store of the catalog name accepts the interface that
    /// the call names.
    InterfaceRefused,
}
impl fmt::Display for AttachError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::UnknownInstance => "unknown local instance",
            Self::UnknownCatalog => "unknown local catalog",
            Self::CatalogNotGranted => "catalog not granted to instance",
            Self::InterfaceRefused => "interface refused",
            Self::IdentityConflict => "opposite identity is attached",
        })
    }
}
impl std::error::Error for AttachError {}

/// Records the timing of every member of the catalog that has one,
/// so that a read of a signal on `store` reports `Fresh` or `Stale` as
/// [`Loopback::register`] does for a generated interface.
///
/// A fractional bound is rounded to the nearest microsecond with halves away
/// from zero. A member whose `min_us` or `max_us` is written with a minus sign
/// (including `-0`, `-0.0` and a value that underflows to it), is not a number,
/// is not finite, or does not fit the clock type is left untimed here, and
/// reads `Unbounded`. A generated descriptor differs: `ridl-backend-rust`
/// refuses a bound that does not read as an `i64` count of microseconds, a
/// fractional one included, and keeps a negative one as a negative `Duration`.
/// The checker refuses a source that would carry either (ridl §2.1, §9.2).
fn record_timings(store: &Loopback, catalog: ridl_descriptor::CatalogRef<'_>) {
    use ridl_descriptor::TimingMode as Wire;
    use ridl_rt::contract::{Timing, TimingMode};
    use ridl_rt::sample::Duration;
    let micros = |text: Option<&str>| -> Option<Option<Duration>> {
        let Some(t) = text else {
            return Some(None);
        };
        // A bound written with a minus sign is untimed, "-0" and "-0.0" too.
        if t.starts_with('-') {
            return None;
        }
        if let Ok(us) = t.parse::<i64>() {
            return Some(Some(Duration(us)));
        }
        let value = t.parse::<f64>().ok()?;
        // 2^63 is the first value that no longer fits an i64.
        (!value.is_sign_negative() && value.round() < 9_223_372_036_854_775_808.0)
            .then(|| Some(Duration(value.round() as i64)))
    };
    let mut shared = crate::handle::lock(&store.shared);
    for interface in catalog.interfaces().expect("verified") {
        let interface = interface.expect("verified");
        let number = InterfaceNo(interface.number().expect("verified"));
        for member in interface.members().expect("verified") {
            let member = member.expect("verified");
            let Some(timing) = member.timing().expect("verified") else {
                continue;
            };
            let mode = match timing.mode().expect("verified") {
                Wire::StrictPeriodic => TimingMode::StrictPeriodic,
                _ => TimingMode::Range,
            };
            let (Some(min), Some(max)) = (
                micros(timing.min_us().expect("verified")),
                micros(timing.max_us().expect("verified")),
            ) else {
                continue;
            };
            shared.set_timing(
                (number, Ordinal(member.ordinal().expect("verified"))),
                Timing { mode, min, max },
            );
        }
    }
}

/// The catalog stores and attachment grants of one machine.
///
/// Available with `node`. `debug` additionally permits twins and read-only
/// listeners. Stores and reservations outlive this value while attachments live.
pub struct Node {
    stores: BTreeMap<CatalogKey, Loopback>,
    descriptors: BTreeMap<CatalogKey, ridl_descriptor::CatalogRef<'static>>,
    grants: BTreeMap<i32, BTreeSet<CatalogKey>>,
    reservations: Reservations,
}
impl Node {
    /// Verifies the descriptor before selecting the machine and its catalogs.
    /// The bytes remain alive because catalog names borrow them.
    pub fn from_descriptor(bytes: &'static [u8], machine: &str) -> Result<Self, NodeError> {
        Self::from_descriptor_with_clock(bytes, machine, || ClockSource::Manual)
    }

    /// As [`from_descriptor`](Node::from_descriptor), with each store reading
    /// its time from the source `clock` returns. `clock` is called once per
    /// store, so a source that is not shared by the stores (a counter, for
    /// example) is a new one each time.
    pub fn from_descriptor_with_clock(
        bytes: &'static [u8],
        machine: &str,
        clock: impl Fn() -> ClockSource,
    ) -> Result<Self, NodeError> {
        let view = deployment::verify(bytes).map_err(NodeError::InvalidDescriptor)?;
        if !view
            .machines()
            .expect("verified")
            .into_iter()
            .any(|m| m.expect("verified").name().expect("verified") == machine)
        {
            return Err(NodeError::UnknownMachine);
        }
        let catalogs: Vec<_> = view
            .catalogs()
            .expect("verified")
            .into_iter()
            .map(|c| {
                let c = c.expect("verified");
                (
                    c.name().expect("verified"),
                    CatalogHash(
                        c.hash()
                            .expect("verified")
                            .try_into()
                            .expect("verified hash"),
                    ),
                    c.bytes().expect("verified"),
                )
            })
            .collect();
        let mut grants = BTreeMap::new();
        let mut descriptors = BTreeMap::new();
        let mut stores = BTreeMap::new();
        for instance in view.instances().expect("verified") {
            let instance = instance.expect("verified");
            if instance.machine().expect("verified") != machine {
                continue;
            }
            let mut names = BTreeSet::new();
            for offer in instance.offers().expect("verified") {
                names.insert(offer.expect("verified").catalog().expect("verified"));
            }
            for name in instance.maps().expect("verified") {
                names.insert(name.expect("verified"));
            }
            let mut granted = BTreeSet::new();
            for name in names {
                let mut found = false;
                for &(embedded_name, hash, embedded_bytes) in &catalogs {
                    if embedded_name != name {
                        continue;
                    }
                    found = true;
                    let key = (embedded_name, hash);
                    granted.insert(key);
                    stores.entry(key).or_insert_with(|| {
                        let store = Loopback::with_clock(
                            CatalogRef {
                                name: embedded_name,
                                hash,
                            },
                            clock(),
                        );
                        let catalog = ridl_descriptor::verify(embedded_bytes).expect("verified");
                        descriptors.insert(key, catalog);
                        record_timings(&store, catalog);
                        store
                    });
                }
                if !found {
                    return Err(NodeError::MissingCatalog);
                }
            }
            grants.insert(instance.number().expect("verified"), granted);
        }
        Ok(Self {
            stores,
            descriptors,
            grants,
            reservations: Arc::new(Mutex::new(BTreeMap::new())),
        })
    }

    /// The machine's deduplicated catalogs, ordered by name and hash.
    pub fn catalogs(&self) -> impl Iterator<Item = &CatalogRef> {
        use ridl_rt::port::Attached;
        self.stores.values().map(|store| store.catalog())
    }

    /// Sets the tolerance of every signal of every store of this node that has
    /// no tolerance of its own. It starts as [`Tolerance::DEFAULT`].
    ///
    /// The change applies to every attachment, made before or after.
    pub fn set_tolerance(&self, tolerance: Tolerance) {
        for store in self.stores.values() {
            store.set_tolerance(tolerance);
        }
    }

    /// Sets the tolerance of the signal `M`, in the store of the catalog
    /// `M::Iface::CATALOG`, under the interface number `M::Iface::NUMBER`.
    ///
    /// It returns [`NodeError::UnknownCatalog`] when the node holds no store
    /// for that catalog.
    pub fn set_signal_tolerance<M: Signal>(&self, tolerance: Tolerance) -> Result<(), NodeError> {
        self.set_signal_tolerance_at(
            <M::Iface as Interface>::CATALOG,
            <M::Iface as Interface>::NUMBER,
            M::MEMBER.ordinal,
            tolerance,
        )
    }

    /// Sets the tolerance of the signal `ordinal` under the interface number
    /// `iface`, in the store of `catalog`. It names one instance of a nested
    /// interface, which a marker type does not.
    ///
    /// It returns [`NodeError::UnknownCatalog`] when the node holds no store
    /// for `catalog`.
    pub fn set_signal_tolerance_at(
        &self,
        catalog: &CatalogRef,
        iface: InterfaceNo,
        ordinal: Ordinal,
        tolerance: Tolerance,
    ) -> Result<(), NodeError> {
        let store = self
            .stores
            .get(&(catalog.name, catalog.hash))
            .ok_or(NodeError::UnknownCatalog)?;
        store.set_signal_tolerance_at(iface, ordinal, tolerance);
        Ok(())
    }

    /// Attaches with the instance's grant and reserves its identity across catalogs.
    pub fn attach(&self, who: InstanceNo, catalog: &CatalogRef) -> Result<Attachment, AttachError> {
        self.attach_with(
            who,
            catalog,
            |_| Err(AttachError::UnknownCatalog),
            Ports::Plain,
        )
    }

    fn attach_with(
        &self,
        who: InstanceNo,
        catalog: &CatalogRef,
        fallback: impl FnOnce(Option<&BTreeSet<CatalogKey>>) -> Result<CatalogKey, AttachError>,
        wrap: impl FnOnce(Loopback) -> Ports,
    ) -> Result<Attachment, AttachError> {
        let number = who.get();
        let listener = is_listener(who);
        let positive = if listener {
            number
        } else {
            if number < 0 && !cfg!(feature = "debug") {
                return Err(AttachError::UnknownInstance);
            }
            number.checked_abs().ok_or(AttachError::UnknownInstance)?
        };
        let grant = if listener {
            None
        } else {
            Some(
                self.grants
                    .get(&positive)
                    .ok_or(AttachError::UnknownInstance)?,
            )
        };
        let exact = (catalog.name, catalog.hash);
        let key = if self.stores.contains_key(&exact) {
            exact
        } else {
            fallback(grant)?
        };
        let store = self.stores.get(&key).ok_or(AttachError::UnknownCatalog)?;
        if grant.is_some_and(|g| !g.contains(&key)) {
            return Err(AttachError::CatalogNotGranted);
        }
        {
            let mut counts = reservations(&self.reservations);
            if !listener && counts.contains_key(&-number) {
                return Err(AttachError::IdentityConflict);
            }
            #[cfg(test)]
            AFTER_CONFLICT_CHECK.with(|hook| {
                if let Some(pause) = hook.borrow_mut().take() {
                    pause();
                }
            });
            *counts.entry(number).or_default() += 1;
        }
        Ok(Attachment {
            ports: wrap(store.attach()),
            _reservation: Reservation {
                state: Arc::clone(&self.reservations),
                number,
            },
            listener,
        })
    }

    /// A port source for the instance `who`: every port it hands out is an
    /// attachment of `who` to this node.
    pub fn source(&self, who: InstanceNo) -> NodeSource<'_> {
        NodeSource { node: self, who }
    }
}

/// The [`PortSource`] of one instance over a [`Node`].
///
/// `producer::<I>()` and `consumer_for::<I>()` each return a fresh attachment
/// restricted to that side of `I` and its nested instances. It reports
/// `I::CATALOG`. The node prefers an exact catalog, then uses
/// [`ridl_descriptor::acceptance`] to select a unique granted store by name.
/// Multiple producers of one interface are allowed.
///
/// `consumer(catalog)` uses [`Node::attach`] and returns an unrestricted
/// attachment for an exact catalog, subject to the listener restrictions.
pub struct NodeSource<'a> {
    node: &'a Node,
    who: InstanceNo,
}
impl NodeSource<'_> {
    fn scoped<I: Interface>(&self, side: Side) -> Result<Attachment, AttachError> {
        self.node.attach_with(
            self.who,
            I::CATALOG,
            |grant| self.select::<I>(grant, side),
            |port| {
                // `ScopedPort` cannot tell whose call a `ShortClaim` names.
                let nested = I::NESTED.iter().map(|instance| instance.number);
                port.handles
                    .handler
                    .scope(std::iter::once(I::NUMBER).chain(nested).collect());
                Ports::Scoped(ScopedPort::new::<I>(port, side))
            },
        )
    }

    fn select<I: Interface>(
        &self,
        grant: Option<&BTreeSet<CatalogKey>>,
        side: Side,
    ) -> Result<CatalogKey, AttachError> {
        let mut selected = None;
        let mut error = AttachError::UnknownCatalog;
        for (&key, &platform) in &self.node.descriptors {
            if key.0 != I::CATALOG.name {
                continue;
            }
            let verdict = decide(
                platform,
                &I::CATALOG.hash.0,
                I::HASH.is_some(),
                I::NUMBER.0,
                I::HASH.as_ref().map(|hash| &hash.0),
                side == Side::Consumer,
            );
            if verdict == Verdict::WholeCatalog {
                continue;
            }
            // Grants name catalogs, so all stores of this name share the grant.
            if grant.is_some_and(|g| !g.contains(&key)) {
                return Err(AttachError::CatalogNotGranted);
            }
            match verdict {
                Verdict::Accepted => {
                    if selected.replace(key).is_some() {
                        return Err(AttachError::InterfaceRefused);
                    }
                }
                _ => error = AttachError::InterfaceRefused,
            }
        }
        selected.ok_or(error)
    }
}

impl PortSource for NodeSource<'_> {
    type Port = Attachment;
    type Error = AttachError;

    fn producer<I: Interface>(&self) -> Result<Attachment, AttachError> {
        self.scoped::<I>(Side::Provider)
    }

    fn consumer_for<I: Interface>(&self) -> Result<Attachment, AttachError> {
        self.scoped::<I>(Side::Consumer)
    }

    fn consumer(&self, catalog: &CatalogRef) -> Result<Attachment, AttachError> {
        self.node.attach(self.who, catalog)
    }
}
fn is_listener(who: InstanceNo) -> bool {
    #[cfg(feature = "debug")]
    {
        who.is_listener()
    }
    #[cfg(not(feature = "debug"))]
    {
        let _ = who;
        false
    }
}

// Dropped after the attachment's ports, so a replacement cannot overlap them.
struct Reservation {
    state: Reservations,
    number: i32,
}
impl Drop for Reservation {
    fn drop(&mut self) {
        let mut counts = reservations(&self.state);
        let count = counts.get_mut(&self.number).expect("live reservation");
        *count -= 1;
        if *count == 0 {
            counts.remove(&self.number);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(feature = "debug")]
    use std::sync::{mpsc, TryLockError};

    #[test]
    fn attachment_reads_fixed_bytes_and_coherent_sample_metadata() {
        use ridl_rt::contract::{InterfaceNo, Ordinal};
        use ridl_rt::port::*;
        use ridl_rt::sample::{Duration, Envelope, Freshness, Provenance, Timestamp};
        let catalog = CatalogRef {
            name: "test",
            hash: CatalogHash([0; 32]),
        };
        let key = (catalog.name, catalog.hash);
        let mut node = Node {
            descriptors: BTreeMap::new(),
            stores: BTreeMap::from([(key, Loopback::new(catalog))]),
            grants: BTreeMap::from([(1, BTreeSet::from([key])), (3, BTreeSet::from([key]))]),
            reservations: Arc::new(Mutex::new(BTreeMap::new())),
        };
        let iface = InterfaceNo(1);
        let key = (catalog.name, catalog.hash);
        let store = node.stores.get_mut(&key).unwrap();
        store
            .provision_fixed(iface, Ordinal(5), &[31, 32, 33])
            .unwrap();
        store.advance(Duration(17));
        let mut publisher = node.attach(InstanceNo::new(1).unwrap(), &catalog).unwrap();
        let reader = node.attach(InstanceNo::new(3).unwrap(), &catalog).unwrap();
        publisher.set(iface, Ordinal(1), &[41, 42]).unwrap();
        publisher.set(iface, Ordinal(6), &[51]).unwrap();
        publisher.commit();
        let mut out = [0; 8];
        assert_eq!(reader.read_fixed(iface, Ordinal(5), &mut out).unwrap(), 3);
        assert_eq!(&out[..3], &[31, 32, 33]);
        let blank = RawSample {
            provenance: Provenance::Init,
            freshness: Freshness::Unbounded,
            envelope: Envelope {
                stamp: Timestamp(0),
                seq: 0,
            },
            len: 0,
        };
        let mut samples = [blank; 2];
        assert_eq!(
            reader
                .read_coherent(iface, &[Ordinal(6), Ordinal(1)], &mut out, &mut samples)
                .unwrap(),
            3
        );
        assert_eq!(&out[..3], &[51, 41, 42]);
        assert_eq!(
            samples,
            [
                RawSample {
                    provenance: Provenance::Live,
                    freshness: Freshness::Unbounded,
                    envelope: Envelope {
                        stamp: Timestamp(17),
                        seq: 1
                    },
                    len: 1
                },
                RawSample {
                    provenance: Provenance::Live,
                    freshness: Freshness::Unbounded,
                    envelope: Envelope {
                        stamp: Timestamp(17),
                        seq: 1
                    },
                    len: 2
                },
            ]
        );
    }

    use ridl_descriptor::{
        Catalog, Interface, Kind, Member, Timing as Wire, TimingMode as WireMode,
    };
    use ridl_rt::contract::{InterfaceNo, Ordinal};
    use ridl_rt::sample::{Duration, Freshness};

    fn signal(ordinal: u32, mode: WireMode, min: Option<&str>, max: Option<&str>) -> Member {
        Member {
            name: "s".into(),
            ordinal,
            kind: Kind::Signal,
            timing: Some(Box::new(Wire {
                mode,
                min_us: min.map(String::from),
                max_us: max.map(String::from),
            })),
            ..Default::default()
        }
    }

    /// A `[..max]` signal.
    fn range(ordinal: u32, max: &str) -> Member {
        signal(ordinal, WireMode::Range, None, Some(max))
    }

    /// A strict periodic signal of `period` microseconds.
    fn strict(ordinal: u32, period: &str) -> Member {
        signal(
            ordinal,
            WireMode::StrictPeriodic,
            Some(period),
            Some(period),
        )
    }

    fn untimed(ordinal: u32) -> Member {
        Member {
            name: "s".into(),
            ordinal,
            kind: Kind::Signal,
            ..Default::default()
        }
    }

    fn catalog(name: &str, hash: u8, interfaces: Vec<(u32, Vec<Member>)>) -> Catalog {
        Catalog {
            version: ridl_descriptor::SCHEMA_VERSION,
            name: name.into(),
            hash: vec![hash; 32],
            interfaces: interfaces
                .into_iter()
                .map(|(number, members)| Interface {
                    name: format!("I{number}"),
                    number,
                    members,
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        }
    }

    /// A descriptor that embeds `catalogs`, with instance 1 on machine
    /// `Local` mapping `maps` and offering `offers` (catalog name, interface
    /// number).
    fn descriptor(catalogs: &[Catalog], maps: &[&str], offers: &[(&str, u32)]) -> &'static [u8] {
        use ridl_descriptor::deployment::{
            self, DeployedInterface, Deployment, EmbeddedCatalog, Instance, InterfaceKey, Machine,
        };
        let descriptor = Deployment {
            version: deployment::SCHEMA_VERSION,
            system: "test.System".into(),
            name: "Test".into(),
            package: "test".into(),
            machines: vec![Machine {
                name: "Local".into(),
                ..Default::default()
            }],
            catalogs: catalogs
                .iter()
                .map(|c| EmbeddedCatalog {
                    name: c.name.clone(),
                    hash: c.hash.clone(),
                    bytes: ridl_descriptor::finish(c),
                })
                .collect(),
            interfaces: offers
                .iter()
                .map(|&(catalog, number)| DeployedInterface {
                    catalog: catalog.into(),
                    number,
                    name: format!("I{number}"),
                    ..Default::default()
                })
                .collect(),
            instances: vec![Instance {
                component: "test.Component".into(),
                instance: "test.Component/Unit".into(),
                machine: "Local".into(),
                number: 1,
                maps: maps.iter().map(|m| m.to_string()).collect(),
                offers: offers
                    .iter()
                    .map(|&(catalog, number)| InterfaceKey {
                        catalog: catalog.into(),
                        number,
                    })
                    .collect(),
                ..Default::default()
            }],
            ..Default::default()
        };
        Box::leak(deployment::finish(&descriptor).into_boxed_slice())
    }

    /// Publishes every ordinal of `iface` on the store of `catalog` at the
    /// store's current clock time, advances that clock by `age` microseconds,
    /// and reads each ordinal.
    fn aged_reads(
        node: &mut Node,
        catalog: &CatalogRef,
        iface: u32,
        ordinals: &[u32],
        age: i64,
    ) -> Vec<Freshness> {
        use ridl_rt::port::*;
        let mut port = node.attach(InstanceNo::new(1).unwrap(), catalog).unwrap();
        for &ordinal in ordinals {
            port.set(InterfaceNo(iface), Ordinal(ordinal), &[1])
                .unwrap();
        }
        port.commit();
        node.stores
            .get_mut(&(catalog.name, catalog.hash))
            .unwrap()
            .advance(Duration(age));
        ordinals
            .iter()
            .map(|&ordinal| {
                let mut out = [0; 4];
                port.read(InterfaceNo(iface), Ordinal(ordinal), &mut out)
                    .unwrap()
                    .freshness
            })
            .collect()
    }

    /// A node over `bytes` that applies no tolerance, so a test measures the
    /// staleness bound of the contract alone.
    fn exact_node(bytes: &'static [u8]) -> Node {
        let node = Node::from_descriptor(bytes, "Local").unwrap();
        node.set_tolerance(Tolerance::EXACT);
        node
    }

    fn stale(us: i64) -> Freshness {
        Freshness::Stale { by: Duration(us) }
    }

    struct App<const N: u32, const H: u8>;
    impl<const N: u32, const H: u8> ridl_rt::contract::Interface for App<N, H> {
        const NUMBER: InterfaceNo = InterfaceNo(N);
        const HASH: Option<ridl_rt::contract::InterfaceHash> = if H == 0 {
            None
        } else {
            Some(ridl_rt::contract::InterfaceHash([H; 32]))
        };
        const CATALOG: &'static CatalogRef = &CatalogRef {
            name: "api",
            hash: CatalogHash([1; 32]),
        };
        const NAME: &'static str = "App";
        const PROVISIONAL: bool = false;
        const MEMBERS: &'static [ridl_rt::contract::Member] = &[];
    }

    /// Interface 7, with interface 8 as its nested instance.
    struct Outer;
    impl ridl_rt::contract::Interface for Outer {
        const NUMBER: InterfaceNo = InterfaceNo(7);
        const HASH: Option<ridl_rt::contract::InterfaceHash> = App::<7, 7>::HASH;
        const CATALOG: &'static CatalogRef = App::<7, 7>::CATALOG;
        const NAME: &'static str = "Outer";
        const PROVISIONAL: bool = false;
        const MEMBERS: &'static [ridl_rt::contract::Member] = &[];
        const NESTED: &'static [ridl_rt::contract::NestedInstance] =
            &[ridl_rt::contract::NestedInstance::new(
                InterfaceNo(8),
                "Outer.inner",
                &[],
            )];
    }

    fn platform(hash: u8) -> Catalog {
        let mut c = catalog("api", hash, vec![(7, vec![]), (8, vec![])]);
        for row in &mut c.interfaces {
            row.hash = Some(vec![row.number as u8; 32]);
            row.compatible = Some(vec![ridl_descriptor::EarlierCatalog { hash: vec![5; 32] }]);
        }
        c
    }

    #[test]
    fn typed_ports_restrict_the_interface_and_side_after_a_refusal() {
        use ridl_rt::error::Contract;
        use ridl_rt::port::*;
        let node = exact_node(descriptor(&[platform(2)], &["api"], &[]));
        let source = node.source(InstanceNo::new(1).unwrap());
        let mut reader = source.consumer_for::<App<7, 7>>().unwrap();
        let mut writer = source.producer::<App<7, 7>>().unwrap();
        let good = InterfaceNo(7);
        let bad = InterfaceNo(8);
        let ord = Ordinal(1);
        assert_eq!(
            source.consumer_for::<App<8, 9>>().err(),
            Some(AttachError::InterfaceRefused)
        );
        assert_eq!(
            source.producer::<App<8, 9>>().err(),
            Some(AttachError::InterfaceRefused)
        );
        assert_eq!(reader.catalog().hash, CatalogHash([1; 32]));
        assert_eq!(reader.catalog(), writer.catalog());
        let unknown = Contract::UnknownInteraction;
        let mut out = [0; 4];
        for (port, iface) in [(&mut reader, bad), (&mut writer, good)] {
            assert_eq!(
                port.read(iface, ord, &mut out),
                Err(ReadError::Contract(unknown))
            );
            assert_eq!(
                port.command(iface, ord, &[], None),
                Err(SendError::Contract(unknown))
            );
            assert_eq!(
                port.subscribe(iface, &[ord]),
                Err(SubscribeError::Contract(unknown))
            );
        }
        for (port, iface) in [(&mut writer, bad), (&mut reader, good)] {
            assert_eq!(
                port.set(iface, ord, &[]),
                Err(WriteError::Contract(unknown))
            );
            assert_eq!(
                port.serve(iface, &[ord]),
                Err(ServeError::Contract(unknown))
            );
            assert_eq!(
                port.raise(iface, ord, &[], None),
                Err(RaiseError::Contract(unknown))
            );
        }
        writer.set(good, ord, &[42]).unwrap();
        writer.commit();
        reader.read(good, ord, &mut out).unwrap();
        assert_eq!(out[0], 42);
        reader.subscribe(good, &[ord]).unwrap();
        writer.raise(good, ord, &[43], None).unwrap();
        assert!(reader.next(&mut out).unwrap().is_some());
        assert_eq!(out[0], 43);
        writer.serve(good, &[ord]).unwrap();
        let call = reader.command(good, ord, &[44], None).unwrap();
        let claim = writer.next_claim(&mut out).unwrap().unwrap();
        assert_eq!(out[0], 44);
        writer.settle(claim.id, Ok(&[])).unwrap();
        assert_eq!(reader.ack(call), Some(Ok(())));
    }

    #[test]
    fn a_provider_that_serves_nothing_is_presented_only_its_own_calls() {
        use ridl_rt::port::*;
        // The app's own catalog, and another one that the rule accepts.
        for hash in [1, 2] {
            let node = exact_node(descriptor(&[platform(hash)], &["api"], &[]));
            let source = node.source(InstanceNo::new(1).unwrap());
            let ord = Ordinal(1);
            let mut seven = source.producer::<App<7, 7>>().unwrap();
            let mut eight = source.producer::<App<8, 8>>().unwrap();
            let mut caller = source.consumer_for::<App<8, 8>>().unwrap();
            caller.command(InterfaceNo(8), ord, &[1, 2], None).unwrap();
            assert_eq!(seven.next_claim(&mut []), Ok(None));
            assert_eq!(seven.next_claim(&mut [0; 4]), Ok(None));
            let claim = eight.next_claim(&mut [0; 4]).unwrap().unwrap();
            assert_eq!(claim.iface, InterfaceNo(8));
            // The calls of a nested instance are its own too.
            caller.command(InterfaceNo(8), ord, &[3], None).unwrap();
            let mut outer = source.producer::<Outer>().unwrap();
            let claim = outer.next_claim(&mut [0; 4]).unwrap().unwrap();
            assert_eq!(claim.iface, InterfaceNo(8));
            // A provider that served a member is presented that member alone.
            outer.serve(InterfaceNo(7), &[ord]).unwrap();
            caller.command(InterfaceNo(8), ord, &[4], None).unwrap();
            assert_eq!(outer.next_claim(&mut [0; 4]), Ok(None));
        }
    }

    #[test]
    fn a_provider_is_not_woken_by_a_call_of_another_interface() {
        use ridl_rt::port::*;
        use std::sync::atomic::{AtomicUsize, Ordering};
        struct Count(AtomicUsize);
        impl std::task::Wake for Count {
            fn wake(self: Arc<Self>) {
                self.0.fetch_add(1, Ordering::SeqCst);
            }
        }
        let count = Arc::new(Count(AtomicUsize::new(0)));
        let waker = std::task::Waker::from(Arc::clone(&count));
        let node = exact_node(descriptor(&[platform(1)], &["api"], &[]));
        let source = node.source(InstanceNo::new(1).unwrap());
        let seven = source.producer::<App<7, 7>>().unwrap();
        let mut other = source.consumer_for::<App<8, 8>>().unwrap();
        let mut own = source.consumer_for::<App<7, 7>>().unwrap();
        seven.wake_on(Interest::Claim(InterfaceNo(7)), &waker);
        other
            .command(InterfaceNo(8), Ordinal(1), &[1], None)
            .unwrap();
        // The waiting call does not wake a new registration either.
        seven.wake_on(Interest::Claim(InterfaceNo(7)), &waker);
        assert_eq!(count.0.load(Ordering::SeqCst), 0);
        own.command(InterfaceNo(7), Ordinal(1), &[2], None).unwrap();
        assert_eq!(count.0.load(Ordering::SeqCst), 1);
    }

    #[cfg(feature = "debug")]
    #[test]
    fn a_twin_and_a_listener_are_restricted_to_the_interface_too() {
        use ridl_rt::port::*;
        let node = exact_node(descriptor(&[platform(2)], &["api"], &[]));
        let listener = node.source(InstanceNo::LISTENER);
        let call = (InterfaceNo(8), Ordinal(1));
        let mut eight = listener.consumer_for::<App<8, 8>>().unwrap();
        eight.command(call.0, call.1, &[1], None).unwrap();
        let twin = node.source(InstanceNo::new(1).unwrap().twin().unwrap());
        let mut provider = twin.producer::<App<7, 7>>().unwrap();
        // A short buffer would report the call of another interface.
        assert_eq!(provider.next_claim(&mut []), Ok(None));
        assert_eq!(provider.next_claim(&mut [0; 4]), Ok(None));
        let mut seven = listener.consumer_for::<App<7, 7>>().unwrap();
        assert!(seven.command(call.0, call.1, &[2], None).is_err());
    }

    #[test]
    fn a_store_of_another_catalog_name_is_not_asked() {
        let mut other = platform(2);
        other.name = "other".into();
        let node = exact_node(descriptor(&[other], &["other"], &[]));
        assert_eq!(
            node.source(InstanceNo::new(1).unwrap())
                .producer::<App<7, 7>>()
                .err(),
            Some(AttachError::UnknownCatalog)
        );
    }

    #[test]
    fn earlier_hash_only_allows_consumption() {
        let node = exact_node(descriptor(&[platform(2)], &["api"], &[]));
        let id = InstanceNo::new(1).unwrap();
        let source = node.source(id);
        assert_eq!(
            source.producer::<App<7, 5>>().err(),
            Some(AttachError::InterfaceRefused)
        );
        #[cfg(feature = "debug")]
        assert!(node
            .source(id.twin().unwrap())
            .consumer_for::<App<7, 5>>()
            .is_ok());
        assert!(source.consumer_for::<App<7, 5>>().is_ok());
        assert_eq!(
            source.consumer_for::<App<7, 0>>().err(),
            Some(AttachError::UnknownCatalog)
        );
    }

    #[test]
    fn an_accepted_interface_still_needs_the_grant_of_its_catalog() {
        let mut node = exact_node(descriptor(&[platform(2)], &["api"], &[]));
        node.grants.insert(3, BTreeSet::new());
        let granted = node.source(InstanceNo::new(1).unwrap());
        let other = node.source(InstanceNo::new(3).unwrap());
        assert!(granted.consumer_for::<App<7, 7>>().is_ok());
        assert_eq!(
            other.consumer_for::<App<7, 0>>().err(),
            Some(AttachError::UnknownCatalog)
        );
        assert_eq!(
            node.source(InstanceNo::new(9).unwrap())
                .producer::<App<7, 9>>()
                .err(),
            Some(AttachError::UnknownInstance)
        );
        for refusal in [
            other.consumer_for::<App<7, 7>>().err(),
            other.producer::<App<7, 7>>().err(),
            other.producer::<App<7, 9>>().err(),
        ] {
            assert_eq!(refusal, Some(AttachError::CatalogNotGranted));
        }
    }

    #[test]
    fn every_store_of_the_catalog_name_is_asked() {
        let id = InstanceNo::new(1).unwrap();
        let refusing = |hash| {
            let mut c = platform(hash);
            c.interfaces[0].hash = Some(vec![9; 32]);
            c
        };
        let without_hashes = |hash| catalog("api", hash, vec![(7, vec![])]);
        for stores in [[refusing(2), platform(3)], [platform(2), refusing(3)]] {
            let node = exact_node(descriptor(&stores, &["api"], &[]));
            assert!(node.source(id).producer::<App<7, 7>>().is_ok());
        }
        for stores in [
            [refusing(2), without_hashes(3)],
            [without_hashes(2), refusing(3)],
        ] {
            let node = exact_node(descriptor(&stores, &["api"], &[]));
            assert_eq!(
                node.source(id).producer::<App<7, 7>>().err(),
                Some(AttachError::InterfaceRefused)
            );
        }
    }

    #[test]
    fn multiple_accepting_stores_require_an_exact_catalog() {
        let id = InstanceNo::new(1).unwrap();
        let node = exact_node(descriptor(&[platform(2), platform(3)], &["api"], &[]));
        assert_eq!(
            node.source(id).producer::<App<7, 7>>().err(),
            Some(AttachError::InterfaceRefused)
        );
        let node = exact_node(descriptor(&[platform(1), platform(2)], &["api"], &[]));
        assert!(node.source(id).producer::<App<7, 7>>().is_ok());
    }

    #[cfg(feature = "debug")]
    #[test]
    fn scoped_listener_cannot_publish_or_serve() {
        use ridl_rt::port::*;
        let node = exact_node(descriptor(&[platform(2)], &["api"], &[]));
        let mut port = node
            .source(InstanceNo::LISTENER)
            .producer::<App<7, 7>>()
            .unwrap();
        // A call waits, so a listener without its restriction would take it.
        let source = node.source(InstanceNo::new(1).unwrap());
        let mut caller = source.consumer_for::<App<7, 7>>().unwrap();
        caller
            .command(InterfaceNo(7), Ordinal(1), &[], None)
            .unwrap();
        assert_eq!(
            port.set(InterfaceNo(7), Ordinal(1), &[]),
            Err(WriteError::NotOwner)
        );
        assert_eq!(
            port.serve(InterfaceNo(7), &[Ordinal(1)]),
            Err(ServeError::NotOwner)
        );
        assert_eq!(port.next_claim(&mut []), Ok(None));
    }

    fn only_catalog(node: &Node) -> CatalogRef {
        *node.catalogs().next().unwrap()
    }

    #[test]
    fn node_store_reports_freshness_from_the_embedded_timings() {
        let timed = catalog(
            "timed",
            9,
            vec![(7, vec![strict(1, "100000"), untimed(2), range(3, "300000")])],
        );
        let mut node = exact_node(descriptor(&[timed], &["timed"], &[]));
        let c = only_catalog(&node);
        assert_eq!(
            aged_reads(&mut node, &c, 7, &[1, 2, 3], 150_000),
            [Freshness::Fresh, Freshness::Unbounded, Freshness::Fresh]
        );
        node.stores
            .get_mut(&(c.name, c.hash))
            .unwrap()
            .advance(Duration(100_000));
        let port = node.attach(InstanceNo::new(1).unwrap(), &c).unwrap();
        use ridl_rt::port::SignalReader;
        let read = |ordinal| {
            port.read(InterfaceNo(7), Ordinal(ordinal), &mut [0; 4])
                .unwrap()
                .freshness
        };
        assert_eq!(read(1), stale(50_000));
        assert_eq!(read(2), Freshness::Unbounded);
        assert_eq!(read(3), Freshness::Fresh);
    }

    fn floor(us: i64) -> Tolerance {
        Tolerance::EXACT
            .allowance_floor(Duration(us))
            .expect("valid floor")
    }

    #[test]
    fn attachment_forwards_tolerance() {
        use ridl_rt::port::SignalReader;
        let timed = catalog("timed", 9, vec![(7, vec![range(1, "100000")])]);
        let mut node =
            Node::from_descriptor(descriptor(&[timed], &["timed"], &[]), "Local").unwrap();
        let c = only_catalog(&node);
        node.set_tolerance(floor(50_000));
        let port = node.attach(InstanceNo::new(1).unwrap(), &c).unwrap();
        assert_eq!(port.tolerance(InterfaceNo(7), Ordinal(1)), floor(50_000));
        assert_eq!(
            aged_reads(&mut node, &c, 7, &[1], 150_000),
            [Freshness::Fresh]
        );
        node.stores
            .get_mut(&(c.name, c.hash))
            .unwrap()
            .advance(Duration(1));
        assert_eq!(
            port.read(InterfaceNo(7), Ordinal(1), &mut [0; 4])
                .unwrap()
                .freshness,
            stale(1)
        );
    }

    /// A marker for signal 1 of interface 7 of the catalog `timed`, hash 9.
    mod marked {
        use ridl_rt::contract as c;

        pub(super) const CAT: c::CatalogRef = c::CatalogRef {
            name: "timed",
            hash: c::CatalogHash([9; 32]),
        };
        const MEMBERS: &[c::Member] = &[c::Member {
            ordinal: c::Ordinal(1),
            kind: c::Kind::Signal,
            name: "s",
            timing: None,
            payloads: &[],
            streams: &[],
        }];

        pub(super) struct Iface;

        impl c::Interface for Iface {
            const CATALOG: &'static c::CatalogRef = &CAT;
            const NUMBER: c::InterfaceNo = c::InterfaceNo(7);
            const PROVISIONAL: bool = false;
            const NAME: &'static str = "I7";
            const MEMBERS: &'static [c::Member] = MEMBERS;
        }

        pub(super) struct Marker;

        impl c::Interaction for Marker {
            type Iface = Iface;
            const MEMBER: &'static c::Member = &MEMBERS[0];
            const ROW: usize = 0;
        }

        impl c::Signal for Marker {
            type Payload = u8;
            fn init() -> u8 {
                0
            }
        }
    }

    #[test]
    fn node_set_signal_tolerance_by_marker_stores_the_value() {
        use ridl_rt::port::SignalReader;
        let timed = catalog(
            "timed",
            9,
            vec![(7, vec![range(1, "100000"), range(2, "100000")])],
        );
        let mut node = exact_node(descriptor(&[timed], &["timed"], &[]));
        let c = only_catalog(&node);
        node.set_signal_tolerance::<marked::Marker>(floor(50_000))
            .expect("the node holds the catalog");
        let port = node.attach(InstanceNo::new(1).unwrap(), &c).unwrap();
        assert_eq!(port.tolerance(InterfaceNo(7), Ordinal(1)), floor(50_000));
        assert_eq!(port.tolerance(InterfaceNo(7), Ordinal(2)), Tolerance::EXACT);
        assert_eq!(
            aged_reads(&mut node, &c, 7, &[1, 2], 150_000),
            [Freshness::Fresh, stale(50_000)]
        );
    }

    #[test]
    fn node_set_signal_tolerance_at_stores_the_value() {
        use ridl_rt::port::SignalReader;
        let timed = catalog("timed", 9, vec![(7, vec![range(1, "100000")])]);
        let node = exact_node(descriptor(&[timed], &["timed"], &[]));
        let c = only_catalog(&node);
        node.set_signal_tolerance_at(&c, InterfaceNo(7), Ordinal(1), floor(1))
            .unwrap();
        let port = node.attach(InstanceNo::new(1).unwrap(), &c).unwrap();
        assert_eq!(port.tolerance(InterfaceNo(7), Ordinal(1)), floor(1));
        assert_eq!(port.tolerance(InterfaceNo(7), Ordinal(2)), Tolerance::EXACT);
    }

    #[test]
    fn node_set_signal_tolerance_by_marker_needs_a_store() {
        let timed = catalog("other", 4, vec![(7, vec![range(1, "100000")])]);
        let node = exact_node(descriptor(&[timed], &["other"], &[]));
        assert!(matches!(
            node.set_signal_tolerance::<marked::Marker>(floor(1)),
            Err(NodeError::UnknownCatalog)
        ));
    }

    #[test]
    fn node_override_needs_a_store() {
        let timed = catalog("timed", 9, vec![(7, vec![range(1, "100000")])]);
        let node = exact_node(descriptor(&[timed], &["timed"], &[]));
        let c = only_catalog(&node);
        assert!(node
            .set_signal_tolerance_at(&c, InterfaceNo(7), Ordinal(1), floor(1))
            .is_ok());
        let absent = CatalogRef {
            name: "absent",
            hash: CatalogHash([0; 32]),
        };
        assert!(matches!(
            node.set_signal_tolerance_at(&absent, InterfaceNo(7), Ordinal(1), floor(1)),
            Err(NodeError::UnknownCatalog)
        ));
    }

    #[test]
    fn range_and_unspecified_modes_use_max_as_the_bound() {
        let timed = catalog(
            "timed",
            9,
            vec![(
                7,
                vec![
                    range(1, "100000"),
                    signal(2, WireMode::Unspecified, None, Some("100000")),
                ],
            )],
        );
        let mut node = exact_node(descriptor(&[timed], &["timed"], &[]));
        let c = only_catalog(&node);
        assert_eq!(
            aged_reads(&mut node, &c, 7, &[1, 2], 150_000),
            [stale(50_000), stale(50_000)]
        );
    }

    #[test]
    fn malformed_bounds_leave_the_member_untimed() {
        let timed = catalog(
            "timed",
            9,
            vec![(
                7,
                vec![
                    signal(1, WireMode::Range, Some("abc"), Some("100000")),
                    range(2, "abc"),
                    range(3, "99999999999999999999"),
                    range(4, "abc1.5"),
                    range(5, "100000"),
                    range(6, "9223372036854775807"),
                    range(7, "9223372036854775808"),
                    range(8, "-5"),
                ],
            )],
        );
        let mut node = exact_node(descriptor(&[timed], &["timed"], &[]));
        let c = only_catalog(&node);
        assert_eq!(
            aged_reads(&mut node, &c, 7, &[1, 2, 3, 4, 5, 6, 7, 8], 150_000),
            [
                Freshness::Unbounded,
                Freshness::Unbounded,
                Freshness::Unbounded,
                Freshness::Unbounded,
                stale(50_000),
                Freshness::Fresh,
                Freshness::Unbounded,
                Freshness::Unbounded,
            ]
        );
    }

    #[test]
    fn a_fractional_bound_is_rounded_to_the_nearest_microsecond() {
        // The age is 150 000 us, so a bound of `b` reads Stale by 150 000 - b.
        let timed = catalog(
            "timed",
            9,
            vec![(
                7,
                vec![
                    range(1, "100000.4"),
                    range(2, "100000.5"),
                    range(3, "100001.5"),
                    range(4, "1e5"),
                    range(5, "100000.0"),
                    range(6, "0.4"),
                    range(7, "NaN"),
                    range(8, "inf"),
                    range(9, "-0.5"),
                    range(10, "9223372036854775808.0"),
                    range(11, "-1e-400"),
                    range(12, "-0.4"),
                    range(13, "0.0"),
                    range(14, "-0"),
                    range(15, "-0.0"),
                ],
            )],
        );
        let mut node = exact_node(descriptor(&[timed], &["timed"], &[]));
        let c = only_catalog(&node);
        assert_eq!(
            aged_reads(
                &mut node,
                &c,
                7,
                &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
                150_000
            ),
            [
                stale(50_000),
                stale(49_999),
                stale(49_998),
                stale(50_000),
                stale(50_000),
                stale(150_000),
                Freshness::Unbounded,
                Freshness::Unbounded,
                Freshness::Unbounded,
                Freshness::Unbounded,
                Freshness::Unbounded,
                Freshness::Unbounded,
                stale(150_000),
                Freshness::Unbounded,
                Freshness::Unbounded,
            ]
        );
    }

    #[test]
    fn a_timed_member_that_is_not_a_signal_leaves_signal_reads_unaffected() {
        let mut event = strict(2, "100000");
        event.kind = Kind::Event;
        let timed = catalog("timed", 9, vec![(7, vec![range(1, "100000"), event])]);
        let mut node = exact_node(descriptor(&[timed], &["timed"], &[]));
        let c = only_catalog(&node);
        // An event has no signal read on the port, so this pins only that the
        // timing of the event is keyed by its own ordinal and does not replace
        // the timing of the signal.
        assert_eq!(aged_reads(&mut node, &c, 7, &[1], 150_000), [stale(50_000)]);
    }

    #[test]
    fn a_node_store_drops_an_event_past_the_max_of_its_descriptor_timing() {
        use ridl_rt::port::*;
        let mut timed = range(1, "100000");
        timed.kind = Kind::Event;
        let mut untimed = untimed(2);
        untimed.kind = Kind::Event;
        let catalog = catalog("timed", 9, vec![(7, vec![timed, untimed])]);
        let mut node = exact_node(descriptor(&[catalog], &["timed"], &[]));
        let c = only_catalog(&node);
        let mut source = node.attach(InstanceNo::new(1).unwrap(), &c).unwrap();
        source
            .subscribe(InterfaceNo(7), &[Ordinal(1), Ordinal(2)])
            .unwrap();
        let mut out = [0; 4];
        source
            .raise(InterfaceNo(7), Ordinal(1), &[1], None)
            .unwrap();
        source
            .raise(InterfaceNo(7), Ordinal(2), &[2], None)
            .unwrap();
        node.stores
            .get_mut(&(c.name, c.hash))
            .unwrap()
            .advance(Duration(100_000));
        // The age equals `max`: both occurrences are kept.
        let got = source.next(&mut out).unwrap().expect("at exactly max");
        assert_eq!((got.ord, out[0]), (Ordinal(1), 1));
        node.stores
            .get_mut(&(c.name, c.hash))
            .unwrap()
            .advance(Duration(1));
        // Past `max`, the timed one is dropped and the untimed one is kept.
        source
            .raise(InterfaceNo(7), Ordinal(1), &[3], None)
            .unwrap();
        node.stores
            .get_mut(&(c.name, c.hash))
            .unwrap()
            .advance(Duration(100_001));
        let got = source.next(&mut out).unwrap().expect("the untimed event");
        assert_eq!((got.ord, out[0]), (Ordinal(2), 2));
        assert_eq!(source.next(&mut out).unwrap(), None);
    }

    #[test]
    fn a_range_signal_with_no_max_reads_unbounded() {
        let timed = catalog(
            "timed",
            9,
            vec![(7, vec![signal(1, WireMode::Range, Some("100000"), None)])],
        );
        let mut node = exact_node(descriptor(&[timed], &["timed"], &[]));
        let c = only_catalog(&node);
        assert_eq!(
            aged_reads(&mut node, &c, 7, &[1], 150_000),
            [Freshness::Unbounded]
        );
    }

    #[test]
    fn a_catalog_used_only_on_another_machine_gets_no_store() {
        use ridl_descriptor::deployment::{self, Deployment, Instance, Machine};
        let local = catalog("local", 1, vec![(7, vec![range(1, "100000")])]);
        let remote = catalog("remote", 5, vec![(7, vec![range(1, "100000")])]);
        let bytes = descriptor(&[local, remote], &["local"], &[]);
        let mut parsed = Deployment::try_from(deployment::verify(bytes).unwrap()).unwrap();
        parsed.machines.push(Machine {
            name: "Other".into(),
            ..Default::default()
        });
        parsed.instances.push(Instance {
            component: "test.Component".into(),
            instance: "test.Component/Far".into(),
            machine: "Other".into(),
            number: 2,
            maps: vec!["remote".into()],
            ..Default::default()
        });
        let bytes: &'static [u8] = Box::leak(deployment::finish(&parsed).into_boxed_slice());
        let node = Node::from_descriptor(bytes, "Local").unwrap();
        let names: Vec<_> = node.catalogs().map(|c| c.name).collect();
        assert_eq!(names, ["local"]);
        let remote = CatalogRef {
            name: "remote",
            hash: CatalogHash([5; 32]),
        };
        assert_eq!(
            node.attach(InstanceNo::new(1).unwrap(), &remote).err(),
            Some(AttachError::UnknownCatalog)
        );
    }

    #[test]
    fn every_interface_of_a_catalog_is_recorded() {
        let timed = catalog(
            "timed",
            9,
            vec![
                (7, vec![strict(1, "100000")]),
                (8, vec![range(1, "300000")]),
            ],
        );
        let mut node = exact_node(descriptor(&[timed], &["timed"], &[]));
        let c = only_catalog(&node);
        assert_eq!(aged_reads(&mut node, &c, 7, &[1], 250_000), [stale(50_000)]);
        assert_eq!(aged_reads(&mut node, &c, 8, &[1], 0), [Freshness::Fresh]);
    }

    #[test]
    fn each_store_records_the_timings_of_its_own_catalog() {
        // Two catalogs share the name `a` and differ in hash; a third has
        // its own name. All three have interface 7 with a signal at ordinal 1.
        let catalogs = [
            catalog("a", 1, vec![(7, vec![range(1, "100000")])]),
            catalog("a", 2, vec![(7, vec![range(1, "300000")])]),
            catalog("b", 3, vec![(7, vec![range(1, "1000000")])]),
        ];
        let mut node = exact_node(descriptor(&catalogs, &["a", "b"], &[]));
        let refs: Vec<CatalogRef> = node.catalogs().copied().collect();
        assert_eq!(refs.len(), 3);
        // Each catalog has a different result at 500 ms.
        let expected = [
            (("a", CatalogHash([1; 32])), stale(400_000)),
            (("a", CatalogHash([2; 32])), stale(200_000)),
            (("b", CatalogHash([3; 32])), Freshness::Fresh),
        ];
        for (key, want) in expected {
            let c = refs.iter().find(|c| (c.name, c.hash) == key).unwrap();
            assert_eq!(aged_reads(&mut node, c, 7, &[1], 500_000), [want]);
        }
    }

    /// A row that is an instance of a nested member gets the timings of its
    /// members under its own number: the instance row 7 of the outer
    /// interface 1 has a `[..100 ms]` signal at ordinal 1, and the outer
    /// row's signal at ordinal 1 is untimed.
    #[test]
    fn an_instance_row_gets_its_timings_under_its_own_number() {
        let mut timed = catalog(
            "timed",
            9,
            vec![(1, vec![untimed(1)]), (7, vec![range(1, "100000")])],
        );
        timed.interfaces[1].nested_in = Some(Box::new(ridl_descriptor::NestedOf {
            outer: 1,
            member: "slots".into(),
            index: Some(0),
        }));
        let mut node = exact_node(descriptor(&[timed], &["timed"], &[]));
        let c = only_catalog(&node);
        assert_eq!(aged_reads(&mut node, &c, 7, &[1], 150_000), [stale(50_000)]);
        assert_eq!(
            aged_reads(&mut node, &c, 1, &[1], 150_000),
            [Freshness::Unbounded]
        );
    }

    #[test]
    fn an_offered_catalog_gets_timings_too() {
        let timed = catalog("timed", 9, vec![(7, vec![range(1, "100000")])]);
        let mut node = exact_node(descriptor(&[timed], &[], &[("timed", 7)]));
        let c = only_catalog(&node);
        assert_eq!(aged_reads(&mut node, &c, 7, &[1], 150_000), [stale(50_000)]);
    }

    #[cfg(feature = "debug")]
    #[test]
    fn simultaneous_opposites_have_one_winner() {
        let catalog = CatalogRef {
            name: "test",
            hash: CatalogHash([0; 32]),
        };
        let key = (catalog.name, catalog.hash);
        let positive = InstanceNo::new(1).unwrap();
        let twin = positive.twin().unwrap();
        for (first, second) in [(positive, twin), (twin, positive)] {
            let node = Node {
                descriptors: BTreeMap::new(),
                stores: BTreeMap::from([(key, Loopback::new(catalog))]),
                grants: BTreeMap::from([(1, BTreeSet::from([key]))]),
                reservations: Arc::new(Mutex::new(BTreeMap::new())),
            };
            std::thread::scope(|scope| {
                let (paused_tx, paused_rx) = mpsc::channel();
                let (resume_tx, resume_rx) = mpsc::channel();
                let node_ref = &node;
                let first_thread = scope.spawn(move || {
                    AFTER_CONFLICT_CHECK.with(|hook| {
                        *hook.borrow_mut() = Some(Box::new(move || {
                            paused_tx.send(()).unwrap();
                            resume_rx.recv().unwrap();
                        }));
                    });
                    node_ref.attach(first, &catalog)
                });
                paused_rx.recv().unwrap();
                // Probe from the competing thread while the first attach is paused.
                // If the check released its lock, complete the opposite attach first.
                let locked = matches!(node.reservations.try_lock(), Err(TryLockError::WouldBlock));
                let second_result = if locked {
                    resume_tx.send(()).unwrap();
                    node.attach(second, &catalog)
                } else {
                    let result = node.attach(second, &catalog);
                    resume_tx.send(()).unwrap();
                    result
                };
                let first_result = first_thread.join().unwrap();
                let results = [first_result, second_result];
                assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
                assert!(results
                    .iter()
                    .any(|r| matches!(r, Err(AttachError::IdentityConflict))));
                assert!(
                    locked,
                    "conflict check must retain the reservation lock until increment"
                );
            });
        }
    }
}

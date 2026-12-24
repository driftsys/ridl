//! The timed bind of a component: a provider face over a timed producer port.

use core::fmt;

use ridl_rt::attach::{Component, PortSource, Provides};
use ridl_rt::face::{Bind, Face, ProviderFace};
use ridl_rt::port::{Attached, Encoded};

use crate::error::TimedError;
use crate::options::{MemberMargins, TimingOptions};
use crate::timed::{Timed, TimedExt};
use crate::timer::Timer;

/// Why a timed bind failed.
///
/// The message does not include the cause. The cause is the value inside the
/// variant, and `source()` also returns it when `E` implements
/// [`std::error::Error`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum TimedBindError<E> {
    /// The port source returned no producer port.
    Source(E),
    /// The wrapper cannot meet a timing of the interface.
    Timing(TimedError),
}

impl<E> fmt::Display for TimedBindError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TimedBindError::Source(_) => f.write_str("the port source returned no port"),
            TimedBindError::Timing(_) => f.write_str("a timing cannot be met"),
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for TimedBindError<E> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            TimedBindError::Source(e) => Some(e),
            TimedBindError::Timing(e) => Some(e),
        }
    }
}

impl<E> From<TimedError> for TimedBindError<E> {
    fn from(e: TimedError) -> Self {
        TimedBindError::Timing(e)
    }
}

/// The timed binds of a component.
///
/// Each method does what
/// [`Component::provide`](ridl_rt::attach::Component::provide) does, over a
/// timed port: it asks the source for the producer port of the interface,
/// wraps the port in a [`Timed`], and builds the face over the wrapper. It
/// returns the face, a clone of the wrapper, and the [`Timer`].
///
/// The bind does not start the timer. Until the timer runs, a value that the
/// timing contract holds back is not sent. A timer that is dropped, or that
/// never starts although a deadline is due more than 1 s after the bind, makes
/// a later write return `Detached` (see "A timer that does not run" in the
/// crate documentation). The caller runs the timer with [`Timer::run`] or
/// [`Timer::run_blocking`], or forms the pair `(port, timer)` and calls
/// [`TimedPairExt::spawn_thread`](crate::TimedPairExt::spawn_thread) or
/// `spawn` on it, which take a `(Timed, Timer)` pair.
///
/// The returned port is a clone of the wrapper that the face owns. Use it to
/// call [`Timed::take_error`] and [`Timed::report`]. A clone stages its own
/// values, so a `commit` on the returned port does not publish what the face
/// staged, and dropping the returned port leaves the face working.
///
/// The port of the source must implement `Attached` and `Encoded`. A face
/// that needs an `EventSink`, as a generated `Publisher` does for an interface
/// that has an event of its own or of a nested interface, also needs the port
/// to implement `EventRaiseAt` and `Clock`, because the wrapper is an
/// `EventSink` only over such a port (see "Event timestamps" in the crate
/// documentation). A face of an interface that has signals and no such event
/// needs neither trait.
///
/// The face must be a [`ProviderFace`] of an interface for which the
/// component implements [`Provides`]. In the examples, `Cruise` provides
/// `Brake` and requires `Speed`. The first binds a publisher of `Brake`. The
/// second does not compile, because `Cruise` does not provide `Speed`. The
/// third does not compile, because a client is a consumer face.
///
/// ```
/// # use ridl_rt::attach::{CatalogUse, Component, PortSource, Provides, Requires};
/// # use ridl_rt::contract::{CatalogHash, CatalogRef, Interface, InterfaceNo, Member};
/// # use ridl_rt::face::{Bind, ConsumerFace, Face, ProviderFace};
/// # use ridl_rt::port::{Attached, Encoded};
/// # use ridl_rt_timed::{Timed, TimedComponent};
/// # static C: CatalogRef = CatalogRef { name: "c", hash: CatalogHash([0; 32]) };
/// # struct Speed;
/// # struct Brake;
/// # impl Interface for Speed { const CATALOG: &'static CatalogRef = &C; const NUMBER: InterfaceNo = InterfaceNo(1); const PROVISIONAL: bool = false; const NAME: &'static str = "Speed"; const MEMBERS: &'static [Member] = &[]; }
/// # impl Interface for Brake { const CATALOG: &'static CatalogRef = &C; const NUMBER: InterfaceNo = InterfaceNo(2); const PROVISIONAL: bool = false; const NAME: &'static str = "Brake"; const MEMBERS: &'static [Member] = &[]; }
/// # macro_rules! face { ($f:ident, $i:ident, $side:ident) => {
/// #     struct $f<P>(P);
/// #     impl<P> Bind for $f<P> { type Port = P; fn new(p: P) -> Self { $f(p) } }
/// #     impl<P> Face for $f<P> { type Interface = $i; }
/// #     impl<P> $side for $f<P> {}
/// # }; }
/// # face!(SpeedPub, Speed, ProviderFace);
/// # face!(BrakePub, Brake, ProviderFace);
/// # face!(BrakeCli, Brake, ConsumerFace);
/// # struct Cruise;
/// # impl Component for Cruise { const CATALOGS: &'static [CatalogUse] = &[]; }
/// # impl Requires<Speed> for Cruise {}
/// # impl Provides<Brake> for Cruise {}
/// fn start<S>(source: &S)
/// where
///     S: PortSource,
///     S::Port: Attached + Encoded,
/// {
///     let (_face, _port, _timer) =
///         Cruise::timed_publisher::<BrakePub<Timed<Brake, S::Port>>, S>(source)
///             .ok()
///             .unwrap();
/// }
/// ```
///
/// ```compile_fail
/// # use ridl_rt::attach::{CatalogUse, Component, PortSource, Provides, Requires};
/// # use ridl_rt::contract::{CatalogHash, CatalogRef, Interface, InterfaceNo, Member};
/// # use ridl_rt::face::{Bind, ConsumerFace, Face, ProviderFace};
/// # use ridl_rt::port::{Attached, Encoded};
/// # use ridl_rt_timed::{Timed, TimedComponent};
/// # static C: CatalogRef = CatalogRef { name: "c", hash: CatalogHash([0; 32]) };
/// # struct Speed;
/// # struct Brake;
/// # impl Interface for Speed { const CATALOG: &'static CatalogRef = &C; const NUMBER: InterfaceNo = InterfaceNo(1); const PROVISIONAL: bool = false; const NAME: &'static str = "Speed"; const MEMBERS: &'static [Member] = &[]; }
/// # impl Interface for Brake { const CATALOG: &'static CatalogRef = &C; const NUMBER: InterfaceNo = InterfaceNo(2); const PROVISIONAL: bool = false; const NAME: &'static str = "Brake"; const MEMBERS: &'static [Member] = &[]; }
/// # macro_rules! face { ($f:ident, $i:ident, $side:ident) => {
/// #     struct $f<P>(P);
/// #     impl<P> Bind for $f<P> { type Port = P; fn new(p: P) -> Self { $f(p) } }
/// #     impl<P> Face for $f<P> { type Interface = $i; }
/// #     impl<P> $side for $f<P> {}
/// # }; }
/// # face!(SpeedPub, Speed, ProviderFace);
/// # face!(BrakePub, Brake, ProviderFace);
/// # face!(BrakeCli, Brake, ConsumerFace);
/// # struct Cruise;
/// # impl Component for Cruise { const CATALOGS: &'static [CatalogUse] = &[]; }
/// # impl Requires<Speed> for Cruise {}
/// # impl Provides<Brake> for Cruise {}
/// fn start<S>(source: &S)
/// where
///     S: PortSource,
///     S::Port: Attached + Encoded,
/// {
///     let (_face, _port, _timer) =
///         Cruise::timed_publisher::<SpeedPub<Timed<Speed, S::Port>>, S>(source)
///             .ok()
///             .unwrap();
/// }
/// ```
///
/// ```compile_fail
/// # use ridl_rt::attach::{CatalogUse, Component, PortSource, Provides, Requires};
/// # use ridl_rt::contract::{CatalogHash, CatalogRef, Interface, InterfaceNo, Member};
/// # use ridl_rt::face::{Bind, ConsumerFace, Face, ProviderFace};
/// # use ridl_rt::port::{Attached, Encoded};
/// # use ridl_rt_timed::{Timed, TimedComponent};
/// # static C: CatalogRef = CatalogRef { name: "c", hash: CatalogHash([0; 32]) };
/// # struct Speed;
/// # struct Brake;
/// # impl Interface for Speed { const CATALOG: &'static CatalogRef = &C; const NUMBER: InterfaceNo = InterfaceNo(1); const PROVISIONAL: bool = false; const NAME: &'static str = "Speed"; const MEMBERS: &'static [Member] = &[]; }
/// # impl Interface for Brake { const CATALOG: &'static CatalogRef = &C; const NUMBER: InterfaceNo = InterfaceNo(2); const PROVISIONAL: bool = false; const NAME: &'static str = "Brake"; const MEMBERS: &'static [Member] = &[]; }
/// # macro_rules! face { ($f:ident, $i:ident, $side:ident) => {
/// #     struct $f<P>(P);
/// #     impl<P> Bind for $f<P> { type Port = P; fn new(p: P) -> Self { $f(p) } }
/// #     impl<P> Face for $f<P> { type Interface = $i; }
/// #     impl<P> $side for $f<P> {}
/// # }; }
/// # face!(SpeedPub, Speed, ProviderFace);
/// # face!(BrakePub, Brake, ProviderFace);
/// # face!(BrakeCli, Brake, ConsumerFace);
/// # struct Cruise;
/// # impl Component for Cruise { const CATALOGS: &'static [CatalogUse] = &[]; }
/// # impl Requires<Speed> for Cruise {}
/// # impl Provides<Brake> for Cruise {}
/// fn start<S>(source: &S)
/// where
///     S: PortSource,
///     S::Port: Attached + Encoded,
/// {
///     let (_face, _port, _timer) =
///         Cruise::timed_publisher::<BrakeCli<Timed<Brake, S::Port>>, S>(source)
///             .ok()
///             .unwrap();
/// }
/// ```
///
/// A face of an interface with nested members gets a wrapper that also times
/// every instance in `Interface::NESTED`: a write to a member of an instance
/// through the face is admitted and timed like a write to a member of the
/// outer interface.
///
/// [`Timer::run`]: crate::Timer::run
/// [`Timer::run_blocking`]: crate::Timer::run_blocking
pub trait TimedComponent: Component {
    /// Binds a provider face over a timed producer port, with the default
    /// [`TimingOptions`]. Returns the face, a clone of the timed port, and
    /// the timer, which is not started.
    ///
    /// # Errors
    ///
    /// [`TimedBindError::Source`] when the source returns no producer port,
    /// and [`TimedBindError::Timing`] when a timing of the interface cannot be
    /// met.
    #[allow(clippy::type_complexity)]
    fn timed_publisher<F, S>(
        source: &S,
    ) -> Result<(F, Timed<F::Interface, S::Port>, Timer<S::Port>), TimedBindError<S::Error>>
    where
        S: PortSource,
        S::Port: Attached + Encoded,
        F: Bind<Port = Timed<<F as Face>::Interface, S::Port>> + ProviderFace,
        Self: Provides<F::Interface>,
    {
        Self::timed_publisher_with::<F, S>(source, TimingOptions::default())
    }

    /// The same as [`timed_publisher`](TimedComponent::timed_publisher), with
    /// `opts`.
    ///
    /// # Errors
    ///
    /// [`TimedBindError::Source`] when the source returns no producer port,
    /// and [`TimedBindError::Timing`] when a timing of the interface cannot be
    /// met with `opts`.
    #[allow(clippy::type_complexity)]
    fn timed_publisher_with<F, S>(
        source: &S,
        opts: TimingOptions,
    ) -> Result<(F, Timed<F::Interface, S::Port>, Timer<S::Port>), TimedBindError<S::Error>>
    where
        S: PortSource,
        S::Port: Attached + Encoded,
        F: Bind<Port = Timed<<F as Face>::Interface, S::Port>> + ProviderFace,
        Self: Provides<F::Interface>,
    {
        Self::timed_publisher_with_margins::<F, S>(source, opts, MemberMargins::default())
    }

    /// The same as
    /// [`timed_publisher_with`](TimedComponent::timed_publisher_with), with
    /// the margins of single members. A member with an entry in `margins`
    /// uses it in place of `margin_ratio` and `margin_floor` of `opts`.
    ///
    /// # Errors
    ///
    /// [`TimedBindError::Source`] when the source returns no producer port,
    /// and [`TimedBindError::Timing`] when a timing of the interface cannot be
    /// met with `opts` and `margins`.
    #[allow(clippy::type_complexity)]
    fn timed_publisher_with_margins<F, S>(
        source: &S,
        opts: TimingOptions,
        margins: MemberMargins<F::Interface>,
    ) -> Result<(F, Timed<F::Interface, S::Port>, Timer<S::Port>), TimedBindError<S::Error>>
    where
        S: PortSource,
        S::Port: Attached + Encoded,
        F: Bind<Port = Timed<<F as Face>::Interface, S::Port>> + ProviderFace,
        Self: Provides<F::Interface>,
    {
        let port =
            Self::producer_port::<F::Interface, S>(source).map_err(TimedBindError::Source)?;
        let (timed, timer) = port.timed_with_margins::<F::Interface>(opts, margins)?;
        let clone = timed.clone();
        Ok((F::new(timed), clone, timer))
    }
}

impl<C: Component + ?Sized> TimedComponent for C {}

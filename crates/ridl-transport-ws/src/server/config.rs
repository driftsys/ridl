//! The server's configuration and the notes it records.

use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use ridl_rt::contract::{InterfaceNo, Ordinal, Tolerance};

use crate::frame::{
    ProtocolViolation, Target, DEFAULT_MESSAGE_LIMIT, MAX_MESSAGE_LIMIT, MIN_MESSAGE_LIMIT,
};

/// What the server records about a session: frames it dropped and events
/// that no frame reports to the client. Recording is through
/// [`Config::with_record`]; without a hook nothing is recorded.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Note {
    /// A malformed payload form was discarded without closing the session.
    Discarded(crate::frame::Discarded),
    /// A reversed-role value arrived before its subscription was accepted.
    NotSubscribed {
        /// The interaction named.
        target: Target,
    },
    /// Debug injection converted detected invalidity into declared invalidity.
    DetectedInvalid {
        /// The interaction named.
        target: Target,
        /// The detection the local signal port cannot carry.
        cause: ridl_rt::sample::Detection,
    },
    /// Debug injection could not raise an invalid occurrence on a byte port.
    CorruptOccurrence {
        /// The interaction named.
        target: Target,
        /// The detection the event port cannot carry.
        cause: ridl_rt::sample::Detection,
    },
    /// A remote event sequence skipped occurrences.
    EventGap {
        /// The interaction named.
        target: Target,
        /// The number of missing occurrences.
        count: u64,
    },
    /// A local debug port refused a delivered sample or occurrence, or its
    /// handler refused to serve an offered member.
    PortRefused {
        /// The interaction named.
        target: Target,
    },
    /// A message the codec could not read. The session closes with 1002.
    Violation(ProtocolViolation),
    /// A message that is not an `attach` arrived before the `attach`. The
    /// session closes with 1002. In the reversed role, this also covers a
    /// data frame before `attached`.
    MessageBeforeAttach,
    /// A second `attach` (or reversed-role `attached`) arrived on an open
    /// session. The session closes with 1002.
    SecondAttach,
    /// A provider-to-consumer form arrived from the client, with or without
    /// bytes after its header that a consumer would discard it for. The
    /// session closes with 1002. In the reversed role this instead names
    /// a consumer-to-provider form received from the provider.
    UnexpectedDirection,
    /// An `unsubscribe` named a kind the form does not admit. The frame is
    /// dropped.
    KindNotAdmitted {
        /// The interaction named.
        target: Target,
    },
    /// A value the backend holds does not fit one message under the limit of
    /// [`Config::max_message_bytes`], or is longer than its member's limit
    /// (frame specification §11.1 "The sizes"). No `publish` and no
    /// `occurrence` is sent for it; a reply is answered `corrupt`, and a
    /// `read` of a signal or a `fixed` is answered
    /// `contract(UnknownInteraction)`. A `fixed` that one message does not
    /// carry is sent in blocks, so a `fixed` is recorded only when it is
    /// longer than its member's limit, at most 65,280 bytes, or when the
    /// message limit is below one block message, 4,130 bytes, and the value
    /// does not fit one `publish`.
    ValueTooLarge {
        /// The interaction whose value did not fit.
        target: Target,
        /// The bytes the value needs.
        needed: usize,
    },
    /// A `request` repeated a `seq` the session has seen and is not answering
    /// again, or a reversed-role signal or event sequence did not advance.
    /// The frame is dropped.
    DuplicateDropped {
        /// The repeated `seq`.
        seq: u64,
    },
    /// A call was forgotten on the backend after no progress for
    /// [`Config::call_abandon_after`]. An open parameter stream uses its last
    /// received chunk, its received end, or a backend drain; a reply stream
    /// uses its last sent chunk or received credit. A duplex call is abandoned
    /// only when neither direction has progressed within the bound. A pending
    /// plain reply uses its upload end when present, or its request otherwise.
    /// Open uploads are ended with `stream_end interrupted`, even after a
    /// command's acknowledgment; an abandoned reply stream is also ended
    /// with `stream_end interrupted`. Other calls send nothing.
    CallAbandoned {
        /// The `seq` of the abandoned request.
        seq: u64,
    },
    /// A parameter stream chunk exceeded its member's payload limit.
    /// The stream is answered `corrupt`, the other open uploads are ended
    /// `interrupted`, and the call is forgotten.
    ChunkTooLarge {
        /// The request sequence number.
        seq: u64,
        /// The parameter stream number.
        stream: u8,
        /// The payload length in bytes.
        len: usize,
    },
    /// A `chunk` exceeded the credit granted on a parameter stream, or
    /// named a stream the member does not declare. The session closes with 1002.
    StreamCreditExceeded {
        /// The `correlation` of the `chunk`: the `seq` of the request it
        /// names.
        seq: u64,
    },
    /// The client stopped the reply stream of a call with a `stream_end`.
    /// The call was forgotten on the backend. Each open parameter stream is
    /// ended with `stream_end interrupted`; no more reply chunks are sent.
    StreamStopped {
        /// The `seq` of the request whose reply stream was stopped.
        seq: u64,
    },
    /// The backend reported a `contract(InvalidValue)` whose `Rule` the
    /// session's frame version does not carry (frame specification §9.6): a
    /// rule from a `ridl-rt` newer than this crate, or `Rule::Utf8` on a
    /// session below frame version 3. A `response` is sent as `corrupt` and an
    /// `answer` as `contract(ContractBroken)` instead.
    RuleNotCarried {
        /// The interaction answered.
        target: Target,
    },
    /// A response named no matching call in flight and was discarded (§5.3).
    UnknownCorrelation {
        /// The interaction named by the response.
        target: Target,
        /// The response correlation.
        correlation: u64,
    },
    /// A `subscribe`, `read`, `request` or `unsubscribe` named an interaction
    /// the member table does not hold, or holds under another kind, or a
    /// `chunk`, `stream_end` or `stream_credit` named a target other than the
    /// call its correlation names (frame specification §6.4). An
    /// `unsubscribe` or stream form is discarded without an answer; the
    /// other three are answered `contract(UnknownInteraction)`. In the
    /// reversed role, an unknown or wrong-kind `answer`, `publish` or
    /// `occurrence` is dropped.
    UnknownInteraction {
        /// The interaction named.
        target: Target,
    },
    /// [`Config::max_message_bytes`] is below what one message of this
    /// member needs: `needed` bytes, the 36 bytes of header and envelope
    /// plus the member's limit, and for a `fixed` the smaller of that and
    /// one block message, 4,130 bytes. Raise the limit with
    /// [`Config::with_max_message_bytes`], up to [`MAX_MESSAGE_LIMIT`]. The
    /// configuration cannot carry a payload the catalog allows, so
    /// [`serve`](crate::serve) records this before the opening handshake.
    /// [`serve_selected`](crate::serve_selected) records it after selection,
    /// when ordinary attach checks pass, with `refused(range)` or, if the
    /// capability check also fails, `refused(frame_version_unsupported)`.
    /// Both return [`Ended::ConfigRefused`](crate::Ended::ConfigRefused).
    MessageLimitTooSmall {
        /// The member whose messages need the most bytes.
        target: Target,
        /// The message limit the member needs.
        needed: usize,
    },
    /// [`Config::max_retained_bytes`] is below [`Config::max_message_bytes`]:
    /// one response of the largest message could close a session on its own.
    /// The configuration is refused where it is used, whatever the order of
    /// the calls that set the two values: [`serve`](crate::serve) records this
    /// before the opening handshake and returns
    /// [`Ended::ConfigRefused`](crate::Ended::ConfigRefused), and the selected
    /// and provided entry points refuse in the way they refuse
    /// [`Note::MessageLimitTooSmall`]. Raise the cap with
    /// [`Config::with_max_retained_bytes`] or lower the message limit with
    /// [`Config::with_max_message_bytes`].
    RetainedBelowMessageLimit {
        /// The cap that was set.
        retained: usize,
        /// The message limit that is above it.
        message: usize,
    },
}

/// A `max_message_bytes` outside the range [`MIN_MESSAGE_LIMIT`] to
/// [`MAX_MESSAGE_LIMIT`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LimitOutOfRange {
    /// The limit asked for.
    pub given: usize,
}

impl fmt::Display for LimitOutOfRange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "a message limit of {} bytes is outside the allowed range, {} to {} bytes",
            self.given, MIN_MESSAGE_LIMIT, MAX_MESSAGE_LIMIT
        )
    }
}

impl std::error::Error for LimitOutOfRange {}

/// A `max_retained_bytes` below [`DEFAULT_MESSAGE_LIMIT`], the default message
/// limit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RetainedTooSmall {
    /// The cap asked for.
    pub given: usize,
}

impl fmt::Display for RetainedTooSmall {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "a retained-bytes cap of {} bytes is below the smallest allowed, {} bytes",
            self.given, DEFAULT_MESSAGE_LIMIT
        )
    }
}

impl std::error::Error for RetainedTooSmall {}

/// The hook the server calls with each [`Note`].
pub(crate) type Record = Arc<dyn Fn(&Note) + Send + Sync>;

/// The hook the handshake calls with the request's `Origin` header.
pub(crate) type OriginCheck = Arc<dyn Fn(Option<&str>) -> bool + Send + Sync>;

/// The settings of one server.
#[derive(Clone)]
pub struct Config {
    /// How often the backend is polled: once per interval, whatever the
    /// client's message rate. A socket read waits until the next poll is
    /// due, so a read waits at most this long.
    pub poll_interval: Duration,
    /// How long between two pings.
    ///
    /// Set it below [`Config::liveness_timeout`]. With a `ping_interval` at
    /// or above it, the session of an idle client ends at the liveness
    /// timeout before the first ping is sent, because a client that is not
    /// pinged sends nothing (a browser sends no ping of its own).
    pub ping_interval: Duration,
    /// How long without any message from the client before the session is
    /// closed. Also bounds the wait after upgrade for `attach` (or for
    /// `attached` in a provided session), regardless of ping and pong traffic.
    pub liveness_timeout: Duration,
    /// How long a call whose outcome stays unknown is kept on the backend
    /// before it is forgotten.
    ///
    /// A zero duration forgets every call whose outcome is not known on the
    /// first poll after the request, so that call gets no `response`.
    pub call_abandon_after: Duration,
    max_message_bytes: usize,
    max_retained_bytes: usize,
    record: Option<Record>,
    origin_check: Option<OriginCheck>,
    tolerance: Tolerance,
    signal_tolerances: BTreeMap<(InterfaceNo, Ordinal), Tolerance>,
}

impl Default for Config {
    /// 20 ms between polls, a ping every 5 s, a liveness timeout of 15 s, a
    /// call abandoned after 60 s, a message limit of 16,164 bytes
    /// ([`DEFAULT_MESSAGE_LIMIT`]), a retained-bytes cap of 16 MiB, nothing
    /// recorded, no origin check, and [`Tolerance::DEFAULT`] for the freshness
    /// of a provided signal.
    fn default() -> Self {
        Config {
            poll_interval: Duration::from_millis(20),
            ping_interval: Duration::from_secs(5),
            liveness_timeout: Duration::from_secs(15),
            call_abandon_after: Duration::from_secs(60),
            max_message_bytes: DEFAULT_MESSAGE_LIMIT,
            max_retained_bytes: 16 * 1024 * 1024,
            record: None,
            origin_check: None,
            tolerance: Tolerance::DEFAULT,
            signal_tolerances: BTreeMap::new(),
        }
    }
}

impl Config {
    /// The tolerance for the signal `(iface, ordinal)`: the one set with
    /// [`with_signal_tolerance`](Self::with_signal_tolerance), else the one of
    /// the configuration.
    pub fn signal_tolerance(&self, iface: InterfaceNo, ordinal: Ordinal) -> &Tolerance {
        self.signal_tolerances
            .get(&(iface, ordinal))
            .unwrap_or(&self.tolerance)
    }

    /// Sets the tolerance applied to the freshness of the provided signals;
    /// the default is [`Tolerance::DEFAULT`], and [`Tolerance::EXACT`] gives
    /// the bound of the contract with nothing added.
    ///
    /// It applies to a signal published by the client of a provided session
    /// only. On the other path the server reads through the ports of its
    /// backend, and the runtime behind those ports applies its own tolerance.
    /// The time to live of an event is not affected.
    pub fn with_tolerance(mut self, tolerance: Tolerance) -> Self {
        self.tolerance = tolerance;
        self
    }

    /// Sets the tolerance for one provided signal, which replaces the one of
    /// [`with_tolerance`](Self::with_tolerance) for that signal. A later call
    /// for the same signal replaces the earlier one.
    ///
    /// It applies to a signal published by the client of a provided session
    /// only; see [`with_tolerance`](Self::with_tolerance).
    pub fn with_signal_tolerance(
        mut self,
        iface: InterfaceNo,
        ordinal: Ordinal,
        tolerance: Tolerance,
    ) -> Self {
        self.signal_tolerances.insert((iface, ordinal), tolerance);
        self
    }

    /// The largest message, in bytes, the server reads or sends.
    pub fn max_message_bytes(&self) -> usize {
        self.max_message_bytes
    }

    /// Sets the largest message the server reads or sends. The default is
    /// [`DEFAULT_MESSAGE_LIMIT`], which carries every catalog whose members
    /// keep their default ceilings. A catalog with a signal, an event, a
    /// command or a query whose limit is above 16,128 bytes needs a larger one:
    /// 36 bytes plus the largest limit of a member, up to
    /// [`MAX_MESSAGE_LIMIT`]. A limit above [`MAX_MESSAGE_LIMIT`] is refused,
    /// and so is a limit below [`MIN_MESSAGE_LIMIT`], under which no `attach`
    /// could be read.
    pub fn with_max_message_bytes(mut self, n: usize) -> Result<Self, LimitOutOfRange> {
        if !(MIN_MESSAGE_LIMIT..=MAX_MESSAGE_LIMIT).contains(&n) {
            return Err(LimitOutOfRange { given: n });
        }
        self.max_message_bytes = n;
        Ok(self)
    }

    /// The cap on the bytes of the responses a session keeps for a repeated
    /// `request` (frame specification §7). A session closes with 1008 when
    /// the kept bytes pass this value (see [`Config::with_max_retained_bytes`]).
    pub fn max_retained_bytes(&self) -> usize {
        self.max_retained_bytes
    }

    /// Sets the most bytes of the responses a session keeps for a repeated
    /// `request`. When a response sent would make the kept bytes pass `n`,
    /// the response is sent and the session is then closed with 1008. A cap
    /// below [`DEFAULT_MESSAGE_LIMIT`] is refused here, whatever the message
    /// limit. A cap below the configured message limit is refused where the
    /// configuration is used, with [`Note::RetainedBelowMessageLimit`], so
    /// that one response of the largest message never closes a session on its
    /// own, and the result does not depend on the order of the builder calls.
    pub fn with_max_retained_bytes(mut self, n: usize) -> Result<Self, RetainedTooSmall> {
        if n < DEFAULT_MESSAGE_LIMIT {
            return Err(RetainedTooSmall { given: n });
        }
        self.max_retained_bytes = n;
        Ok(self)
    }

    /// The note for a retained-bytes cap below the message limit, or `None`.
    /// Checked where the configuration is used, so that the order of the
    /// builder calls does not matter.
    pub(crate) fn retained_short(&self) -> Option<Note> {
        (self.max_retained_bytes < self.max_message_bytes).then_some(
            Note::RetainedBelowMessageLimit {
                retained: self.max_retained_bytes,
                message: self.max_message_bytes,
            },
        )
    }

    /// Sets the hook the server calls with each [`Note`].
    pub fn with_record(mut self, f: impl Fn(&Note) + Send + Sync + 'static) -> Self {
        self.record = Some(Arc::new(f));
        self
    }

    /// The recording hook, for the session.
    pub(crate) fn record(&self) -> Option<Record> {
        self.record.clone()
    }

    /// Sets the check the opening handshake applies to the request's
    /// `Origin` header. The handshake calls `f` with the header's value, or
    /// with `None` when the request has no `Origin` header, once the request
    /// is otherwise one the server upgrades. When `f` returns `false`, the
    /// request is answered `403 Forbidden` and [`serve`](crate::serve)
    /// returns [`Ended::Rejected`](crate::Ended::Rejected).
    ///
    /// Without a check, every `Origin` is accepted. A browser sends the
    /// origin of the page that opens the WebSocket, and any web page can open
    /// one to a local address, so a server that a browser reaches should set
    /// a check. A client that is not a browser sends any `Origin` it chooses,
    /// or none: the check is not authentication.
    pub fn with_origin_check(
        mut self,
        f: impl Fn(Option<&str>) -> bool + Send + Sync + 'static,
    ) -> Self {
        self.origin_check = Some(Arc::new(f));
        self
    }

    /// Whether the origin check, when one is set, accepts `origin`.
    pub(crate) fn origin_accepted(&self, origin: Option<&str>) -> bool {
        self.origin_check.as_ref().is_none_or(|f| f(origin))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_signal_tolerance_is_keyed_by_the_interface_and_the_ordinal() {
        let exact = Tolerance::EXACT;
        let config = Config::default().with_signal_tolerance(InterfaceNo(1), Ordinal(1), exact);
        assert_eq!(*config.signal_tolerance(InterfaceNo(1), Ordinal(1)), exact);
        assert_eq!(
            *config.signal_tolerance(InterfaceNo(2), Ordinal(1)),
            Tolerance::DEFAULT
        );
        assert_eq!(
            *config.signal_tolerance(InterfaceNo(1), Ordinal(2)),
            Tolerance::DEFAULT
        );
    }

    #[test]
    fn the_default_durations_keep_the_ping_before_the_liveness_timeout() {
        let config = Config::default();
        assert_eq!(config.poll_interval, Duration::from_millis(20));
        assert_eq!(config.ping_interval, Duration::from_secs(5));
        assert_eq!(config.liveness_timeout, Duration::from_secs(15));
        assert_eq!(config.call_abandon_after, Duration::from_secs(60));
        assert!(config.ping_interval < config.liveness_timeout);
    }

    #[test]
    fn the_default_limit_carries_a_catalog_of_default_ceilings() {
        assert_eq!(Config::default().max_message_bytes(), DEFAULT_MESSAGE_LIMIT);
        assert_eq!(DEFAULT_MESSAGE_LIMIT, 16_164);
    }

    /// The largest limit is 36 bytes of header and envelope plus 65,280
    /// bytes, the largest limit a member of any kind may have.
    #[test]
    fn a_limit_above_the_maximum_is_refused() {
        let err = Config::default().with_max_message_bytes(65_317).err();
        assert_eq!(err, Some(LimitOutOfRange { given: 65_317 }));
        assert!(err.unwrap().to_string().contains("294 to 65316"));
    }

    #[test]
    fn the_maximum_limit_is_accepted_and_is_not_the_default() {
        let config = Config::default()
            .with_max_message_bytes(65_316)
            .expect("accepted");
        assert_eq!(config.max_message_bytes(), 65_316);
        assert_eq!(MAX_MESSAGE_LIMIT, 65_316);
        assert_ne!(MAX_MESSAGE_LIMIT, DEFAULT_MESSAGE_LIMIT);
    }

    #[test]
    fn a_limit_between_the_default_and_the_maximum_is_accepted() {
        let config = Config::default().with_max_message_bytes(16_165).unwrap();
        assert_eq!(config.max_message_bytes(), 16_165);
    }

    #[test]
    fn a_retained_cap_below_the_default_message_limit_is_refused() {
        let config = Config::default().with_max_message_bytes(1024).unwrap();
        let err = config.clone().with_max_retained_bytes(16_163).err();
        assert_eq!(err, Some(RetainedTooSmall { given: 16_163 }));
        assert!(err.unwrap().to_string().contains("16164"));
        assert_eq!(
            config
                .with_max_retained_bytes(16_164)
                .unwrap()
                .max_retained_bytes(),
            16_164
        );
    }

    #[test]
    fn a_limit_below_the_minimum_is_refused() {
        let err = Config::default()
            .with_max_message_bytes(MIN_MESSAGE_LIMIT - 1)
            .err();
        assert_eq!(
            err,
            Some(LimitOutOfRange {
                given: MIN_MESSAGE_LIMIT - 1
            })
        );
    }

    #[test]
    fn the_minimum_limit_is_accepted() {
        let config = Config::default()
            .with_max_message_bytes(MIN_MESSAGE_LIMIT)
            .expect("accepted");
        assert_eq!(config.max_message_bytes(), MIN_MESSAGE_LIMIT);
    }
}

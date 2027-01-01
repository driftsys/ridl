//! The ports: the traits a runtime implements and generated code calls.
//!
//! Every port method returns without waiting. Waiting — blocking, `async`, or
//! a loop that drives the runtime — belongs to a face over a port, and this
//! crate defines no face. A port carries interface numbers, ordinals and
//! bytes, never a payload type: the generated binding decodes. No port method
//! takes the current time; a runtime reads its own [`Clock`]. The stamp of
//! [`EventRaiseAt::raise_at`] is the time an occurrence was raised, which the
//! caller gives, not the current time.
//!
//! A port is attached to one catalog ([`Attached`]), and the interface numbers
//! and ordinals its methods take are scoped by that catalog. A port type may
//! also state the encoding of the bytes it carries ([`Encoded`]), which is what
//! the generated face reads.
//!
//! One participant may hold both sides of an interface, and it is not excluded
//! from what it sends. A signal it publishes is readable by a signal reader of
//! its own, and an event it raises reaches an event source of its own that
//! subscribed. A command or a query it sends can be presented to a handler of
//! its own that serves the member, on the same terms as to any other
//! participant's handler, and is presented to it when no other handler serves
//! the member. This holds also when the participant holds its provider port and
//! its consumer port as two separate values of one attached instance. The rule
//! promises no order between these sends, and no delivery before the sending
//! call returns.
//!
//! [`ScannableSignals`], [`CoherentSignals`], [`SignalWake`] and
//! [`EventRaiseAt`] are extensions.
//! They describe mechanisms some runtimes have, not interaction semantics every
//! runtime must present, so a runtime may omit them. [`Wakeable`] is an
//! extension too: it is how a face that waits learns when to read a port again,
//! and a runtime that serves a generated async client implements it.
//! [`StreamCaller`] and [`StreamHandler`] are extensions as well: they carry the
//! streams of a call (ridl §12), and a runtime without streams omits them.
//!
//! Each trait below names the generated method it backs, so a reader who
//! arrived from generated code can find the port under it. The crate-level
//! documentation has the whole table, and
//! `docs/technotes/ridl-rt-by-example.md` in this repository walks it against
//! concrete generated code. The generated face calls [`StreamCaller`] and
//! [`StreamHandler`] for queries whose only stream is a reply of named
//! elements, bytes or text, commands with one parameter stream, and queries
//! with one parameter stream and a plain or named-element streamed reply.
//! Calls with two or more stream parameters have no generated method yet
//! (driftsys/ridl#1224).

use core::task::Waker;

mod scoped;
pub use scoped::{ScopedPort, Side};

pub use crate::contract::StreamNo;
use crate::contract::{CatalogRef, InterfaceNo, Ordinal, Tolerance};
use crate::encoding::Encoding;
use crate::error::{CallError, Contract};
use crate::sample::{Duration, Envelope, Freshness, Provenance, Timestamp};
use crate::trace::TraceContext;

/// A port attached to one catalog.
pub trait Attached {
    /// The catalog this port serves.
    fn catalog(&self) -> &CatalogRef;
}

/// The payload encoding of the bytes a port carries.
///
/// One session has one encoding (the frame specification's rule); a
/// transport that serves several encodings hands out one port type per
/// session, each typed with its own. Each transport picks its default
/// encoding from how coupled its two ends are, and the construction of the
/// port can override it; this crate takes no position on the default.
///
/// A separate trait, not a supertrait of [`Attached`], so a port that never
/// meets a face — a conformance fixture — is not forced to name an encoding.
/// It forwards through `&P` and `&mut P`, so a face reached over a borrowed
/// port reads the same encoding. The generated face reads a port's encoding
/// through this trait: its types and functions bound their port parameter on
/// it and take every size through `P::Encoding`, so a port whose encoding the
/// generated package does not carry is refused where the face is bound to it.
/// In this crate's workspace `ridl-loopback` implements it, on its aggregate
/// handle and on each of its six role handles. The design of the encodings a
/// package carries is tracked as driftsys/ridl#801.
pub trait Encoded {
    /// The encoding of the bytes this port carries.
    type Encoding: Encoding;
}

/// The clock envelopes are stamped from. A runtime has one.
///
/// The trait does not enforce the following. An implementation is expected to
/// provide it, because stamps, freshness reads and timers rely on it.
///
/// - It does not step backwards. A correction is applied gradually, not as one
///   step.
/// - It is cheap, because the runtime calls it for every stamp, every
///   freshness read and every timer.
/// - It does not block and cannot fail.
/// - In a vehicle gPTP domain with an arbitrary time scale, such as one with
///   no GNSS reference, the time base is the time of that domain rather than
///   true TAI. Lifetimes and freshness only use differences between times, so
///   they stay correct. Only a comparison with wall clock time is affected.
/// - Before synchronization, or after it is lost, the implementation chooses
///   what to do: hold over on the local oscillator, or report the fault. In
///   both cases it still does not step backwards.
pub trait Clock {
    /// The current time in the platform time base.
    fn now(&self) -> Timestamp;
}

/// A payload check registered by a generated binding.
pub type Check = fn(&[u8]) -> Result<(), crate::sample::Detection>;

/// Signals, consumer side.
///
/// A generated `Client` has one method per signal over this port. It reads
/// into a stack buffer sized from the payload's
/// [`MAX_SIZE`](crate::payload::Payload::MAX_SIZE), checks the bytes, and
/// returns a [`Sample`](crate::sample::Sample). The binding registers a check
/// through [`SignalReader::check_with`], so the runtime keeps the last good
/// bytes when a payload fails. The [`ReadError`] here reports the read itself.
pub trait SignalReader: Attached {
    /// Registers or replaces the check for one signal.
    ///
    /// From this call on, the runtime calls `check` on every payload it receives
    /// for this signal under `Live`, before replacing its held value. On `Ok`,
    /// the payload becomes the value. On `Err(d)`, it keeps the last good bytes
    /// (zero bytes when there are none), reports `Invalid(Cause::Detected(d))`,
    /// and takes the rejected publication's envelope. A later passing `Live`
    /// payload restores `Live`.
    ///
    /// A held `Live` value is checked immediately. If it fails, its bytes are
    /// cleared and its provenance becomes `Invalid(Cause::Detected(d))` with
    /// the held envelope. Registration is not a publication: it advances no
    /// generation and changes no `seq`. A second call replaces the check.
    ///
    /// The check is a plain function and calls no port, so the runtime may call
    /// it while holding its own lock.
    fn check_with(&self, iface: InterfaceNo, ord: Ordinal, check: Check);

    /// The tolerance the runtime adds to the staleness bound of one signal
    /// when it resolves the freshness of a read.
    ///
    /// A runtime that holds a tolerance returns it, so that a consumer built
    /// over the port applies the same bound. The default is
    /// [`Tolerance::EXACT`], the bound of the contract alone.
    fn tolerance(&self, iface: InterfaceNo, ordinal: Ordinal) -> Tolerance {
        let _ = (iface, ordinal);
        Tolerance::EXACT
    }

    /// Copies the signal's current value into the front of `out` and returns
    /// its provenance, its freshness and its envelope. The runtime resolves
    /// both the provenance and the freshness.
    ///
    /// A sample whose provenance is `Init` or `Invalid(_)` may carry
    /// zero bytes, because the runtime has no value to copy; `len` is then 0,
    /// and a generated face returns the channel's init value under that
    /// provenance (ADR-0021 decision 17).
    ///
    /// Returns [`ReadError::Short`] when `out` is shorter than the value.
    fn read(
        &self,
        iface: InterfaceNo,
        ord: Ordinal,
        out: &mut [u8],
    ) -> Result<RawSample, ReadError>;
}

/// What [`SignalReader::read`] returns beside the copied bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RawSample {
    /// Where the value comes from.
    pub provenance: Provenance,
    /// How old the value is.
    pub freshness: Freshness,
    /// The sender's timestamp and sequence number.
    pub envelope: Envelope,
    /// The number of bytes copied into `out`.
    pub len: usize,
}

/// Signals, provider side.
///
/// `set`, `invalidate` and `touch` stage a change. Each fails with
/// [`WriteError::Contract`] when the ordinal names no member, and with
/// [`WriteError::NotOwner`] when it names a member this provider does not
/// own. `commit` publishes every staged change, with one generation
/// increment and one timestamp per interface, taken from the runtime's
/// [`Clock`].
///
/// A generated `Publisher` has one method per signal over `set`, plus an
/// `invalidate_<name>` and a `commit`. The staging split is why a provider
/// that updates several signals of one interface and then commits produces one
/// coherent publication rather than several.
pub trait SignalWriter: Attached {
    /// Stages a new value.
    fn set(&mut self, iface: InterfaceNo, ord: Ordinal, bytes: &[u8]) -> Result<(), WriteError>;
    /// Stages the invalid state (ridl §4.5), with
    /// [`Cause::Declared`](crate::sample::Cause::Declared).
    fn invalidate(&mut self, iface: InterfaceNo, ord: Ordinal) -> Result<(), WriteError>;
    /// Stages a re-affirmation of the current value, without a new value.
    fn touch(&mut self, iface: InterfaceNo, ord: Ordinal) -> Result<(), WriteError>;
    /// Publishes everything staged. It cannot fail, so it reports nothing —
    /// including that the runtime behind the port is gone. A caller learns
    /// that from [`WriteError::Detached`] on a later `set`, `invalidate` or
    /// `touch`, never from that `commit`. What becomes of the changes staged
    /// before a commit whose runtime has already detached is not fixed here.
    fn commit(&mut self);
    /// Publishes the changes staged under `iface` and leaves every change
    /// staged under another interface staged.
    ///
    /// It follows the rules of [`commit`](SignalWriter::commit): one
    /// generation increment and one timestamp for `iface`, and it cannot
    /// fail.
    ///
    /// A conforming runtime overrides this method to publish only the changes
    /// staged under `iface`. The provided body calls `commit`, which publishes
    /// everything staged. It exists so that a runtime written before this
    /// method still compiles, and such a runtime does not conform: the
    /// conformance test
    /// `a_commit_of_one_interface_leaves_another_interface_staged` fails for it.
    /// `ridl_rt_timed::Timed` is the documented exception: it keeps the default
    /// by design. It is a timing wrapper that commits its whole port, so a
    /// commit through any number hands every write that the clone staged to the
    /// timing state.
    fn commit_interface(&mut self, iface: InterfaceNo) {
        let _ = iface;
        self.commit()
    }
}

/// Events, consumer side.
///
/// A generated `Client` has a `subscribe_<name>` per event, but a single
/// `next_event` for the whole interface, because [`next`](EventSource::next)
/// returns the next occurrence of anything subscribed and the payload type is
/// not known until its ordinal has been read. The generated method routes on
/// that ordinal into an enum with one variant per event.
///
/// # Trace context delivery
///
/// - A runtime that carries the trace context delivers, on every
///   [`RawOccurrence`] a `raise` produces (one for each subscriber), the
///   value its sender passed, unchanged.
/// - A runtime or transport that does not carry the trace context delivers
///   `None`.
/// - A sender's `None` is delivered as `None`.
pub trait EventSource: Attached {
    /// Starts delivery of the listed events.
    fn subscribe(&mut self, iface: InterfaceNo, ords: &[Ordinal]) -> Result<(), SubscribeError>;
    /// Stops delivery of the listed events.
    fn unsubscribe(&mut self, iface: InterfaceNo, ords: &[Ordinal]);
    /// Copies the next occurrence into the front of `out`. `Ok(None)` when no
    /// occurrence is waiting.
    ///
    /// Occurrences come in order, and a gap in `seq` is a loss (ridl §3.1). An
    /// occurrence older than its time to live is to be discarded (ridl §5.2).
    /// `ridl-loopback` applies that rule inside `next`: it drops an
    /// occurrence whose age is greater than the `max` of its member and returns
    /// the next one, so the consumer sees the dropped one as a gap in `seq`. The
    /// provided session of the WebSocket server applies it when it receives a
    /// frame. The timed consumer of `ridl-rt-timed` and the test doubles apply
    /// none, and a consumer over them that needs the rule compares the stamp
    /// with its own clock.
    /// [`ReadError::Short`] does not consume the occurrence: the next call
    /// returns the same one, unless a runtime that applies the time to live
    /// finds it expired in between.
    fn next(&mut self, out: &mut [u8]) -> Result<Option<RawOccurrence>, ReadError>;
}

/// What [`EventSource::next`] returns beside the copied bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RawOccurrence {
    /// The interface of the event.
    pub iface: InterfaceNo,
    /// The ordinal of the event.
    pub ord: Ordinal,
    /// The sender's timestamp and sequence number.
    pub envelope: Envelope,
    /// The trace context the sender passed to `raise`, or `None` (see the
    /// delivery rules on [`EventSource`]).
    pub trace: Option<TraceContext>,
    /// The number of bytes copied into `out`.
    pub len: usize,
}

/// Events, provider side.
///
/// A generated `Publisher` has one method per event over this port. Unlike a
/// signal, an occurrence is not staged and there is no `commit`: there is no
/// coherent set to assemble.
///
/// # Trace context delivery
///
/// - A runtime that carries the trace context delivers, on every
///   [`RawOccurrence`] a `raise` produces (one for each subscriber), the
///   value its sender passed, unchanged.
/// - A runtime or transport that does not carry the trace context delivers
///   `None`.
/// - A sender's `None` is delivered as `None`.
pub trait EventSink: Attached {
    /// Raises one occurrence.
    fn raise(
        &mut self,
        iface: InterfaceNo,
        ord: Ordinal,
        bytes: &[u8],
        trace: Option<TraceContext>,
    ) -> Result<(), RaiseError>;
}

/// Events, provider side, with a raise time given by the caller.
///
/// A timed producer queues an occurrence and sends it later. It uses this
/// trait to tell the runtime when the occurrence was raised, so the envelope
/// stamp is the raise time and not the time of the send.
///
/// [`raise_at`](EventRaiseAt::raise_at) is [`EventSink::raise`] with the
/// stamp given by the caller instead of read from the runtime's
/// [`Clock::now`]. The sequence number, the size limit, the owner check, the
/// delivery and the trace context are the same as for `raise`. Conversely,
/// `raise` means `raise_at` with `now()` as the stamp.
///
/// The runtime refuses the call with [`RaiseError::InvalidStamp`], and raises
/// nothing, in these cases:
///
/// - `stamp` is later than the runtime's `now()`.
/// - `stamp` is earlier than the stamp of the previous occurrence on the same
///   channel. A channel is one event, identified by `(iface, ord)`, in one
///   runtime.
///
/// The first occurrence on a channel has no earlier stamp to compare with, so
/// only the first rule applies to it. A stamp equal to the previous one is
/// accepted.
pub trait EventRaiseAt: EventSink {
    /// Raises one occurrence that was raised at `stamp`.
    fn raise_at(
        &mut self,
        iface: InterfaceNo,
        ord: Ordinal,
        bytes: &[u8],
        trace: Option<TraceContext>,
        stamp: Timestamp,
    ) -> Result<(), RaiseError>;
}

/// Calls, consumer side.
///
/// A command and a query are separate methods, because their outcomes differ
/// (ridl §6, §7).
///
/// A generated `Client` has one method per command and query over this port,
/// each returning a named future rather than an outcome, because nothing
/// here waits. The method sends when it is called; the future's `poll` reads
/// the outcome — [`ack`](Caller::ack) for a command, [`reply`](Caller::reply)
/// for a query — and calls [`forget`](Caller::forget) when it leaves the
/// waiting phase. A `require` clause is evaluated before sending, so a
/// failing precondition costs no round trip and is reported as
/// [`SendError::Contract`].
///
/// # Trace context delivery
///
/// - A runtime that carries the trace context delivers, on the [`Claim`] a
///   command or query produces, the value its sender passed, unchanged.
/// - A runtime or transport that does not carry the trace context delivers
///   `None`.
/// - A sender's `None` is delivered as `None`.
///
/// # The outcome of a sent call
///
/// Once a call is sent, its outcome is what the port returns from
/// [`ack`](Caller::ack) or [`reply`](Caller::reply). The port reports the
/// expired outcome, [`Transport::Undelivered`](crate::error::Transport::Undelivered)
/// for a command and [`Transport::Timeout`](crate::error::Transport::Timeout)
/// for a query, when the port decides that the call is lost. It never does so
/// before the deadline given through [`expire_at`](Caller::expire_at), and it
/// may do so later than that deadline.
pub trait Caller: Attached {
    /// Sends a command and returns the correlation of its outcome.
    fn command(
        &mut self,
        iface: InterfaceNo,
        ord: Ordinal,
        args: &[u8],
        trace: Option<TraceContext>,
    ) -> Result<Correlation, SendError>;
    /// Sends a query and returns the correlation of its reply.
    fn query(
        &mut self,
        iface: InterfaceNo,
        ord: Ordinal,
        args: &[u8],
        trace: Option<TraceContext>,
    ) -> Result<Correlation, SendError>;
    /// A command's delivery acknowledgment (ridl §6.1), once it is known:
    /// `Ok(())` when accepted, `Err(CallError::Contract(_))` when rejected,
    /// `Err(CallError::Transport(Transport::Corrupt))` when the provider could
    /// not read the command's argument bytes,
    /// `Err(CallError::Transport(Transport::Busy))` when the providing runtime
    /// refused the command at admission, and
    /// `Err(CallError::Transport(Transport::Undelivered))` when the port
    /// decided that the call is lost, which is never before the deadline given
    /// through [`expire_at`](Caller::expire_at). `None` while unknown, and always
    /// `None` for a query's correlation.
    ///
    /// `None` has two causes this method does not separate: the acknowledgment
    /// is not known yet, and `c` is a query's correlation, for which `None` is
    /// the standing answer. A caller that polls `ack` for a query's
    /// correlation therefore never finishes. The return carries no error, so
    /// keep the correlations [`command`](Caller::command) returned and ask
    /// only about those. After [`forget`](Caller::forget) a correlation's
    /// outcome is no longer retrievable, so do not ask about it.
    fn ack(&mut self, c: Correlation) -> Option<Result<(), CallError>>;
    /// A query's reply, once it is known: the reply bytes copied into the front
    /// of `out` and their length, or the error. `Ok(None)` while unknown.
    /// [`ReadError::Short`] does not consume the reply.
    ///
    /// The outer [`ReadError`] reports the port call itself: `Short` when
    /// `out` is too short, and `Detached` when the local runtime is gone.
    /// `reply` never returns `ReadError::Contract`. The inner [`CallError`] is
    /// the outcome from the peer or the transport, such as a contract error
    /// the provider settled, or [`Transport::Down`](crate::error::Transport::Down) when the connection to the
    /// peer is lost, or [`Transport::Timeout`](crate::error::Transport::Timeout)
    /// when the port decided that the call is lost, which is never before the
    /// deadline given through [`expire_at`](Caller::expire_at).
    fn reply(
        &mut self,
        c: Correlation,
        out: &mut [u8],
    ) -> Result<Option<Result<usize, CallError>>, ReadError>;
    /// Releases a correlation whose outcome the caller no longer needs.
    fn forget(&mut self, c: Correlation);
    /// Tells the port the instant after which the outcome of call `c` is the
    /// expired one if no other outcome is known.
    ///
    /// `deadline` is an instant on this port's clock ([`Clock::now`]). The
    /// call is expired when the port's clock reads more than `deadline`
    /// (`now > deadline`), so a call at exactly its deadline is not expired.
    /// The expired outcome is [`Transport::Undelivered`](crate::error::Transport::Undelivered)
    /// for a command and [`Transport::Timeout`](crate::error::Transport::Timeout)
    /// for a query.
    ///
    /// A second call for the same correlation replaces the first deadline. A
    /// call for a correlation that is unknown, forgotten or settled does
    /// nothing. A port that measures its own bound may ignore this method,
    /// and the default body does so. A type that forwards `Caller` must
    /// forward this method, because the default body would drop the deadline.
    fn expire_at(&mut self, c: Correlation, deadline: Timestamp) {
        let _ = (c, deadline);
    }
}

/// Identifies one sent call to its caller.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Correlation(pub u64);

/// The number of a call's reply stream (ridl §12). A stream parameter is
/// numbered from `1`; see [`StreamNo`].
pub const REPLY_STREAM: StreamNo = StreamNo(0);

/// Calls, provider side.
///
/// `next_claim` presents each delivered call once. A retransmission of a call
/// already presented is not presented again and receives the cached
/// acknowledgment. Two calls are presented again. One is a claim a dropped
/// handler held and did not settle: the runtime returns it to the waiting
/// calls, so another handler that serves the member can take it, as many
/// times as a holder is dropped (ADR-0021 decision 5), unless the handler
/// already moved one of the call's streams ([`StreamHandler`] states what
/// happens then). The other is a claim
/// offered through [`ReadError::ShortClaim`], which stays the next call, under
/// the same id, until it is read with a large enough buffer or settled by
/// that id (decision 5, amended 2026-09-28). Calls from two callers are never
/// merged, even when they carry the same `seq`. A call lost in transport is never presented. The
/// caller of a lost command sees [`Transport::Undelivered`](crate::error::Transport::Undelivered) from [`Caller::ack`];
/// the caller of a lost query sees [`Transport::Timeout`](crate::error::Transport::Timeout) from [`Caller::reply`].
/// The port reports either outcome when it decides that the call is lost,
/// never before the deadline given through [`Caller::expire_at`].
///
/// Every claim is settled. For a command, the generated dispatch settles
/// `Ok(&[])` after the arguments and `require` pass, before application code
/// runs. For a query, it settles with the reply bytes or the outcome the
/// caller sees.
///
/// An application implements neither this trait nor a claim loop. It
/// implements the generated `Provider` trait and polls the future the
/// generated `serve` returns, which on each poll makes one pass over the
/// claims already waiting, routes each by ordinal, decodes, evaluates
/// `require`, calls the provider, evaluates a query's `ensure`, and settles.
/// That future resolves in two cases only: at once, when this port's `serve`
/// refused the members, and later, when this port fails.
///
/// # Trace context delivery
///
/// - A runtime that carries the trace context delivers, on the [`Claim`] a
///   command or query produces, the value its sender passed, unchanged. The
///   same holds for the `trace` field of [`ReadError::ShortClaim`], which
///   reports that claim before its arguments are read.
/// - A runtime or transport that does not carry the trace context delivers
///   `None`.
/// - A sender's `None` is delivered as `None`.
pub trait Handler: Attached {
    /// Starts presenting calls to the listed members.
    fn serve(&mut self, iface: InterfaceNo, ords: &[Ordinal]) -> Result<(), ServeError>;
    /// Copies the next call's arguments into the front of `out`. `Ok(None)`
    /// when no call is waiting. When `out` is shorter than the next call's
    /// arguments, returns [`ReadError::ShortClaim`] with that call's
    /// [`ClaimId`] and the bytes it needs, and does not consume the call: a
    /// later `next_claim` with a buffer of at least `needed` bytes presents
    /// the same call under the same id. The id is assigned when the call is
    /// first presented, whether through `ShortClaim` or through `Ok(Some)`,
    /// and is unique in its channel. `next_claim` never returns
    /// [`ReadError::Short`].
    fn next_claim(&mut self, out: &mut [u8]) -> Result<Option<Claim>, ReadError>;
    /// Settles a claim with the reply bytes (empty for a command) or the
    /// outcome the caller sees. A provider settles
    /// [`CallError::Contract`] when the arguments break their typl
    /// constraints, a `require` clause fails, or an `ensure` clause fails,
    /// and `CallError::Transport(Transport::Corrupt)` when the argument
    /// bytes fail the structure check.
    ///
    /// A claim presented through [`ReadError::ShortClaim`] is settled the
    /// same way, with any outcome, although its arguments were never read:
    /// `settle` does not distinguish a read claim from an unread one. The
    /// settlement takes the call out of the waiting calls, so a later
    /// `next_claim` does not present it.
    fn settle(
        &mut self,
        claim: ClaimId,
        outcome: Result<&[u8], CallError>,
    ) -> Result<(), SettleError>;
}

/// One call presented to a provider.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Claim {
    /// Unique in its channel.
    pub id: ClaimId,
    /// The interface of the call.
    pub iface: InterfaceNo,
    /// The ordinal of the call. The descriptor at this ordinal gives the kind.
    pub ord: Ordinal,
    /// The caller's timestamp and sequence number. `seq` is unique for each
    /// caller, not for each channel.
    pub envelope: Envelope,
    /// The trace context the sender passed to `command` or `query`, or `None`
    /// (see the delivery rules on [`Handler`]).
    pub trace: Option<TraceContext>,
    /// The time left before the response bound passes. `None` when the call
    /// has no response bound, as in a catalog built before commands and queries
    /// took a default one (ridl §9.3).
    pub remaining: Option<Duration>,
    /// The number of argument bytes copied into `out`.
    pub len: usize,
}

/// Identifies one claim to its provider.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ClaimId(pub u64);

/// Extension: the streams of a call, consumer side (ridl §12).
///
/// A runtime that carries streams implements it beside [`Caller`]; a runtime
/// without streams is still a complete runtime, so no other port names it as a
/// bound. A stream is keyed by its call's [`Correlation`] and a [`StreamNo`]:
/// [`REPLY_STREAM`] is the reply stream, and `StreamNo(k)` from 1 is the
/// `k`-th stream parameter, counting only the stream parameters, in
/// declaration order. The caller sends the call with [`Caller::command`] or
/// [`Caller::query`], then pushes and ends each parameter stream and pulls
/// the reply stream until [`Pull::End`] or [`Pull::Failed`], then calls
/// [`forget`](Caller::forget). A task that waits registers
/// [`Interest::Stream`] with [`Wakeable`] before it pulls or pushes.
///
/// A push to a parameter stream may come before the provider takes the
/// call's claim: the runtime holds the pushed chunks, up to its window, until
/// the provider pulls them.
///
/// The rules every method follows:
///
/// - **The unit is the chunk.** A port never splits or merges a chunk: a pull
///   copies exactly one chunk, and a push offers exactly one. A port names no
///   payload type, so it cannot know whether a stream carries bytes or
///   elements, and a whole chunk is correct for both.
/// - **A push takes the whole chunk or nothing.** [`push`](StreamCaller::push)
///   answers `chunk.len()` when the chunk was taken, and 0 when the stream's
///   window is full and a non-empty chunk was not taken. That 0 is the
///   backpressure: the producer waits on [`Interest::Stream`] and pushes the
///   same chunk again. An empty chunk is a chunk, and it is always taken,
///   whatever the window: its push answers 0 and the receiver pulls
///   `Pull::Chunk(0)`. The window bounds the non-empty chunks only.
/// - **A reply stream ends with its call's settlement.** The provider ends the
///   reply stream with [`StreamHandler::end_claim`] on [`REPLY_STREAM`], which
///   settles the call `Ok` with no reply bytes, so [`Caller::reply`] reports
///   it as it reports a query whose reply has no bytes. A settlement with an
///   error ends the reply stream with that error, after the chunks already
///   pushed.
/// - **A stop on purpose is an abort.** A producer interrupts its stream with
///   [`abort`](StreamCaller::abort) and
///   `CallError::Transport(Transport::Interrupted)`; a receiver refuses what it
///   received with `abort` and the refusal's outcome. A
///   [`forget`](Caller::forget) stops every stream of the call that was not
///   ended with `Transport::Interrupted`, and keeps every stream its producer
///   ended; [`StreamHandler`] states what the provider reads afterwards.
///
/// Each method has two layers of error, as [`Caller::reply`] has. The outer
/// error is the port call itself: [`ReadError`] for a pull and the
/// `Contract` and `Detached` variants of [`PushError`] for the others. The
/// inner outcome, [`Pull::Failed`] or [`PushError::Failed`], is the other
/// side's verdict on the stream or the transport's.
///
/// Every method returns without waiting and copies into or out of a buffer the
/// caller supplies.
pub trait StreamCaller: Caller {
    /// Copies the next chunk of stream `s` of call `c` into the front of
    /// `out`.
    ///
    /// Answers [`Pull::Chunk`] with the chunk's length, [`Pull::Pending`] when
    /// no chunk is waiting, [`Pull::End`] once the producer ended the stream
    /// and every chunk before the end was pulled, and [`Pull::Failed`] when the
    /// stream stopped without its end. The outer error is the port call:
    /// [`ReadError::Short`] when the chunk does not fit `out`, which does not
    /// consume it; `ReadError::Contract(Contract::UnknownInteraction)` when the
    /// call or the stream number is unknown, and for a pull by the stream's
    /// producer; [`ReadError::Detached`] when the runtime behind the port is
    /// gone.
    ///
    /// A runtime that holds no member table, such as one attached to a
    /// catalog with no descriptor, does not know which streams a member
    /// declares: it accepts [`REPLY_STREAM`] on a query, and `StreamNo(1)` and
    /// `StreamNo(2)` on any call.
    ///
    /// Such a runtime counts only the stream parameters an operation has
    /// already named. After the [`forget`](Caller::forget) of a settled call
    /// none of whose stream parameters was named, the claim is no longer
    /// known, and a stream operation on it answers
    /// `Contract::UnknownInteraction`.
    ///
    /// Before the first chunk of the reply stream, a call that expired
    /// answers `Pull::Failed(CallError::Transport(Transport::Timeout))`.
    fn pull(&mut self, c: Correlation, s: StreamNo, out: &mut [u8]) -> Result<Pull, ReadError>;
    /// Offers one chunk to stream `s` of call `c`. Answers `chunk.len()` when
    /// the chunk was taken, and 0 when the window is full and a non-empty
    /// chunk was not taken. An empty chunk is always taken, whatever the
    /// window, and answers 0; the receiver pulls `Pull::Chunk(0)`. The errors
    /// are those of [`PushError`].
    fn push(&mut self, c: Correlation, s: StreamNo, chunk: &[u8]) -> Result<usize, PushError>;
    /// Ends stream `s` of call `c`: the receiver pulls the chunks before the
    /// end, then [`Pull::End`]. A second end is [`PushError::Ended`].
    fn end(&mut self, c: Correlation, s: StreamNo) -> Result<(), PushError>;
    /// Stops stream `s` of call `c` with outcome `e`, from either side of the
    /// stream: the producer interrupts it, or the receiver refuses what it
    /// received. When the producer aborts, the receiver pulls the chunks
    /// pushed before the abort, then `Pull::Failed(e)`. When the receiver
    /// refuses, the producer's next push or end answers
    /// `PushError::Failed(e)`, and the receiver reads none of what it
    /// refused: its unread chunks are dropped, and its later pulls answer
    /// `Pull::Failed(e)`. After its own abort, a producer's push and end
    /// answer [`PushError::Ended`].
    ///
    /// After the other side stopped the stream with outcome `e`, `abort`
    /// answers [`PushError::Ended`], while [`push`](StreamCaller::push) and
    /// [`end`](StreamCaller::end) answer `PushError::Failed(e)`. An abort of
    /// a stream that already ended or stopped answers `PushError::Ended` and
    /// changes nothing for the producer. By the receiver, it still drops the
    /// receiver's unread chunks: its later pulls answer `Pull::End`, or
    /// `Pull::Failed` with the outcome the stream stopped with, and a
    /// provider that aborts a stream parameter this way is done with it
    /// ([`StreamHandler`] states what that releases).
    fn abort(&mut self, c: Correlation, s: StreamNo, e: CallError) -> Result<(), PushError>;
}

/// Extension: the streams of a call, provider side (ridl §12).
///
/// The counterpart of [`StreamCaller`], keyed by the [`ClaimId`]
/// [`Handler::next_claim`] presented and a [`StreamNo`], under the same rules:
/// the unit is the chunk, a push takes the whole chunk or nothing, a reply
/// stream ends with the claim's settlement, and a stop on purpose is an
/// abort. The provider takes the claim through [`Handler::next_claim`], then
/// pulls each parameter stream until [`Pull::End`] and pushes the reply
/// stream until it calls [`end_claim`](StreamHandler::end_claim) on
/// [`REPLY_STREAM`]. A task that waits registers [`Interest::ClaimStream`]
/// with [`Wakeable`].
///
/// [`Handler::settle`] with an error on a claim whose reply is a stream has
/// the same effect on the claim and on the stream as
/// [`abort_claim`](StreamHandler::abort_claim) on [`REPLY_STREAM`] with that
/// error; the answers differ when the reply stream had already stopped, as
/// after the caller's refusal: `abort_claim` answers [`PushError::Ended`],
/// and `settle` answers `Ok(())`. [`Handler::settle`] with `Ok(&[])` on such
/// a claim ends the reply stream as `end_claim` does on [`REPLY_STREAM`],
/// with one difference after the caller refused the reply stream with outcome
/// `e`: `end_claim` answers `PushError::Failed(e)` and settles the claim with
/// `Err(e)`, while `settle(Ok(&[]))` records `Ok` and leaves the refusal on
/// the stream, so the caller's pulls still answer `Pull::Failed(e)`. What a
/// runtime does with non-empty bytes there is not specified, and a runtime
/// may refuse them. A command's claim is settled `Ok` at its
/// acknowledgment, before any chunk of a parameter stream is read, and a
/// refusal of a chunk after that travels on the stream, through
/// `abort_claim`, and reaches the producer through its next push or end; the
/// acknowledgment is not changed.
///
/// A claim offered through [`ReadError::ShortClaim`] and not yet taken has no
/// streams: a stream operation on it answers
/// `Contract::UnknownInteraction`, and a [`Wakeable`] registration on it is
/// woken at once. The provider takes the claim with a large enough buffer
/// first, or settles it by its id. So a claim that moves to another handler,
/// or returns to the waiting calls, has no stream that one holder has partly
/// read.
///
/// A handler dropped while it holds a claim on which it already moved a
/// stream (it pulled a chunk, an end or a failure, or pushed, ended or
/// aborted a stream) does not return the call to the waiting calls, because
/// another handler would read partial streams: every stream of the call that
/// has not ended stops with `CallError::Transport(Transport::Interrupted)`,
/// and the call settles with that error, which [`Caller::ack`] or
/// [`Caller::reply`] reports. A pull that answers [`Pull::Pending`] and a
/// [`Wakeable`] registration move nothing.
///
/// A caller's [`forget`](Caller::forget) follows the same rules whether the
/// claim was settled before it or not, once a provider has taken the call's
/// claim. A forget before that withdraws the call with all of its streams,
/// the ended ones too, because no provider has the claim to read them: before
/// any handler was presented the call (taken, or offered through a short
/// claim). A runtime that has already sent the call
/// to its provider cannot withdraw it; it then follows the rules below, as
/// for a claimed call.
/// A caller that needs a stream parameter it ended to reach the provider
/// waits for the claim's acknowledgment, through [`Interest::Outcome`], before
/// it forgets the call.
///
/// - A stream whose producer ended it is kept: the provider still pulls it,
///   chunk by chunk, up to [`Pull::End`].
/// - Every stream that was not ended stops with
///   `CallError::Transport(Transport::Interrupted)`: the provider pulls the
///   chunks pushed before the forget, then
///   `Pull::Failed(CallError::Transport(Transport::Interrupted))`.
/// - [`push_claim`](StreamHandler::push_claim) and
///   [`end_claim`](StreamHandler::end_claim) on the reply stream answer
///   `PushError::Failed(CallError::Transport(Transport::Interrupted))`; an
///   `end_claim` of a claim still held settles it all the same.
/// - The runtime keeps the call, and the slot it takes in the caller's call
///   table, until the provider is done with every stream parameter, or its
///   handler is gone, so a caller may find the table full sooner. A runtime
///   that holds no member table counts only the stream parameters an
///   operation has already named ([`StreamCaller::pull`] states the
///   consequence). The
///   provider is done with a stream parameter once it pulled
///   [`Pull::End`] or [`Pull::Failed`] from it, or aborted it with
///   [`abort_claim`](StreamHandler::abort_claim), also by an abort that
///   answers [`PushError::Ended`] because the stream had already ended or
///   stopped. The settlement of a query releases every stream parameter of
///   the query, and so does a settlement of a command with an error, which
///   refuses the whole call: the provider is done with them, their unread
///   chunks are dropped, and the caller's next push or end on one answers
///   `PushError::Failed(CallError::Transport(Transport::Interrupted))`; the
///   caller reads the settlement's error from [`Caller::reply`] or
///   [`Caller::ack`]. The settlement `Ok` of a command is its
///   acknowledgment and does not release them: its stream parameters go on
///   after it. Once a call whose claim was
///   already settled is released, its claim is no longer known, and a stream
///   operation on it answers `Contract::UnknownInteraction`; a claim still
///   held stays known until its settlement.
///
/// The errors have the two layers of [`StreamCaller`]'s.
pub trait StreamHandler: Handler {
    /// Reports whether the caller forgot this claim without consuming a chunk
    /// or delivering anything to the caller. It answers for every claim the
    /// provider can still name, including claims only offered to the provider
    /// and acknowledged commands whose claims were settled.
    /// A claim only offered and not forgotten answers `NotForgotten`.
    ///
    /// Register with [`Self::wake_on_claim_forget`] before querying, so a forget
    /// between registration and this query is not lost. A wake may be spurious;
    /// query again after every wake. The default cannot observe forgets and
    /// answers `NotForgotten`, preserving a face's existing stream behavior.
    /// A runtime that observes forgets overrides both methods.
    fn claim_forget(&self, _claim: ClaimId) -> ClaimForget {
        ClaimForget::NotForgotten
    }

    /// Registers one waker per claim for the caller's forget, independently of
    /// every stream's state. In particular, an ended parameter stream does not
    /// wake this registration at once, unlike [`Interest::ClaimStream`].
    /// A new registration replaces the old and wakes the displaced waker when
    /// it does not wake the same task. A stored registration is cleared when
    /// woken. A forgotten or unknown claim wakes the
    /// new waker at once. A wake may be spurious: register first, then confirm
    /// with [`Self::claim_forget`]. A provider that keeps working after
    /// [`ClaimForget::AfterEnd`] does not register again, because a registration
    /// is woken at once. It queries first and, only on `NotForgotten`, registers
    /// and queries again to catch a forget during registration.
    /// The default stores nothing and never wakes.
    fn wake_on_claim_forget(&self, _claim: ClaimId, _waker: &Waker) {}

    /// Copies the next chunk of stream `s` of the claim into the front of
    /// `out`, with the answers and errors of [`StreamCaller::pull`].
    fn pull_claim(
        &mut self,
        claim: ClaimId,
        s: StreamNo,
        out: &mut [u8],
    ) -> Result<Pull, ReadError>;
    /// Offers one chunk to stream `s` of the claim. Answers `chunk.len()` when
    /// the chunk was taken, and 0 when the window is full and a non-empty
    /// chunk was not taken. An empty chunk is always taken, whatever the
    /// window, and answers 0; the receiver pulls `Pull::Chunk(0)`.
    fn push_claim(&mut self, claim: ClaimId, s: StreamNo, chunk: &[u8])
        -> Result<usize, PushError>;
    /// Ends stream `s` of the claim. For [`REPLY_STREAM`] this is the claim's
    /// settlement: it settles the claim `Ok` with no reply bytes, and no
    /// [`Handler::settle`] follows. After the caller refused the reply stream
    /// with [`StreamCaller::abort`] and outcome `e`, it answers
    /// `PushError::Failed(e)` and settles the claim with `Err(e)`, so the
    /// claim does not stay unsettled.
    fn end_claim(&mut self, claim: ClaimId, s: StreamNo) -> Result<(), PushError>;
    /// Stops stream `s` of the claim with outcome `e`, from either side of the
    /// stream, as [`StreamCaller::abort`] does.
    fn abort_claim(&mut self, claim: ClaimId, s: StreamNo, e: CallError) -> Result<(), PushError>;
}

/// Whether the caller forgot a claim, as [`StreamHandler::claim_forget`] reports.
///
/// A command caller normally forgets after its acknowledgment and the producer
/// end of its parameter stream. `AfterEnd` lets a provider continue processing
/// that ended stream, including chunks or consumer work still pending.
#[must_use]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ClaimForget {
    /// The caller did not forget the call, or the runtime cannot tell.
    NotForgotten,
    /// The caller forgot after every named parameter stream ended without a
    /// stop, with at least one parameter stream named. The producer end and
    /// stop state remain relevant after the provider reads `End`, while the
    /// claim remains known. A command dropped after its sink ended and before
    /// its acknowledgment also answers `AfterEnd` and keeps its consumer.
    AfterEnd,
    /// The caller forgot with a parameter stream open or stopped, with no
    /// parameter stream named (including a call with none), or the runtime no
    /// longer knows the claim.
    Forgotten,
}

/// The outcome of one [`StreamCaller::pull`] or [`StreamHandler::pull_claim`].
#[must_use]
#[derive(Debug, PartialEq, Eq)]
pub enum Pull {
    /// One chunk was copied into `out`; its length.
    Chunk(usize),
    /// The producer ended the stream. Pulling again answers `End` again while
    /// the call, or the claim, is still known. After the `End` that
    /// completes a caller's [`forget`](Caller::forget), the claim may no
    /// longer be known ([`StreamHandler`] states when), and a pull answers
    /// `ReadError::Contract(Contract::UnknownInteraction)`.
    End,
    /// No chunk is waiting yet.
    Pending,
    /// The stream stopped without its end, or was refused: the outcome from
    /// the other side or the transport, such as
    /// `CallError::Transport(Transport::Interrupted)`.
    Failed(CallError),
}

/// A push, an end or an abort of a stream that failed.
///
/// Two layers, as for a pull. The port call itself is the first:
/// [`Contract`](PushError::Contract) and [`Detached`](PushError::Detached),
/// and [`TooLarge`](PushError::TooLarge) and [`Ended`](PushError::Ended),
/// which this side refuses before anything is sent.
/// [`Failed`](PushError::Failed) is the second: the other side's verdict on
/// the stream.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PushError {
    /// The chunk is longer than the member's limit: the limit a `[limits]`
    /// entry of the manifest gives it, else the default ceiling of its kind
    /// ([`contract::default_ceiling`](crate::contract::default_ceiling)).
    /// Nothing is pushed, as [`SendError::TooLarge`] refuses arguments.
    TooLarge {
        /// The limit in bytes.
        cap: usize,
    },
    /// The stream already ended or was aborted: a push, an end or an abort
    /// after its end.
    Ended,
    /// The other side stopped the stream: `CallError::Contract(_)` when the
    /// receiver refused a chunk at its boundary,
    /// `CallError::Transport(Transport::Corrupt)` when it could not decode
    /// one, and `CallError::Transport(Transport::Interrupted)` when it
    /// cancelled the stream or the call was forgotten.
    Failed(CallError),
    /// A contract error of the port call, such as
    /// `Contract::UnknownInteraction` for an unknown call or stream number,
    /// and for a push or an end by the stream's receiver.
    Contract(Contract),
    /// The runtime behind the port is gone.
    Detached,
}

/// `fixed`, consumer side (ridl §8).
///
/// The generated face carries no method over this port in this version: a
/// `fixed` is provisioned rather than interacted with, so the emitter writes
/// its descriptor and nothing else, and an application that needs a
/// provisioned value calls [`read_fixed`](FixedReader::read_fixed) itself.
/// There is no provider side either — a provisioned constant is supplied to
/// the runtime, not published by application code.
pub trait FixedReader: Attached {
    /// Copies the provisioned value into the front of `out` and returns its
    /// length.
    fn read_fixed(
        &self,
        iface: InterfaceNo,
        ord: Ordinal,
        out: &mut [u8],
    ) -> Result<usize, ReadError>;
}

/// Extension: signals in a store a consumer can walk. A runtime may omit it.
pub trait ScannableSignals: SignalReader {
    /// The interface's generation: a counter that each commit to the interface
    /// increments.
    ///
    /// The return carries no error, so an interface the port's catalog does
    /// not hold has no reserved answer: it gives a `u64` the caller cannot
    /// tell from a real generation. Ask only about an interface of
    /// [`catalog`](Attached::catalog).
    fn generation(&self, iface: InterfaceNo) -> u64;
    /// Writes the changes into `out`, interface by interface, in the order of
    /// `marks`, and updates `marks`. An interface's changes are written all
    /// together or not at all: when they do not fit in the rest of `out`,
    /// none of them is written, that interface's mark is not updated, and
    /// `scan` returns the number of entries written so far.
    ///
    /// The count alone does not say whether changes are still waiting, because
    /// a return of 0 has two causes. To tell them apart, compare each mark
    /// with its interface's [`generation`](ScannableSignals::generation) after
    /// the call:
    ///
    /// - every mark's `generation` equals `generation(iface)` — nothing had
    ///   changed, and the scan is complete;
    /// - some mark's `generation` is behind `generation(iface)` — that
    ///   interface's changes did not fit in `out`. When `scan` also returned
    ///   0, `out` is shorter than the changes of the first such interface in
    ///   the order of `marks`, and no call can make progress until `out` is
    ///   longer.
    ///
    /// A caller that scans in a loop therefore grows `out` when `scan` returns
    /// 0 and a mark is still behind its interface's generation.
    ///
    /// A [`ScopedPort`] also returns 0, whatever the length of `out`, on the
    /// provider side and when a mark names an interface outside its scope.
    fn scan(&self, marks: &mut [Watermark], out: &mut [Changed]) -> usize;
}

/// How far a consumer has scanned one interface.
///
/// A mark records the interface and the generation last scanned, with no
/// sequence number. Each [`Changed`] entry
/// carries its own signal's sequence number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Watermark {
    /// The interface.
    pub iface: InterfaceNo,
    /// The generation last scanned. Named `generation`, not `gen`, because
    /// `gen` is a reserved keyword in the 2024 edition, and the crate is also
    /// built and tested as edition 2024.
    pub generation: u64,
}

/// A signal that changed since a [`Watermark`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Changed {
    /// The interface of the signal.
    pub iface: InterfaceNo,
    /// The ordinal of the signal.
    pub ord: Ordinal,
    /// The signal's sequence number.
    pub seq: u64,
}

/// Extension: reads of several signals of one interface from one publication.
/// A runtime whose binding delivers each field separately cannot present this
/// and omits it.
pub trait CoherentSignals: SignalReader {
    /// Answers every ordinal in `ords` from one publication. Copies the values
    /// into `out` one after another, writes one `RawSample` for each ordinal
    /// into `samples` in the order of `ords`, and returns the number of bytes
    /// written to `out`.
    ///
    /// Returns [`ReadError::Short`] with the size the whole set needs when `out`
    /// is too short, [`ReadError::TooFewSamples`] with the number of entries
    /// `samples` needs when `samples` is shorter than `ords`, and
    /// `ReadError::Contract(Contract::UnknownInteraction)` when an ordinal
    /// names no member.
    fn read_coherent(
        &self,
        iface: InterfaceNo,
        ords: &[Ordinal],
        out: &mut [u8],
        samples: &mut [RawSample],
    ) -> Result<usize, ReadError>;
}

/// Extension: a wake when a signal of an interface is published. A consumer
/// that waits for the next publication registers a waker here, and reads the
/// signals again when it is woken. The consumer of `ridl-rt-timed` requires
/// this trait: a port without it cannot be consumed.
pub trait SignalWake: SignalReader {
    /// Registers `waker` to be woken once, after the next commit that
    /// sets or invalidates a signal of `iface`, or touches one that already
    /// has a publication. A touch of a signal with no publication changes
    /// nothing and wakes nothing. The waker is
    /// dropped after it wakes, so a consumer registers again before it waits
    /// again. A registration of a waker for which [`Waker::will_wake`] is true
    /// of one that the port already holds for the same interface adds nothing;
    /// any other registration adds a waker.
    fn wake_on_publish(&self, iface: InterfaceNo, waker: &Waker);

    /// Removes a waker that `wake_on_publish` stored for `iface` and that has
    /// not been woken, namely one for which [`Waker::will_wake`] is true of
    /// `waker`. It does nothing when no such waker is stored. A consumer calls
    /// it when it is dropped, so that the port keeps no publish waker of a
    /// consumer that is gone.
    fn cancel_publish_wake(&self, iface: InterfaceNo, waker: &Waker);
}

/// Extension: a port that can wake a task. A runtime that serves a generated
/// async client implements it.
///
/// No port method waits, so a task registers its interest here, reads the
/// port, and returns when the read finds nothing; the runtime wakes the task
/// when the thing it waits for may have changed, and the task reads the port
/// again.
///
/// The contract:
///
/// - **One waker per kind of key per handle.** [`wake_on`](Wakeable::wake_on)
///   stores a clone of `waker` on the handle it is called on, one for each
///   kind — `Slot`, `Event`, `Claim` — and an `Outcome` waker with its call.
///   A `Stream` or `ClaimStream` waker is stored with its call or its claim,
///   one for each stream, so a task that waits on two streams of one call
///   registers both.
///   A change to any key of that kind that the handle observes wakes the
///   stored waker, so a task that registers `Event(a)` and then `Event(b)` is
///   woken by an occurrence of either; the task reads the port again and
///   finds out which.
/// - **A refresh or a displacement.** A `wake_on` whose waker
///   [`will_wake`](Waker::will_wake) the stored one is a refresh:
///   it replaces the stored waker without waking it, because a task
///   registers on every poll and waking it for its own registration would
///   schedule the next poll from every poll. A waker of another task
///   displaces the stored one, and the displaced waker is woken, so no task
///   waits on a registration that can no longer fire. A second task waiting
///   for the same events holds a second handle, and each handle's waiter is
///   woken.
/// - **Woken at most once.** A stored waker is woken after every change of
///   its kind becomes visible, and is cleared when woken. A spurious wake is
///   allowed: a runtime with one unkeyed "something changed" source may wake
///   every waiter it holds on any change.
/// - **Register, then read.** The caller registers on every poll, and
///   registers before it reads the port, so a change between the read and
///   the return still wakes it.
/// - **Unobserved kinds and unknown correlations.** What a runtime does when
///   [`wake_on`](Wakeable::wake_on) names a kind of key that nothing observes,
///   or an `Outcome` correlation it does not know, is the runtime's choice;
///   the contract states no behaviour for either case.
///
/// [`Interest::Event`] and [`Interest::Claim`] are keyed per interface,
/// because [`EventSource::next`] and [`Handler::next_claim`] drain one queue
/// whatever the ordinal, and the subscription and the served set already
/// filter by member.
pub trait Wakeable {
    /// Wakes `waker` when the thing `what` names may have changed, under the
    /// contract above.
    fn wake_on(&self, what: Interest, waker: &Waker);
}

/// What a task waits for, as [`Wakeable::wake_on`] takes it.
///
/// Exhaustive: a runtime handles every key, because an unknown key has no
/// safe default. Ignoring it leaves the waiter waiting, and waking it at once
/// makes a busy loop. A new key is a 0.x minor (ADR-0021 decision 13).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Interest {
    /// The outcome of one call is known.
    Outcome(Correlation),
    /// A slot for a new call is free.
    Slot,
    /// An occurrence of one of the interface's events is waiting.
    Event(InterfaceNo),
    /// A claim on one of the interface's members is waiting.
    Claim(InterfaceNo),
    /// Stream `StreamNo` of one call changed: a chunk or its end arrived, its
    /// window freed, the provider stopped it with an abort, the call was
    /// settled or forgotten, or the provider's handler was dropped. The
    /// waker is stored
    /// with the call, as an `Outcome` waker is, one for each stream of the
    /// call.
    Stream(Correlation, StreamNo),
    /// Stream `StreamNo` of one claim changed, on the provider's side: a chunk
    /// or its end arrived, its window freed, the caller stopped it with an
    /// abort, the caller forgot the call, or a settlement released it.
    /// The waker is stored with the claim, one for each stream of the claim.
    /// An ended stream may wake this registration at once; use
    /// [`StreamHandler::wake_on_claim_forget`] to wait independently for the
    /// caller's forget after a parameter stream ended.
    ClaimStream(ClaimId, StreamNo),
}

/// A read that failed.
///
/// One enum serves every read on every port, so a variant can be unreachable
/// for the method that returns it: [`TooFewSamples`](ReadError::TooFewSamples)
/// belongs to [`CoherentSignals::read_coherent`] alone, and
/// [`Caller::reply`] never returns [`Contract`](ReadError::Contract). Each
/// method documents what it can return.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadError {
    /// The output buffer is too short. Nothing was consumed.
    Short {
        /// The bytes the read needs.
        needed: usize,
    },
    /// The output buffer is too short for the next claim's arguments
    /// ([`Handler::next_claim`] alone). Nothing was consumed: the claim stays
    /// the next one, and a later `next_claim` with a buffer of at least
    /// `needed` bytes presents it under the same `claim`. The id is reported
    /// so that a provider can settle the claim without reading its
    /// arguments; the generated `serve` settles it
    /// `CallError::Transport(Transport::Corrupt)`, because an argument that
    /// does not fit the serving interface's `MAX_BUFFER_SIZE` — its largest
    /// argument or reply payload, larger than any valid encoding of its
    /// members — is not a well-formed encoding of one; a claim naming another
    /// interface may be validly larger, and is settled the same, because the
    /// serving step cannot read it (ADR-0021 decision 5, amended
    /// 2026-09-28).
    ShortClaim {
        /// The claim whose arguments did not fit.
        claim: ClaimId,
        /// The bytes the read needs.
        needed: usize,
        /// The trace context the sender passed to `command` or `query`, or
        /// `None`, under the delivery rules on [`Handler`] that apply to
        /// [`Claim::trace`]. A provider that settles the claim without
        /// reading it has the context here.
        trace: Option<TraceContext>,
    },
    /// `samples` has fewer entries than `ords`. Nothing was consumed.
    TooFewSamples {
        /// The entries `samples` needs.
        needed: usize,
    },
    /// A contract error, such as an unknown interaction.
    Contract(Contract),
    /// The runtime behind the port is gone.
    Detached,
    /// The port is a [`Borrowed`] view of a nested interface instance, which
    /// takes no occurrence from the event queue: the face that owns the port
    /// takes every occurrence and routes it by interface number. Nothing was
    /// consumed.
    Borrowed,
}

/// A [`SignalWriter::set`], [`SignalWriter::invalidate`] or
/// [`SignalWriter::touch`] that failed.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WriteError {
    /// The value is longer than the signal's limit: the limit a `[limits]`
    /// entry of the manifest gives it, else the default ceiling of a
    /// signal ([`contract::default_ceiling`](crate::contract::default_ceiling)).
    /// The value is not staged. This is the one refusal of a payload's size
    /// on send (ADR-0030 decision 19).
    TooLarge {
        /// The limit in bytes.
        cap: usize,
    },
    /// This provider does not own the signal.
    NotOwner,
    /// A contract error, such as an unknown interaction.
    Contract(Contract),
    /// The runtime behind the port is gone.
    Detached,
}

/// An [`EventSink::raise`] or [`EventRaiseAt::raise_at`] that failed.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RaiseError {
    /// The runtime cannot accept an occurrence now. Retryable.
    Busy,
    /// The occurrence is longer than the event's limit: the limit a
    /// `[limits]` entry of the manifest gives it, else the default ceiling of
    /// an event ([`contract::default_ceiling`](crate::contract::default_ceiling)).
    /// Nothing is raised. This is the one refusal of a payload's size on send
    /// (ADR-0030 decision 19).
    TooLarge {
        /// The limit in bytes.
        cap: usize,
    },
    /// This provider does not own the event.
    NotOwner,
    /// A contract error, such as an unknown interaction.
    Contract(Contract),
    /// The stamp given to [`EventRaiseAt::raise_at`] is later than the
    /// runtime's [`Clock::now`], or earlier than the previous stamp on the
    /// same event channel. Nothing is raised.
    InvalidStamp,
    /// The runtime behind the port is gone.
    Detached,
}

/// A [`Caller::command`] or [`Caller::query`] that failed before sending.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SendError {
    /// The runtime cannot accept a call now. Retryable.
    Busy,
    /// The arguments are longer than the call's limit: the limit a
    /// `[limits]` entry of the manifest gives it, else the default ceiling of
    /// a command or a query
    /// ([`contract::default_ceiling`](crate::contract::default_ceiling)).
    /// Nothing is sent. This is the one refusal of a payload's size on send
    /// (ADR-0030 decision 19).
    TooLarge {
        /// The limit in bytes.
        cap: usize,
    },
    /// A contract error, such as an unknown interaction.
    Contract(Contract),
    /// The runtime behind the port is gone.
    Detached,
}

/// An [`EventSource::subscribe`] that failed.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubscribeError {
    /// A contract error: an unknown interaction fails when subscribing (ridl
    /// §10.2).
    Contract(Contract),
    /// The runtime behind the port is gone.
    Detached,
}

/// A [`Handler::serve`] that failed.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServeError {
    /// A contract error, such as an unknown interaction.
    Contract(Contract),
    /// This provider does not own the call.
    NotOwner,
    /// The runtime behind the port is gone.
    Detached,
}

/// A [`Handler::settle`] that failed.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettleError {
    /// The claim was already settled, or was never issued.
    UnknownClaim,
    /// The reply is longer than the call's limit: the limit a `[limits]`
    /// entry of the manifest gives it, else the default ceiling of a
    /// command or a query
    /// ([`contract::default_ceiling`](crate::contract::default_ceiling)).
    /// No outcome is recorded, and the claim stays settleable. The generated
    /// interaction face settles a refused query reply again with
    /// `Transport::Corrupt` (driftsys/ridl#1260). This is the
    /// one refusal of a payload's size on send (ADR-0030 decision 19).
    TooLarge {
        /// The limit in bytes.
        cap: usize,
    },
    /// The runtime behind the port is gone.
    Detached,
}

// Forwarding impls (ADR-0021 decision 11).
//
// Every port trait above is implemented for `&mut P`, and the nine whose
// methods all take `&self`, or that have no methods — `Attached`, `Clock`,
// `SignalReader`, `FixedReader`, `ScannableSignals`, `CoherentSignals`,
// `SignalWake`, `Wakeable` and `Encoded` — also for `&P`.
// What they buy is one thing: a value generic over a port trait, such as a
// generated face, can be built over a reference to a port rather than over the
// port itself. A wrapper that adds tracing and a test double are accepted by
// such a bound with or without them, because each implements the port traits
// itself.
//
// `impl<P: T + ?Sized> T for Box<P>` is deferred: it needs `alloc`, which only
// the `std` feature brings in, and nothing needs a boxed port (ADR-0021 open
// question 5).

impl<P: Attached + ?Sized> Attached for &P {
    fn catalog(&self) -> &CatalogRef {
        (**self).catalog()
    }
}

impl<P: Attached + ?Sized> Attached for &mut P {
    fn catalog(&self) -> &CatalogRef {
        (**self).catalog()
    }
}

impl<P: Encoded + ?Sized> Encoded for &P {
    type Encoding = P::Encoding;
}

impl<P: Encoded + ?Sized> Encoded for &mut P {
    type Encoding = P::Encoding;
}

impl<P: Clock + ?Sized> Clock for &P {
    fn now(&self) -> Timestamp {
        (**self).now()
    }
}

impl<P: Clock + ?Sized> Clock for &mut P {
    fn now(&self) -> Timestamp {
        (**self).now()
    }
}

impl<P: SignalReader + ?Sized> SignalReader for &P {
    fn check_with(&self, iface: InterfaceNo, ord: Ordinal, check: Check) {
        (**self).check_with(iface, ord, check);
    }
    fn tolerance(&self, iface: InterfaceNo, ordinal: Ordinal) -> Tolerance {
        (**self).tolerance(iface, ordinal)
    }
    fn read(
        &self,
        iface: InterfaceNo,
        ord: Ordinal,
        out: &mut [u8],
    ) -> Result<RawSample, ReadError> {
        (**self).read(iface, ord, out)
    }
}

impl<P: SignalReader + ?Sized> SignalReader for &mut P {
    fn check_with(&self, iface: InterfaceNo, ord: Ordinal, check: Check) {
        (**self).check_with(iface, ord, check);
    }
    fn tolerance(&self, iface: InterfaceNo, ordinal: Ordinal) -> Tolerance {
        (**self).tolerance(iface, ordinal)
    }
    fn read(
        &self,
        iface: InterfaceNo,
        ord: Ordinal,
        out: &mut [u8],
    ) -> Result<RawSample, ReadError> {
        (**self).read(iface, ord, out)
    }
}

impl<P: SignalWriter + ?Sized> SignalWriter for &mut P {
    fn set(&mut self, iface: InterfaceNo, ord: Ordinal, bytes: &[u8]) -> Result<(), WriteError> {
        (**self).set(iface, ord, bytes)
    }
    fn invalidate(&mut self, iface: InterfaceNo, ord: Ordinal) -> Result<(), WriteError> {
        (**self).invalidate(iface, ord)
    }
    fn touch(&mut self, iface: InterfaceNo, ord: Ordinal) -> Result<(), WriteError> {
        (**self).touch(iface, ord)
    }
    fn commit(&mut self) {
        (**self).commit();
    }
    fn commit_interface(&mut self, iface: InterfaceNo) {
        (**self).commit_interface(iface);
    }
}

impl<P: EventSource + ?Sized> EventSource for &mut P {
    fn subscribe(&mut self, iface: InterfaceNo, ords: &[Ordinal]) -> Result<(), SubscribeError> {
        (**self).subscribe(iface, ords)
    }
    fn unsubscribe(&mut self, iface: InterfaceNo, ords: &[Ordinal]) {
        (**self).unsubscribe(iface, ords);
    }
    fn next(&mut self, out: &mut [u8]) -> Result<Option<RawOccurrence>, ReadError> {
        (**self).next(out)
    }
}

impl<P: EventSink + ?Sized> EventSink for &mut P {
    fn raise(
        &mut self,
        iface: InterfaceNo,
        ord: Ordinal,
        bytes: &[u8],
        trace: Option<TraceContext>,
    ) -> Result<(), RaiseError> {
        (**self).raise(iface, ord, bytes, trace)
    }
}

impl<P: EventRaiseAt + ?Sized> EventRaiseAt for &mut P {
    fn raise_at(
        &mut self,
        iface: InterfaceNo,
        ord: Ordinal,
        bytes: &[u8],
        trace: Option<TraceContext>,
        stamp: Timestamp,
    ) -> Result<(), RaiseError> {
        (**self).raise_at(iface, ord, bytes, trace, stamp)
    }
}

impl<P: Caller + ?Sized> Caller for &mut P {
    fn command(
        &mut self,
        iface: InterfaceNo,
        ord: Ordinal,
        args: &[u8],
        trace: Option<TraceContext>,
    ) -> Result<Correlation, SendError> {
        (**self).command(iface, ord, args, trace)
    }
    fn query(
        &mut self,
        iface: InterfaceNo,
        ord: Ordinal,
        args: &[u8],
        trace: Option<TraceContext>,
    ) -> Result<Correlation, SendError> {
        (**self).query(iface, ord, args, trace)
    }
    fn ack(&mut self, c: Correlation) -> Option<Result<(), CallError>> {
        (**self).ack(c)
    }
    fn reply(
        &mut self,
        c: Correlation,
        out: &mut [u8],
    ) -> Result<Option<Result<usize, CallError>>, ReadError> {
        (**self).reply(c, out)
    }
    fn forget(&mut self, c: Correlation) {
        (**self).forget(c);
    }
    fn expire_at(&mut self, c: Correlation, deadline: Timestamp) {
        (**self).expire_at(c, deadline);
    }
}

impl<P: Handler + ?Sized> Handler for &mut P {
    fn serve(&mut self, iface: InterfaceNo, ords: &[Ordinal]) -> Result<(), ServeError> {
        (**self).serve(iface, ords)
    }
    fn next_claim(&mut self, out: &mut [u8]) -> Result<Option<Claim>, ReadError> {
        (**self).next_claim(out)
    }
    fn settle(
        &mut self,
        claim: ClaimId,
        outcome: Result<&[u8], CallError>,
    ) -> Result<(), SettleError> {
        (**self).settle(claim, outcome)
    }
}

impl<P: StreamCaller + ?Sized> StreamCaller for &mut P {
    fn pull(&mut self, c: Correlation, s: StreamNo, out: &mut [u8]) -> Result<Pull, ReadError> {
        (**self).pull(c, s, out)
    }
    fn push(&mut self, c: Correlation, s: StreamNo, chunk: &[u8]) -> Result<usize, PushError> {
        (**self).push(c, s, chunk)
    }
    fn end(&mut self, c: Correlation, s: StreamNo) -> Result<(), PushError> {
        (**self).end(c, s)
    }
    fn abort(&mut self, c: Correlation, s: StreamNo, e: CallError) -> Result<(), PushError> {
        (**self).abort(c, s, e)
    }
}

impl<P: StreamHandler + ?Sized> StreamHandler for &mut P {
    fn claim_forget(&self, claim: ClaimId) -> ClaimForget {
        (**self).claim_forget(claim)
    }
    fn wake_on_claim_forget(&self, claim: ClaimId, waker: &Waker) {
        (**self).wake_on_claim_forget(claim, waker)
    }

    fn pull_claim(
        &mut self,
        claim: ClaimId,
        s: StreamNo,
        out: &mut [u8],
    ) -> Result<Pull, ReadError> {
        (**self).pull_claim(claim, s, out)
    }
    fn push_claim(
        &mut self,
        claim: ClaimId,
        s: StreamNo,
        chunk: &[u8],
    ) -> Result<usize, PushError> {
        (**self).push_claim(claim, s, chunk)
    }
    fn end_claim(&mut self, claim: ClaimId, s: StreamNo) -> Result<(), PushError> {
        (**self).end_claim(claim, s)
    }
    fn abort_claim(&mut self, claim: ClaimId, s: StreamNo, e: CallError) -> Result<(), PushError> {
        (**self).abort_claim(claim, s, e)
    }
}

impl<P: FixedReader + ?Sized> FixedReader for &P {
    fn read_fixed(
        &self,
        iface: InterfaceNo,
        ord: Ordinal,
        out: &mut [u8],
    ) -> Result<usize, ReadError> {
        (**self).read_fixed(iface, ord, out)
    }
}

impl<P: FixedReader + ?Sized> FixedReader for &mut P {
    fn read_fixed(
        &self,
        iface: InterfaceNo,
        ord: Ordinal,
        out: &mut [u8],
    ) -> Result<usize, ReadError> {
        (**self).read_fixed(iface, ord, out)
    }
}

impl<P: ScannableSignals + ?Sized> ScannableSignals for &P {
    fn generation(&self, iface: InterfaceNo) -> u64 {
        (**self).generation(iface)
    }
    fn scan(&self, marks: &mut [Watermark], out: &mut [Changed]) -> usize {
        (**self).scan(marks, out)
    }
}

impl<P: ScannableSignals + ?Sized> ScannableSignals for &mut P {
    fn generation(&self, iface: InterfaceNo) -> u64 {
        (**self).generation(iface)
    }
    fn scan(&self, marks: &mut [Watermark], out: &mut [Changed]) -> usize {
        (**self).scan(marks, out)
    }
}

impl<P: CoherentSignals + ?Sized> CoherentSignals for &P {
    fn read_coherent(
        &self,
        iface: InterfaceNo,
        ords: &[Ordinal],
        out: &mut [u8],
        samples: &mut [RawSample],
    ) -> Result<usize, ReadError> {
        (**self).read_coherent(iface, ords, out, samples)
    }
}

impl<P: CoherentSignals + ?Sized> CoherentSignals for &mut P {
    fn read_coherent(
        &self,
        iface: InterfaceNo,
        ords: &[Ordinal],
        out: &mut [u8],
        samples: &mut [RawSample],
    ) -> Result<usize, ReadError> {
        (**self).read_coherent(iface, ords, out, samples)
    }
}

impl<P: SignalWake + ?Sized> SignalWake for &P {
    fn wake_on_publish(&self, iface: InterfaceNo, waker: &Waker) {
        (**self).wake_on_publish(iface, waker);
    }

    fn cancel_publish_wake(&self, iface: InterfaceNo, waker: &Waker) {
        (**self).cancel_publish_wake(iface, waker);
    }
}

impl<P: SignalWake + ?Sized> SignalWake for &mut P {
    fn wake_on_publish(&self, iface: InterfaceNo, waker: &Waker) {
        (**self).wake_on_publish(iface, waker);
    }

    fn cancel_publish_wake(&self, iface: InterfaceNo, waker: &Waker) {
        (**self).cancel_publish_wake(iface, waker);
    }
}

impl<P: Wakeable + ?Sized> Wakeable for &P {
    fn wake_on(&self, what: Interest, waker: &Waker) {
        (**self).wake_on(what, waker);
    }
}

impl<P: Wakeable + ?Sized> Wakeable for &mut P {
    fn wake_on(&self, what: Interest, waker: &Waker) {
        (**self).wake_on(what, waker);
    }
}

/// A view of a port held in a [`RefCell`](core::cell::RefCell), which several
/// views share.
///
/// A generated `Client`, blocking `Client` or `Publisher` of an interface
/// that hands out views of nested instances holds its port in a `RefCell`
/// and gives each view of an instance a `Borrowed` over that cell; `serve`
/// holds its handler directly and hands each instance's provider no port.
/// Each method borrows the cell for the length of the one port call it
/// forwards, so two views over one cell make calls in turn without a borrow
/// conflict. A call made while another borrow of the cell is held panics, as
/// [`RefCell::borrow_mut`](core::cell::RefCell::borrow_mut) does.
///
/// It implements the port traits a view of an instance calls:
/// [`Attached`], [`Encoded`], [`Clock`], [`Wakeable`], [`SignalReader`],
/// [`SignalWriter`], [`EventSource`], [`EventSink`], [`Caller`] and
/// [`StreamCaller`]. It does not implement [`Handler`], [`EventRaiseAt`],
/// [`StreamHandler`], [`FixedReader`], [`ScannableSignals`],
/// [`CoherentSignals`] or [`SignalWake`], which `&mut P` implements for a
/// port that does.
///
/// Every method forwards to the port unchanged, with one exception:
/// [`EventSource::next`] returns [`ReadError::Borrowed`] and takes nothing,
/// because every occurrence of an instance's event arrives on the event
/// stream of the face that owns the port, which routes it by interface
/// number. [`Caller::expire_at`] is forwarded.
///
/// [`SignalWriter::commit`] and [`SignalWriter::commit_interface`] are
/// forwarded too, to the one port the views share. A generated view of a
/// nested instance commits through `commit_interface` with the instance's
/// interface number, so a runtime that overrides it publishes only the
/// changes staged under that instance. A face that holds the port commits
/// through `commit`, which publishes every value staged through the face and
/// through each of its views.
///
/// The view keeps a copy of the port's [`CatalogRef`], read when it is built,
/// because [`Attached::catalog`] returns a reference that cannot outlive a
/// borrow of the cell.
pub struct Borrowed<'a, P> {
    cell: &'a core::cell::RefCell<P>,
    catalog: CatalogRef,
}

impl<'a, P: Attached> Borrowed<'a, P> {
    /// A view of the port in `cell`.
    ///
    /// # Panics
    ///
    /// When `cell` is mutably borrowed, because the view reads the port's
    /// catalog.
    pub fn new(cell: &'a core::cell::RefCell<P>) -> Self {
        let catalog = *cell.borrow().catalog();
        Self { cell, catalog }
    }
}

impl<P: Attached> Attached for Borrowed<'_, P> {
    fn catalog(&self) -> &CatalogRef {
        &self.catalog
    }
}

impl<P: Encoded> Encoded for Borrowed<'_, P> {
    type Encoding = P::Encoding;
}

impl<P: Clock> Clock for Borrowed<'_, P> {
    fn now(&self) -> Timestamp {
        self.cell.borrow().now()
    }
}

impl<P: Wakeable> Wakeable for Borrowed<'_, P> {
    fn wake_on(&self, what: Interest, waker: &Waker) {
        self.cell.borrow().wake_on(what, waker);
    }
}

impl<P: SignalReader> SignalReader for Borrowed<'_, P> {
    fn check_with(&self, iface: InterfaceNo, ord: Ordinal, check: Check) {
        self.cell.borrow().check_with(iface, ord, check);
    }
    fn tolerance(&self, iface: InterfaceNo, ordinal: Ordinal) -> Tolerance {
        self.cell.borrow().tolerance(iface, ordinal)
    }
    fn read(
        &self,
        iface: InterfaceNo,
        ord: Ordinal,
        out: &mut [u8],
    ) -> Result<RawSample, ReadError> {
        self.cell.borrow().read(iface, ord, out)
    }
}

impl<P: SignalWriter> SignalWriter for Borrowed<'_, P> {
    fn set(&mut self, iface: InterfaceNo, ord: Ordinal, bytes: &[u8]) -> Result<(), WriteError> {
        self.cell.borrow_mut().set(iface, ord, bytes)
    }
    fn invalidate(&mut self, iface: InterfaceNo, ord: Ordinal) -> Result<(), WriteError> {
        self.cell.borrow_mut().invalidate(iface, ord)
    }
    fn touch(&mut self, iface: InterfaceNo, ord: Ordinal) -> Result<(), WriteError> {
        self.cell.borrow_mut().touch(iface, ord)
    }
    fn commit(&mut self) {
        self.cell.borrow_mut().commit();
    }
    fn commit_interface(&mut self, iface: InterfaceNo) {
        self.cell.borrow_mut().commit_interface(iface);
    }
}

impl<P: EventSource> EventSource for Borrowed<'_, P> {
    fn subscribe(&mut self, iface: InterfaceNo, ords: &[Ordinal]) -> Result<(), SubscribeError> {
        self.cell.borrow_mut().subscribe(iface, ords)
    }
    fn unsubscribe(&mut self, iface: InterfaceNo, ords: &[Ordinal]) {
        self.cell.borrow_mut().unsubscribe(iface, ords);
    }
    fn next(&mut self, _out: &mut [u8]) -> Result<Option<RawOccurrence>, ReadError> {
        Err(ReadError::Borrowed)
    }
}

impl<P: EventSink> EventSink for Borrowed<'_, P> {
    fn raise(
        &mut self,
        iface: InterfaceNo,
        ord: Ordinal,
        bytes: &[u8],
        trace: Option<TraceContext>,
    ) -> Result<(), RaiseError> {
        self.cell.borrow_mut().raise(iface, ord, bytes, trace)
    }
}

impl<P: Caller> Caller for Borrowed<'_, P> {
    fn command(
        &mut self,
        iface: InterfaceNo,
        ord: Ordinal,
        args: &[u8],
        trace: Option<TraceContext>,
    ) -> Result<Correlation, SendError> {
        self.cell.borrow_mut().command(iface, ord, args, trace)
    }
    fn query(
        &mut self,
        iface: InterfaceNo,
        ord: Ordinal,
        args: &[u8],
        trace: Option<TraceContext>,
    ) -> Result<Correlation, SendError> {
        self.cell.borrow_mut().query(iface, ord, args, trace)
    }
    fn ack(&mut self, c: Correlation) -> Option<Result<(), CallError>> {
        self.cell.borrow_mut().ack(c)
    }
    fn reply(
        &mut self,
        c: Correlation,
        out: &mut [u8],
    ) -> Result<Option<Result<usize, CallError>>, ReadError> {
        self.cell.borrow_mut().reply(c, out)
    }
    fn forget(&mut self, c: Correlation) {
        self.cell.borrow_mut().forget(c);
    }
    fn expire_at(&mut self, c: Correlation, deadline: Timestamp) {
        self.cell.borrow_mut().expire_at(c, deadline);
    }
}

impl<P: StreamCaller> StreamCaller for Borrowed<'_, P> {
    fn pull(&mut self, c: Correlation, s: StreamNo, out: &mut [u8]) -> Result<Pull, ReadError> {
        self.cell.borrow_mut().pull(c, s, out)
    }
    fn push(&mut self, c: Correlation, s: StreamNo, chunk: &[u8]) -> Result<usize, PushError> {
        self.cell.borrow_mut().push(c, s, chunk)
    }
    fn end(&mut self, c: Correlation, s: StreamNo) -> Result<(), PushError> {
        self.cell.borrow_mut().end(c, s)
    }
    fn abort(&mut self, c: Correlation, s: StreamNo, e: CallError) -> Result<(), PushError> {
        self.cell.borrow_mut().abort(c, s, e)
    }
}

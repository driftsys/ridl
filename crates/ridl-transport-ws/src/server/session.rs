//! The sans-IO session core: decoded frames and backend samples in, frames
//! to send out. It does no IO, so the session rules are tested without a
//! socket; `serve` is the IO around it.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use ridl_rt::contract::{default_ceiling, CatalogRef, InterfaceNo, Kind, Ordinal, FIXED_CEILING};
use ridl_rt::encoding::Encoding;
use ridl_rt::error::{CallError, Contract, Transport};
use ridl_rt::port::{
    Attached, Caller, Changed, Clock, Correlation, Encoded, EventSource, Pull, RawSample,
    ReadError, SendError, SignalReader, StreamNo, SubscribeError, Watermark, REPLY_STREAM,
};
use ridl_rt::sample::{Envelope, Provenance, Timestamp};

use super::calls::{Calls, InFlight, ReplyStream, Seen};
use super::config::Record;
use super::upload::{DrainEnd, Receive, Upload, UploadState};
use super::{Backend, Config, Note};
use crate::frame::{
    self, AnswerOutcome, Attach, AttachOutcome, DecodeError, Frame, ProtocolViolation,
    PublishState, Reason, ResponseOutcome, StreamOutcome, Target, BLOCK_BYTES, FRAME_VERSION,
    FRAME_VERSION_3, INITIAL_CREDIT,
};
use crate::ws::CloseCode;

/// What the caller does after a message or a tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    /// Send what is in `out` and go on.
    Continue,
    /// Send what is in `out`, then close with this code.
    Close(u16),
}

/// Parses the first selected-session message with the same protocol
/// dispositions as a session whose backend is already known.
pub(super) fn first_attach<'a>(
    msg: &'a [u8],
    version: u32,
    config: &Config,
) -> Result<Attach<'a>, Step> {
    let note = match frame::decode(msg) {
        Ok(Frame::Attach(attach)) => return Ok(attach),
        Err(DecodeError::Violation(v)) => Note::Violation(v),
        Ok(Frame::Chunk { .. } | Frame::StreamEnd { .. } | Frame::StreamCredit { .. })
            if version < FRAME_VERSION_3 =>
        {
            Note::Violation(ProtocolViolation::UnknownCode)
        }
        _ => Note::MessageBeforeAttach,
    };
    if let Some(record) = config.record() {
        record(&note);
    }
    Err(Step::Close(CloseCode::PROTOCOL.0))
}

/// A signal channel: `(interface, ordinal)`.
type Key = (InterfaceNo, Ordinal);

/// The session's state of one signal channel. It outlives the subscription:
/// the session `seq` of a channel never restarts (frame specification §7).
#[derive(Default)]
struct SignalChannel {
    /// Whether the client is subscribed.
    subscribed: bool,
    /// The last session `seq` assigned on this channel; 0 before the first
    /// `Live` or `InvalidDeclared` publication.
    counter: u64,
    /// The sample last sent on this channel, which a later sample is
    /// compared against. `None` before the first `publish`.
    last: Option<Sent>,
    /// The size last recorded as too large, so that a value that stays too
    /// large is recorded once per size, not once per tick.
    too_large: Option<usize>,
}

/// What a `publish` carried, as the backend gave it. A polling tick sends a
/// sample that differs from it in any field, and a `read` reuses the session
/// `seq` only for a sample equal to it in every field: a replaced writer may
/// repeat a backend `seq`, so the `seq` alone does not identify a sample.
struct Sent {
    seq: u64,
    provenance: Provenance,
    stamp: Timestamp,
    bytes: Vec<u8>,
}

impl SignalChannel {
    /// Whether `sample`, with `bytes` as its value, equals the sample last
    /// sent in every field.
    fn unchanged(&self, sample: &RawSample, bytes: &[u8]) -> bool {
        self.last.as_ref().is_some_and(|last| {
            last.seq == sample.envelope.seq
                && last.provenance == sample.provenance
                && last.stamp == sample.envelope.stamp
                && last.bytes == bytes
        })
    }
}

/// The size of the read buffer before any value needs a larger one.
const FIRST_BUFFER: usize = 1024;
/// The number of `Changed` entries a scan starts with.
const FIRST_SCAN: usize = 16;
/// The most occurrences one tick reads from the backend, the ones it drops
/// included, so that a provider that raises continuously cannot keep a tick
/// from returning. The rest wait for the next tick.
const OCCURRENCES_PER_TICK: usize = 64;
/// The most chunks one tick pulls from one reply stream, so that a client
/// that grants a large credit and a provider that pushes continuously cannot
/// keep a tick from returning. The rest wait for the next tick.
const CHUNKS_PER_TICK: u32 = 64;

/// One session over one backend.
pub(crate) struct Session<B: Backend> {
    backend: B,
    /// The catalog the backend serves, read once.
    catalog: CatalogRef,
    /// The encoding tag of the backend's ports, or `None` when the table of
    /// `frame::encoding_tag` has no row for it.
    encoding: Option<u8>,
    /// The largest payload one `publish` may carry under the message limit.
    payload_cap: usize,
    /// The same for one `occurrence`.
    occurrence_cap: usize,
    /// The same for one `response` under `reply`.
    reply_cap: usize,
    /// The same for one `chunk`.
    chunk_cap: usize,
    /// The size of one `block` message with a full block, 4,130 bytes: a
    /// message limit below it cannot carry a `block`.
    block_message: usize,
    /// The message limit, which also bounds the occurrence bytes one tick
    /// sends.
    message_limit: usize,
    /// The most bytes the kept responses may hold before the session closes
    /// with 1008.
    max_retained_bytes: usize,
    call_abandon_after: Duration,
    record: Option<Record>,
    /// The frame version of the subprotocol the opening handshake selected:
    /// `FRAME_VERSION_3` for `ridl-ws-v3`, `FRAME_VERSION` for `ridl-ws-v2`,
    /// 1 for `ridl-ws-v1`.
    frame_version: u32,
    /// Whether an `attach` has been accepted.
    attached: bool,
    /// The close code once a message or a tick returned [`Step::Close`]:
    /// from then on nothing is sent and every call returns that close.
    closed: Option<u16>,
    signals: BTreeMap<Key, SignalChannel>,
    /// One mark per interface with a subscribed signal, in scanning mode.
    marks: Vec<Watermark>,
    /// The scan buffer, in scanning mode.
    changes: Vec<Changed>,
    /// The last session `seq` assigned on each event channel; the entry
    /// outlives the subscription, as a signal channel's does.
    events: BTreeMap<Key, u64>,
    calls: Calls,
    /// The counter of the responses sent, from 1.
    response_seq: u64,
    /// The buffer every backend read copies into.
    buf: Vec<u8>,
}

impl<B: Backend> Session<B> {
    /// A session over `backend`, open to an `attach`.
    pub(crate) fn new(mut backend: B, config: &Config) -> Self {
        let catalog = *backend.ports().catalog();
        let encoding = frame::encoding_tag(<B::Ports as Encoded>::Encoding::NAME);
        // The header of each frame that carries a payload: what the message
        // limit leaves for the payload is the limit minus this.
        let target = signal_target((InterfaceNo(1), Ordinal(1)));
        let envelope = Envelope {
            stamp: Timestamp(0),
            seq: 0,
        };
        let empty_publish = Frame::Publish {
            target,
            envelope,
            state: PublishState::Live(&[]),
        };
        let empty_occurrence = Frame::Occurrence {
            target,
            envelope,
            payload: &[],
        };
        let empty_reply = Frame::Response {
            target,
            envelope,
            correlation: 0,
            outcome: ResponseOutcome::Reply(&[]),
        };
        let empty_chunk = Frame::Chunk {
            target,
            envelope,
            correlation: 0,
            stream: 0,
            payload: &[],
        };
        let limit = config.max_message_bytes();
        Session {
            backend,
            catalog,
            encoding,
            payload_cap: limit - empty_publish.encoded_len(),
            occurrence_cap: limit - empty_occurrence.encoded_len(),
            reply_cap: limit - empty_reply.encoded_len(),
            chunk_cap: limit - empty_chunk.encoded_len(),
            block_message: super::block_message(),
            message_limit: limit,
            max_retained_bytes: config.max_retained_bytes(),
            call_abandon_after: config.call_abandon_after,
            record: config.record(),
            frame_version: FRAME_VERSION,
            attached: false,
            closed: None,
            signals: BTreeMap::new(),
            marks: Vec::new(),
            changes: vec![
                Changed {
                    iface: InterfaceNo(0),
                    ord: Ordinal(0),
                    seq: 0,
                };
                FIRST_SCAN
            ],
            events: BTreeMap::new(),
            calls: Calls::default(),
            response_seq: 0,
            buf: vec![0; FIRST_BUFFER],
        }
    }

    pub(super) fn attached(&self) -> bool {
        self.attached
    }

    /// Records the frame version of the subprotocol the handshake selected.
    /// A new session assumes `FRAME_VERSION`.
    pub(crate) fn upgraded(&mut self, frame_version: u32) {
        self.frame_version = frame_version;
    }

    /// Handles one message from the client. Each entry pushed to `out` is one
    /// encoded frame. `now` is the wall time of the message, which the abandon
    /// bound of a call it carries is measured from. After a [`Step::Close`],
    /// every call returns that close and pushes nothing.
    pub(crate) fn on_message(&mut self, msg: &[u8], now: Instant, out: &mut Vec<Vec<u8>>) -> Step {
        if let Some(code) = self.closed {
            return Step::Close(code);
        }
        let step = self.handle(msg, now, out);
        self.keep_closed(step)
    }

    /// Polls the backend once and pushes what changed to `out`. `now` is the
    /// wall time of the tick, which a call's abandon bound is measured
    /// against. See [`Session::on_message`] for the rule after a close.
    pub(crate) fn tick(&mut self, now: Instant, out: &mut Vec<Vec<u8>>) -> Step {
        if let Some(code) = self.closed {
            return Step::Close(code);
        }
        let step = self.poll(now, out);
        self.keep_closed(step)
    }

    /// Ends the session: every backend call in flight is forgotten, then the
    /// [`Backend`] value is dropped with the session, and the backend's
    /// subscriptions end with it (the rule on [`Backend`]).
    pub(crate) fn close(mut self) {
        for c in self.calls.drain() {
            self.backend.ports().forget(c);
        }
    }

    /// Records a close, so that later calls return it.
    fn keep_closed(&mut self, step: Step) -> Step {
        if let Step::Close(code) = step {
            self.closed = Some(code);
        }
        step
    }

    fn handle(&mut self, msg: &[u8], now: Instant, out: &mut Vec<Vec<u8>>) -> Step {
        let frame = match frame::decode(msg) {
            Ok(frame) => frame,
            Err(DecodeError::Violation(v)) => {
                self.note(Note::Violation(v));
                return Step::Close(CloseCode::PROTOCOL.0);
            }
            // A frame the codec drops is still a message before the
            // `attach` (frame specification §11.1 item 4).
            Err(DecodeError::Discard(_)) if !self.attached => {
                self.note(Note::MessageBeforeAttach);
                return Step::Close(CloseCode::PROTOCOL.0);
            }
            // Only a `publish` or a `response` decodes to a discard, and
            // the server receives neither form: the client has the roles
            // wrong whether or not the frame has bytes after its header.
            Err(DecodeError::Discard(_)) => {
                self.note(Note::UnexpectedDirection);
                return Step::Close(CloseCode::PROTOCOL.0);
            }
        };
        // The stream forms are a code outside the table below frame version
        // 3, before the `attach` as after it.
        let stream_form = matches!(
            frame,
            Frame::Chunk { .. } | Frame::StreamEnd { .. } | Frame::StreamCredit { .. }
        );
        if stream_form && self.frame_version < FRAME_VERSION_3 {
            self.note(Note::Violation(ProtocolViolation::UnknownCode));
            return Step::Close(CloseCode::PROTOCOL.0);
        }
        if !self.attached {
            return match frame {
                Frame::Attach(attach) => self.attach(attach, out),
                _ => {
                    self.note(Note::MessageBeforeAttach);
                    Step::Close(CloseCode::PROTOCOL.0)
                }
            };
        }
        if let Frame::Chunk {
            target,
            correlation,
            ..
        }
        | Frame::StreamEnd {
            target,
            correlation,
            ..
        }
        | Frame::StreamCredit {
            target,
            correlation,
            ..
        } = frame
        {
            if self
                .calls
                .by_seq(correlation)
                .is_some_and(|call| call.target != target)
            {
                self.note(Note::UnknownInteraction { target });
                return Step::Continue;
            }
        }
        match frame {
            Frame::Attach(_) => {
                self.note(Note::SecondAttach);
                Step::Close(CloseCode::PROTOCOL.0)
            }
            Frame::Attached(_)
            | Frame::Answer { .. }
            | Frame::Publish { .. }
            | Frame::Occurrence { .. }
            | Frame::Response { .. }
            | Frame::Block { .. } => {
                self.note(Note::UnexpectedDirection);
                Step::Close(CloseCode::PROTOCOL.0)
            }
            Frame::Chunk { stream: 0, .. } => {
                self.note(Note::UnexpectedDirection);
                Step::Close(CloseCode::PROTOCOL.0)
            }
            Frame::Chunk {
                envelope,
                correlation,
                stream,
                payload,
                ..
            } => self.receive_chunk(correlation, stream, envelope.seq, payload, now, out),
            Frame::StreamEnd {
                envelope,
                correlation,
                stream,
                outcome,
                ..
            } => self.stop_stream(correlation, stream, envelope, outcome, now, out),
            Frame::StreamCredit {
                correlation,
                stream,
                credit,
                ..
            } => {
                self.grant(correlation, stream, credit, now);
                Step::Continue
            }
            Frame::Subscribe(target) => self.subscribe(target, out),
            Frame::Unsubscribe(target) => self.unsubscribe(target),
            Frame::Read(target) => self.read(target, out),
            Frame::Request {
                target,
                envelope,
                payload,
            } => self.request(target, envelope, payload, now, out),
        }
    }

    /// One pass over the backend: the signals, then the waiting occurrences,
    /// then the outcomes of the calls in flight.
    fn poll(&mut self, now: Instant, out: &mut Vec<Vec<u8>>) -> Step {
        if !self.attached {
            return Step::Continue;
        }
        let step = self.poll_signals(out);
        if step != Step::Continue {
            return step;
        }
        let step = self.drain_occurrences(out);
        if step != Step::Continue {
            return step;
        }
        self.poll_calls(now, out)
    }

    /// One pass over the signals. In scanning mode each `Changed` entry of a
    /// subscribed signal is sent, because the backend states that the
    /// channel changed and the mark set at subscribe excludes earlier
    /// commits. In polling mode every subscribed signal is read and sent
    /// when it differs in any field from the sample last sent.
    fn poll_signals(&mut self, out: &mut Vec<Vec<u8>>) -> Step {
        let scanning = self.backend.scannable().is_some();
        let changed = if scanning {
            self.scan_changes()
        } else {
            self.signals
                .iter()
                .filter(|(_, ch)| ch.subscribed)
                .map(|(key, _)| *key)
                .collect()
        };
        for key in changed {
            let target = signal_target(key);
            match self.fetch_signal(key) {
                Fetch::Sample(sample) => {
                    let ch = self.signals.entry(key).or_default();
                    ch.too_large = None;
                    if scanning || !ch.unchanged(&sample, &self.buf[..sample.len]) {
                        self.publish_signal(target, sample, scanning, out);
                    }
                }
                Fetch::TooLarge(needed) => {
                    let ch = self.signals.entry(key).or_default();
                    if ch.too_large != Some(needed) {
                        ch.too_large = Some(needed);
                        self.note(Note::ValueTooLarge { target, needed });
                    }
                }
                // The signal was readable when it was subscribed; a backend
                // that no longer serves it has nothing to publish.
                Fetch::Contract(_) => {}
                Fetch::Gone => return Step::Close(CloseCode::GOING_AWAY.0),
            }
        }
        Step::Continue
    }

    /// Sends the waiting occurrences, each with the backend's stamp and the
    /// next session `seq` of its channel, up to a budget: at most
    /// [`OCCURRENCES_PER_TICK`] of them, and no more once the bytes sent in
    /// this tick reach the message limit. What is left waits for the next
    /// tick, so a provider that raises continuously cannot keep the tick
    /// from returning. The trace context is dropped: the frame does not
    /// carry one. An occurrence that does not fit one message, or is longer
    /// than its member's limit, is read and dropped, and recorded, because
    /// `next` does not consume what it cannot copy: left in the queue, it
    /// would block every occurrence behind it.
    fn drain_occurrences(&mut self, out: &mut Vec<Vec<u8>>) -> Step {
        let mut taken = 0;
        let mut bytes = 0;
        while taken < OCCURRENCES_PER_TICK && bytes < self.message_limit {
            let cap = self.occurrence_cap;
            let read = self.backend.ports().next(room(&mut self.buf, cap));
            let (occurrence, fits) = match read {
                Ok(Some(occurrence)) => (occurrence, true),
                Ok(None) => return Step::Continue,
                Err(ReadError::Short { needed }) if needed <= cap => {
                    self.buf.resize(needed, 0);
                    continue;
                }
                // Too large to send: read into a buffer of its own, which is
                // dropped with it, so the session's buffer never grows past
                // the cap.
                Err(ReadError::Short { needed }) => {
                    let mut scratch = vec![0; needed];
                    match self.backend.ports().next(&mut scratch) {
                        Ok(Some(occurrence)) => (occurrence, false),
                        Ok(None) => return Step::Continue,
                        Err(_) => return Step::Close(CloseCode::GOING_AWAY.0),
                    }
                }
                Err(_) => return Step::Close(CloseCode::GOING_AWAY.0),
            };
            let target = Target {
                kind: Kind::Event,
                iface: occurrence.iface,
                ord: occurrence.ord,
            };
            // The occurrence's identity is known only once it is read, so
            // its member's limit is applied after the read.
            let fits = fits && occurrence.len <= self.limit(target);
            // The channel's `seq` advances for a dropped occurrence too, so
            // that the client sees the gap and records a loss (frame
            // specification §5.2) rather than nothing.
            let counter = self.events.entry((target.iface, target.ord)).or_default();
            *counter += 1;
            taken += 1;
            if !fits {
                self.note(Note::ValueTooLarge {
                    target,
                    needed: occurrence.len,
                });
                continue;
            }
            push(
                out,
                &Frame::Occurrence {
                    target,
                    envelope: Envelope {
                        stamp: occurrence.envelope.stamp,
                        seq: *counter,
                    },
                    payload: &self.buf[..occurrence.len],
                },
            );
            bytes += out.last().map_or(0, Vec::len);
        }
        Step::Continue
    }

    /// Drains parameter streams, then reads each pending call outcome. An
    /// accepted command remains in flight until all its uploads ended or
    /// stopped. A refusing response covers the whole call. Open uploads are
    /// abandoned from their last receive or backend progress. A reply stream
    /// uses its last sent chunk or received credit. A duplex call is abandoned
    /// only when neither direction has progressed within the bound. A pending
    /// plain reply uses its upload end when present, or its request otherwise.
    /// Kept responses expire first.
    fn poll_calls(&mut self, now: Instant, out: &mut Vec<Vec<u8>>) -> Step {
        let clock = self.backend.ports().now();
        self.calls.expire(clock);
        for mut call in self.calls.in_flight() {
            let mut upload_out = Vec::new();
            let step = self.drain_uploads(&mut call, now, &mut upload_out);
            if step != Step::Continue {
                out.extend(upload_out);
                return step;
            }
            if call.stream.is_none()
                && call.uploads.iter().any(|u| {
                    u.state == UploadState::Open
                        && now.duration_since(u.last_activity) >= self.call_abandon_after
                })
            {
                out.extend(upload_out);
                self.note(Note::CallAbandoned { seq: call.seq });
                self.interrupt_uploads(&mut call, out);
                self.forget(call.correlation);
                continue;
            }
            self.calls.save(call.clone());
            if call.settled {
                out.extend(upload_out);
                self.finish_uploads(call);
                continue;
            }
            if let Some(stream) = call.stream.clone() {
                out.extend(upload_out);
                let step = self.poll_stream(call, stream, now, out);
                if step != Step::Continue {
                    return step;
                }
                continue;
            }
            let outcome = match call.target.kind {
                Kind::Command => self
                    .backend
                    .ports()
                    .ack(call.correlation)
                    .map(Outcome::from),
                _ => loop {
                    let cap = self.reply_cap.min(self.limit(call.target));
                    let ports = self.backend.ports();
                    match ports.reply(call.correlation, room(&mut self.buf, cap)) {
                        Ok(known) => break known.map(Outcome::from),
                        Err(ReadError::Short { needed }) if needed <= cap => {
                            self.buf.resize(needed, 0);
                        }
                        Err(ReadError::Short { needed }) => {
                            self.note(Note::ValueTooLarge {
                                target: call.target,
                                needed,
                            });
                            break Some(Outcome::Corrupt);
                        }
                        Err(_) => return Step::Close(CloseCode::GOING_AWAY.0),
                    }
                },
            };
            let Some(outcome) = outcome else {
                out.extend(upload_out);
                if !call.uploads.iter().any(|u| u.state == UploadState::Open)
                    && now.duration_since(call.sent) >= self.call_abandon_after
                {
                    self.note(Note::CallAbandoned { seq: call.seq });
                    self.forget(call.correlation);
                }
                continue;
            };
            // A refusing response covers the whole call, including its uploads.
            // Do not send upload ends discovered in this same polling pass.
            if !matches!(
                outcome,
                Outcome::Contract(_) | Outcome::Corrupt | Outcome::Busy
            ) {
                out.extend(upload_out);
            }
            // The reply is copied out of the session's buffer, which the
            // response's stamp read borrows the backend for.
            let reply;
            let response = match outcome {
                Outcome::Absent => None,
                Outcome::Accepted => Some(ResponseOutcome::Accepted),
                Outcome::Reply(len) => {
                    reply = self.buf[..len].to_vec();
                    Some(ResponseOutcome::Reply(&reply))
                }
                Outcome::Contract(c) => Some(ResponseOutcome::Contract(c)),
                Outcome::Corrupt => Some(ResponseOutcome::Corrupt),
                Outcome::Busy => Some(ResponseOutcome::Busy),
            };
            let step = match response {
                Some(response) => self.respond(
                    call.target,
                    call.seq,
                    response,
                    call.stamp,
                    call.receipt,
                    out,
                ),
                None => Step::Continue,
            };
            if matches!(outcome, Outcome::Accepted) && !call.uploads.is_empty() {
                call.settled = true;
                self.finish_uploads(call);
            } else {
                if !matches!(
                    outcome,
                    Outcome::Contract(_) | Outcome::Corrupt | Outcome::Busy
                ) {
                    self.interrupt_uploads(&mut call, out);
                }
                self.forget(call.correlation);
            }
            if step != Step::Continue {
                return step;
            }
        }
        Step::Continue
    }

    /// Forgets a call on the backend and in the session.
    fn forget(&mut self, correlation: Correlation) {
        self.backend.ports().forget(correlation);
        self.calls.remove(correlation);
    }

    fn note(&self, note: Note) {
        if let Some(record) = &self.record {
            record(&note);
        }
    }

    /// Checks an `attach` in the order of its refusal reasons, so that one
    /// reason is given: frame version, unit name, hash, encoding. The frame
    /// version is refused when the `attach` names another one than the
    /// handshake selected: the provider serves frame versions 2 and 3, so
    /// every `attach` on a `ridl-ws-v1` connection is refused.
    fn attach(&mut self, attach: Attach<'_>, out: &mut Vec<Vec<u8>>) -> Step {
        let refusal =
            if attach.frame_version() != self.frame_version || self.frame_version < FRAME_VERSION {
                Some(Reason::FrameVersionUnsupported)
            } else if attach.name() != self.catalog.name {
                Some(Reason::UnknownCatalog)
            } else if !self
                .backend
                .members()
                .map_or(*attach.hash() == self.catalog.hash, |t| {
                    t.accepts(attach.hash())
                })
            {
                Some(Reason::CatalogMismatch)
            } else if Some(attach.encoding()) != self.encoding {
                Some(Reason::EncodingUnsupported)
            } else {
                None
            };
        match refusal {
            Some(reason) => {
                push(out, &Frame::Attached(AttachOutcome::Refused(reason)));
                Step::Close(CloseCode::NORMAL.0)
            }
            None => {
                push(out, &Frame::Attached(AttachOutcome::Accepted));
                self.attached = true;
                Step::Continue
            }
        }
    }

    /// Sends one `answer`. A `contract(InvalidValue)` whose rule the frame
    /// cannot carry is sent as `contract(ContractBroken)` and recorded: the
    /// `answer` form has no `corrupt` outcome.
    fn answer(&self, target: Target, outcome: AnswerOutcome, out: &mut Vec<Vec<u8>>) {
        let outcome = match outcome {
            AnswerOutcome::Contract(c) if !carried(c, self.frame_version) => {
                self.note(Note::RuleNotCarried { target });
                AnswerOutcome::Contract(Contract::ContractBroken)
            }
            outcome => outcome,
        };
        push(out, &Frame::Answer { target, outcome });
    }

    /// Whether the frame's identity is in the member table under its kind.
    /// With no table, every identity is known and only the form check applies.
    fn known(&self, target: Target) -> bool {
        self.backend.members().is_none_or(|table| {
            table
                .member(target.iface, target.ord)
                .is_some_and(|(kind, _)| kind == target.kind)
        })
    }

    fn subscribe(&mut self, target: Target, out: &mut Vec<Vec<u8>>) -> Step {
        if !self.known(target) {
            self.note(Note::UnknownInteraction { target });
            self.answer(
                target,
                AnswerOutcome::Contract(Contract::UnknownInteraction),
                out,
            );
            return Step::Continue;
        }
        match target.kind {
            Kind::Signal => self.subscribe_signal(target, out),
            Kind::Event => self.subscribe_event(target, out),
            _ => {
                self.answer(
                    target,
                    AnswerOutcome::Contract(Contract::UnknownInteraction),
                    out,
                );
                Step::Continue
            }
        }
    }

    /// Subscribes the event on the backend before the `answer` is sent;
    /// nothing is drained until the next tick, so no occurrence reaches the
    /// client before its `answer`.
    fn subscribe_event(&mut self, target: Target, out: &mut Vec<Vec<u8>>) -> Step {
        match self.backend.ports().subscribe(target.iface, &[target.ord]) {
            Ok(()) => self.answer(target, AnswerOutcome::Accepted, out),
            Err(SubscribeError::Contract(c)) => {
                self.answer(target, AnswerOutcome::Contract(c), out)
            }
            Err(_) => return Step::Close(CloseCode::GOING_AWAY.0),
        }
        Step::Continue
    }

    fn subscribe_signal(&mut self, target: Target, out: &mut Vec<Vec<u8>>) -> Step {
        let key = (target.iface, target.ord);
        if self.signals.get(&key).is_some_and(|ch| ch.subscribed) {
            self.answer(target, AnswerOutcome::Accepted, out);
            return Step::Continue;
        }
        // The mark is set before the read, so a commit between the two is
        // scanned on the next tick rather than lost.
        let marked = self.mark(target.iface);
        match self.fetch_signal(key) {
            Fetch::Contract(c) => {
                if marked {
                    self.marks.retain(|m| m.iface != target.iface);
                }
                self.answer(target, AnswerOutcome::Contract(c), out);
            }
            Fetch::Gone => return Step::Close(CloseCode::GOING_AWAY.0),
            Fetch::Sample(sample) => {
                self.signals.entry(key).or_default().subscribed = true;
                self.answer(target, AnswerOutcome::Accepted, out);
                self.publish_signal(target, sample, false, out);
            }
            Fetch::TooLarge(needed) => {
                let ch = self.signals.entry(key).or_default();
                ch.subscribed = true;
                ch.too_large = Some(needed);
                self.answer(target, AnswerOutcome::Accepted, out);
                self.note(Note::ValueTooLarge { target, needed });
            }
        }
        Step::Continue
    }

    /// Adds the interface's watermark in scanning mode, at its current
    /// generation, when it has none. Returns whether one was added.
    fn mark(&mut self, iface: InterfaceNo) -> bool {
        let Some(scannable) = self.backend.scannable() else {
            return false;
        };
        if self.marks.iter().any(|m| m.iface == iface) {
            return false;
        }
        let generation = scannable.generation(iface);
        self.marks.push(Watermark { iface, generation });
        true
    }

    fn unsubscribe(&mut self, target: Target) -> Step {
        if !self.known(target) {
            self.note(Note::UnknownInteraction { target });
            return Step::Continue;
        }
        match target.kind {
            Kind::Signal => {
                let key = (target.iface, target.ord);
                if let Some(ch) = self.signals.get_mut(&key) {
                    ch.subscribed = false;
                }
                let iface_still_subscribed = self
                    .signals
                    .iter()
                    .any(|((iface, _), ch)| *iface == target.iface && ch.subscribed);
                if !iface_still_subscribed {
                    self.marks.retain(|m| m.iface != target.iface);
                }
            }
            Kind::Event => self
                .backend
                .ports()
                .unsubscribe(target.iface, &[target.ord]),
            _ => self.note(Note::KindNotAdmitted { target }),
        }
        Step::Continue
    }

    fn read(&mut self, target: Target, out: &mut Vec<Vec<u8>>) -> Step {
        if !self.known(target) {
            self.note(Note::UnknownInteraction { target });
            self.answer(
                target,
                AnswerOutcome::Contract(Contract::UnknownInteraction),
                out,
            );
            return Step::Continue;
        }
        match target.kind {
            Kind::Signal => match self.fetch_signal((target.iface, target.ord)) {
                Fetch::Sample(sample) => self.publish_signal(target, sample, false, out),
                // A value that is not sent is answered as a `fixed` that is
                // not sent is (`read_fixed`), so that the read ends instead
                // of waiting until the session ends.
                Fetch::TooLarge(needed) => {
                    self.note(Note::ValueTooLarge { target, needed });
                    self.answer(
                        target,
                        AnswerOutcome::Contract(Contract::UnknownInteraction),
                        out,
                    );
                }
                Fetch::Contract(c) => self.answer(target, AnswerOutcome::Contract(c), out),
                Fetch::Gone => return Step::Close(CloseCode::GOING_AWAY.0),
            },
            Kind::Fixed => return self.read_fixed(target, out),
            _ => self.answer(
                target,
                AnswerOutcome::Contract(Contract::UnknownInteraction),
                out,
            ),
        }
        Step::Continue
    }

    /// Answers a `read` of a `fixed` with its value under one envelope:
    /// `Live`, `seq` 0 and the backend's clock as the stamp. A value that
    /// one `publish` carries under the message limit, `max_message_bytes`
    /// minus the 27-byte `publish` header (16,137 bytes at the default
    /// limit), is sent in one `publish`; a larger one is sent in `block`
    /// frames of 4,096 bytes, one after the other with no frame between
    /// them (frame specification §11.1, binding version 2).
    ///
    /// The value is read up to the member's limit, at most the default
    /// ceiling of a `fixed`, 65,280 bytes, whatever limit the member table
    /// gives, so that the buffer never grows past it. When the message limit
    /// is below one block message, 4,130 bytes, no `block` can be sent, and
    /// the value is read only up to what one `publish` carries. A value
    /// above that cap is not sent: the read is answered
    /// `contract(UnknownInteraction)`, as a `fixed` with no value is, and
    /// recorded. A `read` of a signal above its limit is answered the same
    /// way.
    fn read_fixed(&mut self, target: Target, out: &mut Vec<Vec<u8>>) -> Step {
        let cap = if self.message_limit >= self.block_message {
            self.limit(target).min(FIXED_CEILING)
        } else {
            self.payload_cap.min(self.limit(target))
        };
        let len = loop {
            match self
                .backend
                .read_fixed(target.iface, target.ord, room(&mut self.buf, cap))
            {
                Ok(len) => break len,
                Err(ReadError::Short { needed }) => {
                    if needed > cap {
                        self.note(Note::ValueTooLarge { target, needed });
                        self.answer(
                            target,
                            AnswerOutcome::Contract(Contract::UnknownInteraction),
                            out,
                        );
                        return Step::Continue;
                    }
                    self.buf.resize(needed, 0);
                }
                Err(ReadError::Contract(c)) => {
                    self.answer(target, AnswerOutcome::Contract(c), out);
                    return Step::Continue;
                }
                Err(_) => return Step::Close(CloseCode::GOING_AWAY.0),
            }
        };
        let envelope = Envelope {
            stamp: self.backend.ports().now(),
            seq: 0,
        };
        let value = &self.buf[..len];
        if len <= self.payload_cap {
            push(
                out,
                &Frame::Publish {
                    target,
                    envelope,
                    state: PublishState::Live(value),
                },
            );
        } else {
            push_blocks(out, target, envelope, value);
        }
        Step::Continue
    }

    /// Handles one `request`. Its `seq` is placed first (frame specification
    /// §7): a repeat of a call in flight is dropped and recorded, a repeat of
    /// a settled call gets its response again, and a `seq` not above the
    /// highest seen that is neither is dropped and recorded. A new `seq` is
    /// sent to the backend, with no trace context; a send that fails is
    /// answered at once. A member that the member table does not hold under
    /// the request's kind is answered `contract(UnknownInteraction)`. Arguments
    /// longer than the member's limit (see [`Session::limit`]) are answered
    /// `corrupt` without a call to the backend, and no note is recorded; the
    /// response is kept like any other.
    fn request(
        &mut self,
        target: Target,
        envelope: Envelope,
        payload: &[u8],
        now: Instant,
        out: &mut Vec<Vec<u8>>,
    ) -> Step {
        let seq = envelope.seq;
        let stamp = envelope.stamp;
        // Responses whose bound has passed are let go before the `seq` is
        // placed, so that a repeat after the bound is not answered from them.
        let receipt = self.backend.ports().now();
        self.calls.expire(receipt);
        match self.calls.seen(seq) {
            Seen::New => self.calls.accept(seq),
            Seen::Settled(response) => {
                out.push(response);
                return Step::Continue;
            }
            Seen::InFlight | Seen::Older => {
                self.note(Note::DuplicateDropped { seq });
                return Step::Continue;
            }
        }
        if !self.known(target) {
            self.note(Note::UnknownInteraction { target });
            return self.respond(
                target,
                seq,
                ResponseOutcome::Contract(Contract::UnknownInteraction),
                stamp,
                receipt,
                out,
            );
        }
        let streamed = target.kind == Kind::Query
            && self
                .backend
                .members()
                .is_some_and(|t| t.reply_stream(target.iface, target.ord));
        let parameter_streams = self
            .backend
            .members()
            .map_or(0, |t| t.parameter_streams(target.iface, target.ord));
        // A member requiring streams is not served by a session without them.
        if (streamed || parameter_streams > 0) && !self.carries_streams() {
            self.note(Note::UnknownInteraction { target });
            return self.respond(
                target,
                seq,
                ResponseOutcome::Contract(Contract::UnknownInteraction),
                stamp,
                receipt,
                out,
            );
        }
        // Only a command or a query is answered; any other kind falls to the
        // unknown-interaction answer below whatever the length.
        let over_limit = matches!(target.kind, Kind::Command | Kind::Query)
            && payload.len() > self.limit(target);
        if over_limit && streamed {
            return self.refuse_stream(target, seq, StreamOutcome::Corrupt, stamp, receipt, out);
        }
        if over_limit {
            return self.respond(target, seq, ResponseOutcome::Corrupt, stamp, receipt, out);
        }
        let ports = self.backend.ports();
        let sent = match target.kind {
            Kind::Command => ports.command(target.iface, target.ord, payload, None),
            Kind::Query => ports.query(target.iface, target.ord, payload, None),
            _ => {
                return self.respond(
                    target,
                    seq,
                    ResponseOutcome::Contract(Contract::UnknownInteraction),
                    stamp,
                    receipt,
                    out,
                );
            }
        };
        let outcome = match sent {
            Ok(correlation) => {
                self.calls.track(InFlight {
                    correlation,
                    target,
                    seq,
                    sent: now,
                    stamp,
                    receipt,
                    uploads: (1..=parameter_streams)
                        .map(|no| Upload::new(StreamNo(no), now))
                        .collect(),
                    settled: false,
                    stream: streamed.then_some(ReplyStream {
                        seq_out: 0,
                        credit: INITIAL_CREDIT,
                        last_activity: now,
                        held: None,
                    }),
                });
                return Step::Continue;
            }
            // A streamed reply refused before its first chunk is one
            // `stream_end` with that outcome and `seq` 1, never a `response`.
            Err(SendError::Busy) if streamed => {
                return self.refuse_stream(target, seq, StreamOutcome::Busy, stamp, receipt, out);
            }
            Err(SendError::Contract(c)) if streamed => {
                let outcome = StreamOutcome::Contract(c);
                return self.refuse_stream(target, seq, outcome, stamp, receipt, out);
            }
            Err(SendError::TooLarge { .. }) if streamed => {
                return self.refuse_stream(
                    target,
                    seq,
                    StreamOutcome::Corrupt,
                    stamp,
                    receipt,
                    out,
                );
            }
            Err(SendError::Busy) => ResponseOutcome::Busy,
            Err(SendError::Contract(c)) => ResponseOutcome::Contract(c),
            // Arguments larger than the member's capacity are not a
            // well-formed encoding of its type.
            Err(SendError::TooLarge { .. }) => ResponseOutcome::Corrupt,
            Err(_) => return Step::Close(CloseCode::GOING_AWAY.0),
        };
        self.respond(target, seq, outcome, stamp, receipt, out)
    }

    /// Sends one `response`, under the next response `seq` of the session
    /// and the backend's clock as the stamp, and keeps it for a repeat of
    /// the request: until the request's bound has passed, measured from the
    /// earlier of the request's `stamp` and `receipt`, when the member table
    /// gives one (frame specification §7), and as one of the last 64
    /// otherwise. For an upload query with a plain reply, the upload end's
    /// stamp and receipt replace the request's. A `contract(InvalidValue)`
    /// whose rule the frame cannot carry is sent as `corrupt` and recorded.
    /// Returns a close with 1008 when the kept responses then pass
    /// [`Config::max_retained_bytes`]; the response is still sent.
    fn respond(
        &mut self,
        target: Target,
        correlation: u64,
        outcome: ResponseOutcome<'_>,
        stamp: Timestamp,
        receipt: Timestamp,
        out: &mut Vec<Vec<u8>>,
    ) -> Step {
        let outcome = match outcome {
            ResponseOutcome::Contract(c) if !carried(c, self.frame_version) => {
                self.note(Note::RuleNotCarried { target });
                ResponseOutcome::Corrupt
            }
            outcome => outcome,
        };
        self.response_seq += 1;
        let now = self.backend.ports().now();
        push(
            out,
            &Frame::Response {
                target,
                envelope: Envelope {
                    stamp: now,
                    seq: self.response_seq,
                },
                correlation,
                outcome,
            },
        );
        let until = self.retention(target, stamp, receipt);
        let response = out.last().expect("the response was just pushed");
        self.calls.settle(correlation, response, until);
        if self.calls.retained_bytes() > self.max_retained_bytes {
            return Step::Close(CloseCode::POLICY.0);
        }
        Step::Continue
    }

    /// The last instant of the backend's clock at which the response to a
    /// request is kept: `min(stamp, receipt) + max`, with `max` the member's
    /// bound from the member table. `None` when the backend gives no table,
    /// the table gives the member no bound, or the table does not hold the
    /// identity as a command or query under the request's kind: a refused
    /// request takes no bound from a member of another kind (a signal's
    /// `max_us` is not a call bound).
    fn retention(&self, target: Target, stamp: Timestamp, receipt: Timestamp) -> Option<Timestamp> {
        let (kind, max) = self.backend.members()?.member(target.iface, target.ord)?;
        if kind != target.kind || !matches!(kind, Kind::Command | Kind::Query) {
            return None;
        }
        let max = max?;
        let max_micros = i64::try_from(max.as_micros()).unwrap_or(i64::MAX);
        Some(Timestamp(stamp.0.min(receipt.0).saturating_add(max_micros)))
    }

    /// Whether the session carries the stream forms: frame version 3, over a
    /// backend whose ports carry streams.
    fn carries_streams(&mut self) -> bool {
        self.frame_version >= FRAME_VERSION_3 && self.backend.streams().is_some()
    }

    /// Moves the reply stream of `call` forward: while the client's credit
    /// lasts, each chunk the backend has is sent as one `chunk` under the
    /// next `seq` of the stream, from 1, at most [`CHUNKS_PER_TICK`] of them.
    /// With no credit left, one more chunk is pulled and held, and sent first
    /// once credit arrives, so that an end or a failure that follows the last
    /// chunk the credit allows is sent at once. The end of the stream, or its
    /// failure, is sent as one `stream_end` under the next `seq`, and the
    /// call is then forgotten; no `response` is sent for it. A chunk longer
    /// than its member's limit, or than one message carries, stops the
    /// stream with `corrupt` and is recorded. With no `chunk` sent, no
    /// `stream_credit` received and no upload progress for `call_abandon_after`,
    /// the call's open streams are ended `interrupted`. The call is forgotten
    /// and recorded.
    fn poll_stream(
        &mut self,
        mut call: InFlight,
        mut stream: ReplyStream,
        now: Instant,
        out: &mut Vec<Vec<u8>>,
    ) -> Step {
        let cap = self.chunk_cap.min(self.limit(call.target));
        let mut sent = 0;
        let ended = loop {
            if sent == CHUNKS_PER_TICK {
                break None;
            }
            if stream.held.is_some() {
                if stream.credit == 0 {
                    break None;
                }
                let held = stream.held.take().expect("a chunk is held");
                let stamp = self.backend.ports().now();
                push_chunk(out, &call, &mut stream, stamp, &held, now);
                sent += 1;
                continue;
            }
            let Some(streams) = self.backend.streams() else {
                return Step::Close(CloseCode::GOING_AWAY.0);
            };
            match streams.pull(call.correlation, REPLY_STREAM, room(&mut self.buf, cap)) {
                Ok(Pull::Chunk(len)) if stream.credit == 0 => {
                    stream.held = Some(self.buf[..len].to_vec());
                }
                Ok(Pull::Chunk(len)) => {
                    let stamp = self.backend.ports().now();
                    push_chunk(out, &call, &mut stream, stamp, &self.buf[..len], now);
                    sent += 1;
                }
                Ok(Pull::End) => break Some(StreamOutcome::End),
                Ok(Pull::Failed(e)) => break Some(stream_outcome(e)),
                Ok(Pull::Pending) => break None,
                Err(ReadError::Short { needed }) if needed <= cap => {
                    self.buf.resize(needed, 0);
                }
                // The backend holds a chunk the catalog does not allow; the
                // provider learns that its stream was refused.
                Err(ReadError::Short { needed }) => {
                    self.note(Note::ValueTooLarge {
                        target: call.target,
                        needed,
                    });
                    if let Some(streams) = self.backend.streams() {
                        let corrupt = CallError::Transport(Transport::Corrupt);
                        let _ = streams.abort(call.correlation, REPLY_STREAM, corrupt);
                    }
                    break Some(StreamOutcome::Corrupt);
                }
                Err(_) => return Step::Close(CloseCode::GOING_AWAY.0),
            }
        };
        let outcome = match ended {
            Some(outcome) => outcome,
            None if now.duration_since(stream.last_activity) >= self.call_abandon_after
                && call.uploads.iter().all(|upload| {
                    now.duration_since(upload.last_activity) >= self.call_abandon_after
                }) =>
            {
                self.note(Note::CallAbandoned { seq: call.seq });
                StreamOutcome::Interrupted
            }
            None => {
                self.calls.update(call.correlation, stream);
                return Step::Continue;
            }
        };
        self.send_stream_end(call.target, call.seq, stream.seq_out + 1, outcome, out);
        self.interrupt_uploads(&mut call, out);
        self.forget(call.correlation);
        let until = self.retention(call.target, call.stamp, call.receipt);
        self.keep_stream_end(call.target, call.seq, until)
    }

    /// Answers a request whose reply is a stream, refused before its first
    /// chunk, with one `stream_end` carrying `outcome` under `seq` 1.
    fn refuse_stream(
        &mut self,
        target: Target,
        correlation: u64,
        outcome: StreamOutcome,
        stamp: Timestamp,
        receipt: Timestamp,
        out: &mut Vec<Vec<u8>>,
    ) -> Step {
        self.send_stream_end(target, correlation, 1, outcome, out);
        let until = self.retention(target, stamp, receipt);
        self.keep_stream_end(target, correlation, until)
    }

    /// Sends the `stream_end` of the reply stream of the request
    /// `correlation`, under the stream `seq` `seq` and the backend's clock as
    /// the stamp. A `contract(InvalidValue)` whose rule the frame cannot
    /// carry is sent as `corrupt` and recorded.
    fn send_stream_end(
        &mut self,
        target: Target,
        correlation: u64,
        seq: u64,
        outcome: StreamOutcome,
        out: &mut Vec<Vec<u8>>,
    ) {
        self.send_end(target, correlation, REPLY_STREAM, seq, outcome, out);
    }

    /// Sends an end on either stream direction with the backend's clock.
    fn send_end(
        &mut self,
        target: Target,
        correlation: u64,
        stream: StreamNo,
        seq: u64,
        outcome: StreamOutcome,
        out: &mut Vec<Vec<u8>>,
    ) {
        let outcome = match outcome {
            StreamOutcome::Contract(c) if !carried(c, self.frame_version) => {
                self.note(Note::RuleNotCarried { target });
                StreamOutcome::Corrupt
            }
            outcome => outcome,
        };
        let stamp = self.backend.ports().now();
        push(
            out,
            &Frame::StreamEnd {
                target,
                envelope: Envelope { stamp, seq },
                correlation,
                stream: stream.0,
                outcome,
            },
        );
    }

    /// Keeps, for a repeat of the request `correlation` whose reply stream
    /// has ended, a `stream_end interrupted` under `seq` 1 and the backend's
    /// clock as the stamp: the chunks are not kept, and a client that lost
    /// some asks for them again. It is kept until `until` as a `response` is
    /// (see [`Session::respond`]). Returns a close with 1008 when the kept
    /// responses then pass [`Config::max_retained_bytes`].
    fn keep_stream_end(
        &mut self,
        target: Target,
        correlation: u64,
        until: Option<Timestamp>,
    ) -> Step {
        let mut kept = Vec::with_capacity(1);
        push(
            &mut kept,
            &Frame::StreamEnd {
                target,
                envelope: Envelope {
                    stamp: self.backend.ports().now(),
                    seq: 1,
                },
                correlation,
                stream: 0,
                outcome: StreamOutcome::Interrupted,
            },
        );
        self.calls.settle(correlation, &kept[0], until);
        if self.calls.retained_bytes() > self.max_retained_bytes {
            return Step::Close(CloseCode::POLICY.0);
        }
        Step::Continue
    }

    /// Dispatches the client's end or stop according to the stream direction.
    fn stop_stream(
        &mut self,
        correlation: u64,
        stream: u8,
        envelope: Envelope,
        outcome: StreamOutcome,
        now: Instant,
        out: &mut Vec<Vec<u8>>,
    ) -> Step {
        if stream != 0 {
            return self.end_upload(correlation, stream, envelope, outcome, now, out);
        }
        let e = match outcome {
            StreamOutcome::Interrupted => CallError::Transport(Transport::Interrupted),
            StreamOutcome::Contract(c) => CallError::Contract(c),
            StreamOutcome::Corrupt => CallError::Transport(Transport::Corrupt),
            StreamOutcome::End | StreamOutcome::Busy => {
                self.note(Note::Violation(ProtocolViolation::OutcomeNotAllowed));
                return Step::Close(CloseCode::PROTOCOL.0);
            }
        };
        let Some(mut call) = self.calls.streamed(correlation).cloned() else {
            return Step::Continue;
        };
        if let Some(streams) = self.backend.streams() {
            // An abort of a stream that already ended answers `Ended` and
            // changes nothing; the forget below ends the call either way.
            let _ = streams.abort(call.correlation, REPLY_STREAM, e);
        }
        self.interrupt_uploads(&mut call, out);
        self.forget(call.correlation);
        self.note(Note::StreamStopped { seq: correlation });
        let until = self.retention(call.target, call.stamp, call.receipt);
        self.keep_stream_end(call.target, correlation, until)
    }

    /// Receives one chunk and drains it without waiting for backend room.
    fn receive_chunk(
        &mut self,
        correlation: u64,
        stream: u8,
        seq: u64,
        payload: &[u8],
        now: Instant,
        out: &mut Vec<Vec<u8>>,
    ) -> Step {
        let Some(mut call) = self.calls.by_seq(correlation).cloned() else {
            return Step::Continue;
        };
        let Some(upload) = call.uploads.iter_mut().find(|u| u.no.0 == stream) else {
            self.note(Note::StreamCreditExceeded { seq: correlation });
            return Step::Close(CloseCode::PROTOCOL.0);
        };
        if upload.state != UploadState::Open || upload.end_received {
            return Step::Continue;
        }
        // Credit and sequence checks precede the payload limit.
        let receive = if upload.credit == 0 {
            Receive::CreditExceeded
        } else if upload.seq_in.checked_add(1) != Some(seq) {
            Receive::Gap
        } else {
            Receive::Queued
        };
        match receive {
            Receive::CreditExceeded => {
                self.note(Note::StreamCreditExceeded { seq: correlation });
                return Step::Close(CloseCode::PROTOCOL.0);
            }
            Receive::Gap => self.interrupt_upload(&call, stream, out),
            _ if payload.len() > self.limit(call.target) => {
                self.note(Note::ChunkTooLarge {
                    seq: correlation,
                    stream,
                    len: payload.len(),
                });
                self.send_end(
                    call.target,
                    call.seq,
                    StreamNo(stream),
                    1,
                    StreamOutcome::Corrupt,
                    out,
                );
                for other in &call.uploads {
                    if other.no.0 != stream && other.state == UploadState::Open {
                        self.send_end(
                            call.target,
                            call.seq,
                            other.no,
                            1,
                            StreamOutcome::Interrupted,
                            out,
                        );
                    }
                }
                self.forget(call.correlation);
                return Step::Continue;
            }
            _ => {
                let upload = call
                    .uploads
                    .iter_mut()
                    .find(|u| u.no.0 == stream)
                    .expect("looked up above");
                upload.receive_chunk(seq, payload, now);
                let step = self.drain_uploads(&mut call, now, out);
                if step != Step::Continue {
                    return step;
                }
                self.finish_uploads(call);
                return Step::Continue;
            }
        }
        let upload = call
            .uploads
            .iter_mut()
            .find(|u| u.no.0 == stream)
            .expect("looked up above");
        upload.state = UploadState::Stopped;
        upload.queue.clear();
        self.finish_uploads(call);
        Step::Continue
    }

    fn end_upload(
        &mut self,
        correlation: u64,
        stream: u8,
        envelope: Envelope,
        outcome: StreamOutcome,
        now: Instant,
        out: &mut Vec<Vec<u8>>,
    ) -> Step {
        let Some(mut call) = self.calls.by_seq(correlation).cloned() else {
            return Step::Continue;
        };
        let Some(upload) = call.uploads.iter_mut().find(|u| u.no.0 == stream) else {
            return Step::Continue;
        };
        if upload.state != UploadState::Open || upload.end_received {
            return Step::Continue;
        }
        if !matches!(outcome, StreamOutcome::End | StreamOutcome::Interrupted) {
            self.note(Note::Violation(ProtocolViolation::OutcomeNotAllowed));
            return Step::Close(CloseCode::PROTOCOL.0);
        }
        let seq = envelope.seq;
        if upload.seq_in.checked_add(1) != Some(seq) {
            self.interrupt_upload(&call, stream, out);
        } else if outcome == StreamOutcome::Interrupted {
            if let Some(ports) = self.backend.streams() {
                let _ = ports.abort(
                    call.correlation,
                    StreamNo(stream),
                    CallError::Transport(Transport::Interrupted),
                );
            }
        } else {
            upload.receive_end(seq, now);
            // A plain reply's retention and abandonment run from upload end.
            if call.target.kind == Kind::Query && call.stream.is_none() {
                call.sent = now;
                call.stamp = envelope.stamp;
                call.receipt = self.backend.ports().now();
            }
            let step = self.drain_uploads(&mut call, now, out);
            if step != Step::Continue {
                return step;
            }
            self.finish_uploads(call);
            return Step::Continue;
        }
        let upload = call
            .uploads
            .iter_mut()
            .find(|u| u.no.0 == stream)
            .expect("looked up above");
        upload.state = UploadState::Stopped;
        upload.queue.clear();
        self.finish_uploads(call);
        Step::Continue
    }

    /// Drains every upload, granting credit for chunks taken by the backend
    /// only before the client's `stream_end` has been received.
    fn drain_uploads(&mut self, call: &mut InFlight, now: Instant, out: &mut Vec<Vec<u8>>) -> Step {
        for upload in &mut call.uploads {
            if upload.state != UploadState::Open {
                continue;
            }
            let Some(ports) = self.backend.streams() else {
                return Step::Close(CloseCode::GOING_AWAY.0);
            };
            let drain = upload.drain(call.correlation, ports, now);
            if drain.taken > 0 && !upload.end_received {
                push(
                    out,
                    &Frame::StreamCredit {
                        target: call.target,
                        correlation: call.seq,
                        stream: upload.no.0,
                        credit: drain.taken,
                    },
                );
            }
            match drain.end {
                Some(DrainEnd::Refused(e)) => {
                    self.send_end(call.target, call.seq, upload.no, 1, stream_outcome(e), out)
                }
                Some(DrainEnd::Detached) => return Step::Close(CloseCode::GOING_AWAY.0),
                _ => {}
            }
        }
        Step::Continue
    }

    /// Keeps a settled call while any parameter stream remains open.
    fn finish_uploads(&mut self, call: InFlight) {
        if call.settled && call.uploads.iter().all(|u| u.state != UploadState::Open) {
            self.forget(call.correlation);
        } else {
            self.calls.save(call);
        }
    }

    fn interrupt_upload(&mut self, call: &InFlight, stream: u8, out: &mut Vec<Vec<u8>>) {
        if let Some(ports) = self.backend.streams() {
            let _ = ports.abort(
                call.correlation,
                StreamNo(stream),
                CallError::Transport(Transport::Interrupted),
            );
        }
        self.send_end(
            call.target,
            call.seq,
            StreamNo(stream),
            1,
            StreamOutcome::Interrupted,
            out,
        );
    }

    fn interrupt_uploads(&mut self, call: &mut InFlight, out: &mut Vec<Vec<u8>>) {
        for upload in &call.uploads {
            if upload.state == UploadState::Open {
                self.interrupt_upload(call, upload.no.0, out);
            }
        }
        for upload in &mut call.uploads {
            if upload.state == UploadState::Open {
                upload.state = UploadState::Stopped;
                upload.queue.clear();
            }
        }
    }

    /// Adds a client `stream_credit` on stream 0 to the credit of the reply
    /// stream of the call `correlation`, saturating, and restarts its abandon
    /// bound. A credit for a call that is not streaming is ignored: it can
    /// arrive just after the stream's end.
    fn grant(&mut self, correlation: u64, stream: u8, credit: u32, now: Instant) {
        if stream != 0 {
            return;
        }
        if let Some(reply) = self
            .calls
            .streamed(correlation)
            .and_then(|call| call.stream.as_mut())
        {
            reply.credit = reply.credit.saturating_add(credit);
            reply.last_activity = now;
        }
    }

    /// The payload limit of a member, in bytes: the limit the member table
    /// gives it, or the default ceiling of its kind when the table gives none
    /// or the backend has no table (ADR-0030 decisions 13 and 19). A value
    /// the session sends, and the arguments of a `request`, are checked
    /// against it.
    fn limit(&self, target: Target) -> usize {
        self.backend
            .members()
            .map_or(default_ceiling(target.kind), |table| {
                table.payload_limit(target)
            })
    }

    /// Reads a signal into the session's buffer, growing it on `Short` up to
    /// the payload the message limit allows and the member's limit.
    fn fetch_signal(&mut self, key: Key) -> Fetch {
        let cap = self.payload_cap.min(self.limit(signal_target(key)));
        loop {
            let ports = self.backend.ports();
            match ports.read(key.0, key.1, room(&mut self.buf, cap)) {
                Ok(sample) => return Fetch::Sample(sample),
                Err(ReadError::Short { needed }) => {
                    if needed > cap {
                        return Fetch::TooLarge(needed);
                    }
                    self.buf.resize(needed, 0);
                }
                Err(ReadError::Contract(c)) => return Fetch::Contract(c),
                Err(_) => return Fetch::Gone,
            }
        }
    }

    /// Sends a signal's sample as one `publish`, with the backend's stamp
    /// and the session's `seq`: 0 under `Init`; otherwise the next one, or,
    /// unless `fresh`, the `seq` sent last when the sample equals the one
    /// sent last in every field.
    ///
    /// An `Init` sample on a channel the session holds no state for, which
    /// only a `read` sends, is published without creating that state: its
    /// `seq` is 0 whatever the channel holds, so a client cannot grow the
    /// session by reading signals that were never published.
    fn publish_signal(
        &mut self,
        target: Target,
        sample: RawSample,
        fresh: bool,
        out: &mut Vec<Vec<u8>>,
    ) {
        let key = (target.iface, target.ord);
        if sample.provenance == Provenance::Init && !self.signals.contains_key(&key) {
            push(
                out,
                &Frame::Publish {
                    target,
                    envelope: Envelope {
                        stamp: sample.envelope.stamp,
                        seq: 0,
                    },
                    state: PublishState::Init,
                },
            );
            return;
        }
        let ch = self.signals.entry(key).or_default();
        let bytes = &self.buf[..sample.len];
        let seq = match sample.provenance {
            Provenance::Init => 0,
            _ if !fresh && ch.unchanged(&sample, bytes) => ch.counter,
            _ => {
                ch.counter += 1;
                ch.counter
            }
        };
        ch.last = Some(Sent {
            seq: sample.envelope.seq,
            provenance: sample.provenance,
            stamp: sample.envelope.stamp,
            bytes: bytes.to_vec(),
        });
        let state = match sample.provenance {
            Provenance::Init => PublishState::Init,
            Provenance::Live => PublishState::Live(&self.buf[..sample.len]),
            // `Detected(_)` never crosses (frame specification §9.6): the
            // invalidity is sent and its cause is lost.
            Provenance::Invalid(_) => PublishState::InvalidDeclared,
        };
        push(
            out,
            &Frame::Publish {
                target,
                envelope: Envelope {
                    stamp: sample.envelope.stamp,
                    seq,
                },
                state,
            },
        );
    }

    /// Scans the marked interfaces once and returns the subscribed signals
    /// that changed, each key once. The scan is repeated only to grow the
    /// buffer, when it wrote nothing while a mark is still behind its
    /// generation, as the port's documentation describes; an interface whose
    /// changes did not fit behind the ones written waits for the next tick.
    /// One pass per tick keeps a provider that commits continuously from
    /// holding the tick, and a commit between two scans from being sent twice.
    fn scan_changes(&mut self) -> Vec<Key> {
        let Some(scannable) = self.backend.scannable() else {
            return Vec::new();
        };
        if self.marks.is_empty() {
            return Vec::new();
        }
        let n = loop {
            let n = scannable.scan(&mut self.marks, &mut self.changes);
            if n > 0 {
                break n;
            }
            let behind = self
                .marks
                .iter()
                .any(|m| m.generation < scannable.generation(m.iface));
            if !behind {
                return Vec::new();
            }
            let len = self.changes.len() * 2;
            self.changes.resize(
                len,
                Changed {
                    iface: InterfaceNo(0),
                    ord: Ordinal(0),
                    seq: 0,
                },
            );
        };
        let mut keys: Vec<Key> = self.changes[..n]
            .iter()
            .map(|c| (c.iface, c.ord))
            .filter(|key| self.signals.get(key).is_some_and(|ch| ch.subscribed))
            .collect();
        keys.sort_unstable();
        keys.dedup();
        keys
    }
}

/// A call's known outcome, as the `response` carries it.
enum Outcome {
    Accepted,
    /// A reply of this many bytes, in the session's buffer.
    Reply(usize),
    Contract(Contract),
    Corrupt,
    Busy,
    /// An outcome that never crosses: `Timeout`, `Undelivered` or `Down`
    /// (frame specification §9.6). The client's own bound reports it.
    Absent,
}

impl From<Result<(), CallError>> for Outcome {
    fn from(ack: Result<(), CallError>) -> Self {
        match ack {
            Ok(()) => Outcome::Accepted,
            Err(e) => Outcome::failed(e),
        }
    }
}

impl From<Result<usize, CallError>> for Outcome {
    fn from(reply: Result<usize, CallError>) -> Self {
        match reply {
            Ok(len) => Outcome::Reply(len),
            Err(e) => Outcome::failed(e),
        }
    }
}

impl Outcome {
    fn failed(e: CallError) -> Self {
        match e {
            CallError::Contract(c) => Outcome::Contract(c),
            CallError::Transport(Transport::Corrupt) => Outcome::Corrupt,
            CallError::Transport(Transport::Busy) => Outcome::Busy,
            // `Timeout`, `Undelivered` and `Down`; `Transport` is
            // non-exhaustive, and a variant this crate does not know has no
            // frame either.
            CallError::Transport(_) => Outcome::Absent,
        }
    }
}

/// The `stream_end` outcome of a stream that stopped with `e`. `Timeout`,
/// `Undelivered`, `Down` and `Interrupted` all stop the stream without its
/// end, which the frame carries as `interrupted`; `Transport` is
/// non-exhaustive, and a variant this crate does not know is read the same
/// way.
fn stream_outcome(e: CallError) -> StreamOutcome {
    match e {
        CallError::Contract(c) => StreamOutcome::Contract(c),
        CallError::Transport(Transport::Corrupt) => StreamOutcome::Corrupt,
        CallError::Transport(Transport::Busy) => StreamOutcome::Busy,
        CallError::Transport(_) => StreamOutcome::Interrupted,
    }
}

/// What a backend read of a signal gave.
enum Fetch {
    Sample(RawSample),
    /// The value needs more bytes than one message may carry, or than the
    /// member's limit allows.
    TooLarge(usize),
    Contract(Contract),
    /// The port cannot be read: the runtime behind it is gone.
    Gone,
}

/// Whether the session version can carry `c` (frame specification §9.6).
/// An unknown rule has no code; `Utf8` requires frame version 3 or later.
fn carried(c: Contract, frame_version: u32) -> bool {
    match c {
        Contract::InvalidValue(v) => {
            frame::rule_tag(v.rule).is_some()
                && (v.rule != ridl_rt::payload::Rule::Utf8 || frame_version >= FRAME_VERSION_3)
        }
        _ => true,
    }
}

fn signal_target(key: Key) -> Target {
    Target {
        kind: Kind::Signal,
        iface: key.0,
        ord: key.1,
    }
}

/// The front of `buf`, at most `cap` bytes: what a backend read may copy
/// into, so that a value over the cap is reported as `Short` and never read
/// whole into the session's buffer, whatever size the buffer has.
fn room(buf: &mut [u8], cap: usize) -> &mut [u8] {
    let n = buf.len().min(cap);
    &mut buf[..n]
}

/// Pushes `payload` as the next `chunk` of the reply stream of `call`,
/// stamped `stamp`: the stream's `seq` advances, its credit goes down by
/// one, and its abandon bound restarts at `now`.
fn push_chunk(
    out: &mut Vec<Vec<u8>>,
    call: &InFlight,
    stream: &mut ReplyStream,
    stamp: Timestamp,
    payload: &[u8],
    now: Instant,
) {
    stream.seq_out += 1;
    stream.credit -= 1;
    stream.last_activity = now;
    push(
        out,
        &Frame::Chunk {
            target: call.target,
            envelope: Envelope {
                stamp,
                seq: stream.seq_out,
            },
            correlation: call.seq,
            stream: 0,
            payload,
        },
    );
}

/// Encodes one frame as one entry of `out`.
fn push(out: &mut Vec<Vec<u8>>, frame: &Frame<'_>) {
    let mut v = vec![0; frame.encoded_len()];
    let n = frame
        .encode(&mut v)
        .expect("the buffer has the frame's length");
    debug_assert_eq!(n, v.len());
    out.push(v);
}

/// Pushes `payload` as the `block` frames of `target` under `envelope`:
/// `ceil(len / BLOCK_BYTES)` frames, `index` from 0, each with `total`
/// equal to `payload.len()`, every one but the last with `BLOCK_BYTES`
/// bytes. The caller holds `payload.len()` within a `u32` limit.
fn push_blocks(out: &mut Vec<Vec<u8>>, target: Target, envelope: Envelope, payload: &[u8]) {
    let total = u32::try_from(payload.len()).expect("the caller holds the payload within a u32");
    for (index, block) in (0..).zip(payload.chunks(BLOCK_BYTES)) {
        push(
            out,
            &Frame::Block {
                target,
                envelope,
                total,
                index,
                payload: block,
            },
        );
    }
}

#[cfg(test)]
mod tests {
    mod upload;
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;
    use std::sync::{Arc, Mutex};
    use std::time::Instant;

    use ridl_loopback::Loopback;
    use ridl_rt::contract::{
        CatalogHash, CatalogRef, InterfaceNo, Kind, Ordinal, CALL_CEILING, FIXED_CEILING,
        SIGNAL_EVENT_CEILING,
    };
    use ridl_rt::error::{CallError, Contract, Transport};
    use ridl_rt::payload::{Rule, Violation};
    use ridl_rt::port::{
        Attached, Caller, Changed, Claim, Clock, Correlation, Encoded, EventSink, EventSource,
        FixedReader, Handler, Pull, PushError, RawOccurrence, RawSample, ReadError,
        ScannableSignals, SendError, SignalReader, SignalWriter, StreamCaller, StreamHandler,
        StreamNo, SubscribeError, Watermark, REPLY_STREAM,
    };
    use ridl_rt::sample::{Cause, Detection, Duration, Envelope, Freshness, Provenance, Timestamp};
    use ridl_rt::trace::TraceContext;

    use super::{Session, Step};
    use crate::frame::{
        decode, AnswerOutcome, Attach, AttachOutcome, Frame, ProtocolViolation, PublishState,
        Reason, ResponseOutcome, StreamOutcome, Target, BLOCK_BYTES, FRAME_VERSION,
        FRAME_VERSION_3,
    };
    use crate::server::{
        Backend, Config, Described, MemberTable, Note, Polling, Scanning, Streaming, TableMismatch,
    };

    const CATALOG: CatalogRef = CatalogRef {
        name: "ws.test",
        hash: CatalogHash([7u8; 32]),
    };
    const IFACE: InterfaceNo = InterfaceNo(1);
    const SIGNAL: Target = Target {
        kind: Kind::Signal,
        iface: IFACE,
        ord: Ordinal(1),
    };
    const FIXED: Target = Target {
        kind: Kind::Fixed,
        iface: IFACE,
        ord: Ordinal(5),
    };
    /// The size of a `publish` that carries no payload.
    const PUBLISH_HEADER: usize = 27;

    fn target(kind: Kind, ord: u32) -> Target {
        Target {
            kind,
            iface: IFACE,
            ord: Ordinal(ord),
        }
    }

    fn msg(frame: Frame<'_>) -> Vec<u8> {
        let mut v = vec![0; frame.encoded_len()];
        frame
            .encode(&mut v)
            .expect("the buffer has the frame's length");
        v
    }

    fn attach_msg(version: u32, encoding: u8, hash: [u8; 32], name: &str) -> Vec<u8> {
        msg(Frame::Attach(
            Attach::new(version, encoding, CatalogHash(hash), name).expect("a valid attach"),
        ))
    }

    fn now() -> Instant {
        Instant::now()
    }

    /// The recorded notes of one session.
    type Notes = Arc<Mutex<Vec<Note>>>;

    fn config(notes: &Notes) -> Config {
        let notes = Arc::clone(notes);
        Config::default().with_record(move |n| notes.lock().unwrap().push(*n))
    }

    /// A session over a scanning loopback, the provider's aggregate on the
    /// same store, and the notes.
    fn scanning() -> (Session<Scanning<Loopback>>, Loopback, Notes) {
        let notes = Notes::default();
        let rt = Loopback::new(CATALOG);
        let provider = rt.attach();
        (Session::new(Scanning(rt), &config(&notes)), provider, notes)
    }

    /// A session over a scanning loopback described by `t`, the provider's
    /// aggregate on the same store, and the notes.
    fn described_with(
        t: MemberTable,
        config: impl FnOnce(Config) -> Config,
    ) -> (Session<Described<Scanning<Loopback>>>, Loopback, Notes) {
        let notes = Notes::default();
        let rt = Loopback::new(CATALOG);
        let provider = rt.attach();
        let backend = Described::new(Scanning(rt), Arc::new(t)).unwrap();
        let config = config(Config::default());
        let n = Arc::clone(&notes);
        let config = config.with_record(move |x| n.lock().unwrap().push(*x));
        (Session::new(backend, &config), provider, notes)
    }

    /// The same over a polling loopback.
    fn polling() -> (Session<Polling<Loopback>>, Loopback, Notes) {
        let notes = Notes::default();
        let rt = Loopback::new(CATALOG);
        let provider = rt.attach();
        (Session::new(Polling(rt), &config(&notes)), provider, notes)
    }

    /// Sends one message and returns the frames the session answered with.
    fn send<B: Backend>(s: &mut Session<B>, m: &[u8]) -> (Step, Vec<Vec<u8>>) {
        let mut out = Vec::new();
        let step = s.on_message(m, now(), &mut out);
        (step, out)
    }

    fn tick<B: Backend>(s: &mut Session<B>) -> (Step, Vec<Vec<u8>>) {
        let mut out = Vec::new();
        let step = s.tick(now(), &mut out);
        (step, out)
    }

    /// Attaches with the matching `attach` and checks it is accepted.
    fn open<B: Backend>(s: &mut Session<B>) {
        let (step, out) = send(s, &attach_msg(FRAME_VERSION, 1, [7u8; 32], "ws.test"));
        assert_eq!(step, Step::Continue);
        assert_eq!(out.len(), 1);
        assert_eq!(
            decode(&out[0]).unwrap(),
            Frame::Attached(AttachOutcome::Accepted)
        );
    }

    fn accepted(target: Target) -> Frame<'static> {
        Frame::Answer {
            target,
            outcome: AnswerOutcome::Accepted,
        }
    }

    fn unknown(target: Target) -> Frame<'static> {
        Frame::Answer {
            target,
            outcome: AnswerOutcome::Contract(Contract::UnknownInteraction),
        }
    }

    fn publish(target: Target, stamp: i64, seq: u64, state: PublishState<'_>) -> Frame<'_> {
        Frame::Publish {
            target,
            envelope: Envelope {
                stamp: Timestamp(stamp),
                seq,
            },
            state,
        }
    }

    /// The shared `block-last` vector: block 1 of a payload of 4,098 bytes.
    fn block_last() -> Vec<u8> {
        msg(Frame::Block {
            target: FIXED,
            envelope: Envelope {
                stamp: Timestamp(0x0123_4567_89AB),
                seq: 0,
            },
            total: 4_098,
            index: 1,
            payload: &[0xab, 0xcd],
        })
    }

    fn commit(provider: &mut Loopback, bytes: &[u8]) {
        provider.set(IFACE, Ordinal(1), bytes).unwrap();
        provider.commit();
    }

    // -- D-11: attach --------------------------------------------------------

    #[test]
    fn the_first_message_must_be_attach() {
        let (mut s, _p, notes) = scanning();
        let (step, out) = send(&mut s, &msg(Frame::Subscribe(SIGNAL)));
        assert_eq!(step, Step::Close(1002));
        assert!(out.is_empty());
        assert_eq!(*notes.lock().unwrap(), vec![Note::MessageBeforeAttach]);
    }

    /// A frame the codec would drop on an open session is still a message
    /// before the `attach`, so it closes the session with 1002.
    #[test]
    fn a_discardable_frame_before_attach_closes_1002() {
        let (mut s, _p, notes) = scanning();
        let mut m = msg(publish(SIGNAL, 0, 0, PublishState::Init));
        m.push(0);
        let (step, out) = send(&mut s, &m);
        assert_eq!(step, Step::Close(1002));
        assert!(out.is_empty());
        assert_eq!(*notes.lock().unwrap(), vec![Note::MessageBeforeAttach]);
    }

    #[test]
    fn a_second_attach_is_a_violation() {
        let (mut s, _p, notes) = scanning();
        open(&mut s);
        let (step, out) = send(&mut s, &attach_msg(FRAME_VERSION, 1, [7u8; 32], "ws.test"));
        assert_eq!(step, Step::Close(1002));
        assert!(out.is_empty());
        assert_eq!(*notes.lock().unwrap(), vec![Note::SecondAttach]);
    }

    fn refused<B: Backend>(s: &mut Session<B>, m: &[u8], reason: Reason) {
        let (step, out) = send(s, m);
        assert_eq!(out.len(), 1);
        assert_eq!(
            decode(&out[0]).unwrap(),
            Frame::Attached(AttachOutcome::Refused(reason))
        );
        assert_eq!(step, Step::Close(1000));
    }

    #[test]
    fn frame_versions_1_and_3_are_refused() {
        for version in [1, 3] {
            let (mut s, _p, _n) = scanning();
            refused(
                &mut s,
                &attach_msg(version, 1, [7u8; 32], "ws.test"),
                Reason::FrameVersionUnsupported,
            );
        }
    }

    /// The provider serves no frame version 1, so a connection upgraded
    /// with `ridl-ws-v1` refuses every `attach`. The check runs with the
    /// frame-version check, before the unit name.
    #[test]
    fn an_attach_on_a_version_1_connection_is_refused_whatever_its_frame_version() {
        let cases = [
            (FRAME_VERSION, 1, [7u8; 32], "ws.test"),
            (1, 1, [7u8; 32], "ws.test"),
            (FRAME_VERSION, 2, [8u8; 32], "ws.other"),
        ];
        for (version, encoding, hash, name) in cases {
            let (mut s, _p, _n) = scanning();
            s.upgraded(1);
            refused(
                &mut s,
                &attach_msg(version, encoding, hash, name),
                Reason::FrameVersionUnsupported,
            );
        }
    }

    #[test]
    fn an_attach_on_a_version_2_connection_is_accepted() {
        let (mut s, _p, _n) = scanning();
        s.upgraded(2);
        open(&mut s);
    }

    #[test]
    fn another_unit_name_is_refused_unknown_catalog() {
        let (mut s, _p, _n) = scanning();
        refused(
            &mut s,
            &attach_msg(FRAME_VERSION, 1, [7u8; 32], "ws.other"),
            Reason::UnknownCatalog,
        );
    }

    #[test]
    fn the_same_name_with_another_hash_is_refused_catalog_mismatch() {
        let (mut s, _p, _n) = scanning();
        refused(
            &mut s,
            &attach_msg(FRAME_VERSION, 1, [8u8; 32], "ws.test"),
            Reason::CatalogMismatch,
        );
    }

    #[test]
    fn another_encoding_tag_is_refused_encoding_unsupported() {
        let (mut s, _p, _n) = scanning();
        refused(
            &mut s,
            &attach_msg(FRAME_VERSION, 2, [7u8; 32], "ws.test"),
            Reason::EncodingUnsupported,
        );
    }

    #[test]
    fn a_refusal_is_followed_by_close_1000() {
        let (mut s, _p, _n) = scanning();
        let (step, out) = send(&mut s, &attach_msg(FRAME_VERSION, 1, [7u8; 32], "ws.other"));
        assert_eq!(out.len(), 1);
        assert_eq!(step, Step::Close(1000));
    }

    #[test]
    fn a_matching_attach_is_accepted() {
        let (mut s, _p, _n) = scanning();
        open(&mut s);
        // The session is open: a subscribe is answered, not refused.
        let (step, out) = send(&mut s, &msg(Frame::Subscribe(SIGNAL)));
        assert_eq!(step, Step::Continue);
        assert_eq!(decode(&out[0]).unwrap(), accepted(SIGNAL));
    }

    // -- D-12 and D-25: routing on the kind ---------------------------------

    #[test]
    fn a_subscribe_of_a_command_is_answered_unknown_interaction_with_its_own_identity() {
        let (mut s, _p, _n) = scanning();
        open(&mut s);
        let t = target(Kind::Command, 3);
        let (step, out) = send(&mut s, &msg(Frame::Subscribe(t)));
        assert_eq!(step, Step::Continue);
        assert_eq!(out.len(), 1);
        assert_eq!(decode(&out[0]).unwrap(), unknown(t));
    }

    #[test]
    fn a_read_of_an_event_is_answered_unknown_interaction() {
        let (mut s, _p, _n) = scanning();
        open(&mut s);
        let t = target(Kind::Event, 2);
        let (step, out) = send(&mut s, &msg(Frame::Read(t)));
        assert_eq!(step, Step::Continue);
        assert_eq!(out.len(), 1);
        assert_eq!(decode(&out[0]).unwrap(), unknown(t));
    }

    #[test]
    fn a_request_of_a_signal_kind_is_answered_unknown_interaction_with_kind_signal() {
        let (mut s, mut p, _n) = scanning();
        open(&mut s);
        p.advance(Duration(40));
        let request = Frame::Request {
            target: SIGNAL,
            envelope: Envelope {
                stamp: Timestamp(9),
                seq: 17,
            },
            payload: &[1, 2, 3],
        };
        let (step, out) = send(&mut s, &msg(request));
        assert_eq!(step, Step::Continue);
        assert_eq!(out.len(), 1);
        assert_eq!(
            decode(&out[0]).unwrap(),
            Frame::Response {
                target: SIGNAL,
                envelope: Envelope {
                    stamp: Timestamp(40),
                    seq: 1,
                },
                correlation: 17,
                outcome: ResponseOutcome::Contract(Contract::UnknownInteraction),
            }
        );
    }

    /// One of each stream form, addressed to a query.
    fn stream_forms() -> [Frame<'static>; 3] {
        let target = Target {
            kind: Kind::Query,
            iface: InterfaceNo(1),
            ord: Ordinal(4),
        };
        let envelope = Envelope {
            stamp: Timestamp(0),
            seq: 0,
        };
        [
            Frame::Chunk {
                target,
                envelope,
                correlation: 1,
                stream: 0,
                payload: &[1],
            },
            Frame::StreamEnd {
                target,
                envelope,
                correlation: 1,
                stream: 0,
                outcome: StreamOutcome::End,
            },
            Frame::StreamCredit {
                target,
                correlation: 1,
                stream: 0,
                credit: 1,
            },
        ]
    }

    #[test]
    fn a_stream_form_on_a_session_below_version_3_is_an_unknown_code() {
        for version in [1, FRAME_VERSION] {
            for frame in stream_forms() {
                let (mut s, _p, notes) = scanning();
                open(&mut s);
                s.upgraded(version);
                let (step, out) = send(&mut s, &msg(frame));
                assert_eq!(step, Step::Close(1002), "version {version}");
                assert!(out.is_empty());
                assert_eq!(
                    *notes.lock().unwrap(),
                    vec![Note::Violation(ProtocolViolation::UnknownCode)],
                    "version {version}"
                );
            }
        }
    }

    /// Before the `attach` too, a stream form below frame version 3 is a
    /// code outside the table, not a message before the `attach`.
    ///
    /// Mutation: check the frame version after the `attach` check.
    #[test]
    fn a_stream_form_before_the_attach_below_version_3_is_an_unknown_code() {
        for frame in stream_forms() {
            let (mut s, _p, notes) = scanning();
            let (step, out) = send(&mut s, &msg(frame));
            assert_eq!(step, Step::Close(1002));
            assert!(out.is_empty());
            assert_eq!(
                *notes.lock().unwrap(),
                vec![Note::Violation(ProtocolViolation::UnknownCode)]
            );
        }
    }

    /// On a version 3 session, a client `chunk` on stream 0 has the wrong
    /// direction, a `stream_end end` or `busy` is an outcome a receiver does
    /// not send, and a `stream_credit` for a call that is not streaming is
    /// ignored.
    ///
    /// Mutation: accept a client `stream_end busy`.
    #[test]
    fn the_client_stream_forms_on_a_version_3_session() {
        let [chunk, end, credit] = stream_forms();
        let Frame::StreamEnd {
            target,
            envelope,
            correlation,
            stream,
            ..
        } = end
        else {
            unreachable!("the second stream form is a stream_end")
        };
        let busy = Frame::StreamEnd {
            target,
            envelope,
            correlation,
            stream,
            outcome: StreamOutcome::Busy,
        };
        let not_allowed = Some(Note::Violation(ProtocolViolation::OutcomeNotAllowed));
        let cases = [
            (chunk, Some(Note::UnexpectedDirection)),
            (end, not_allowed),
            // `busy` is an admission's outcome, which a receiver does not
            // give.
            (busy, not_allowed),
            (credit, None),
        ];
        for (frame, note) in cases {
            let (mut s, _p, notes) = scanning();
            s.upgraded(FRAME_VERSION_3);
            let (step, _) = send(
                &mut s,
                &attach_msg(FRAME_VERSION_3, 1, [7u8; 32], "ws.test"),
            );
            assert_eq!(step, Step::Continue);
            let (step, out) = send(&mut s, &msg(frame));
            assert!(out.is_empty());
            match note {
                Some(note) => {
                    assert_eq!(step, Step::Close(1002));
                    assert_eq!(*notes.lock().unwrap(), vec![note]);
                }
                None => {
                    assert_eq!(step, Step::Continue);
                    assert!(notes.lock().unwrap().is_empty());
                }
            }
        }
    }

    #[test]
    fn an_attach_must_name_the_frame_version_of_a_version_3_connection() {
        let (mut s, _p, _n) = scanning();
        s.upgraded(FRAME_VERSION_3);
        let (step, out) = send(
            &mut s,
            &attach_msg(FRAME_VERSION_3, 1, [7u8; 32], "ws.test"),
        );
        assert_eq!(step, Step::Continue);
        assert_eq!(
            decode(&out[0]).unwrap(),
            Frame::Attached(AttachOutcome::Accepted)
        );
        let (mut s, _p, _n) = scanning();
        s.upgraded(FRAME_VERSION_3);
        refused(
            &mut s,
            &attach_msg(FRAME_VERSION, 1, [7u8; 32], "ws.test"),
            Reason::FrameVersionUnsupported,
        );
    }

    #[test]
    fn a_publish_from_the_client_closes_with_1002() {
        let (mut s, _p, notes) = scanning();
        open(&mut s);
        let (step, out) = send(
            &mut s,
            &msg(publish(SIGNAL, 0, 1, PublishState::Live(&[1]))),
        );
        assert_eq!(step, Step::Close(1002));
        assert!(out.is_empty());
        assert_eq!(*notes.lock().unwrap(), vec![Note::UnexpectedDirection]);
    }

    /// Every provider-to-consumer form, not only `publish`.
    #[test]
    fn every_provider_to_consumer_form_from_the_client_closes_with_1002() {
        let envelope = Envelope {
            stamp: Timestamp(0),
            seq: 1,
        };
        let frames = [
            Frame::Attached(AttachOutcome::Accepted),
            accepted(SIGNAL),
            Frame::Occurrence {
                target: target(Kind::Event, 2),
                envelope,
                payload: &[1],
            },
            Frame::Response {
                target: target(Kind::Command, 3),
                envelope,
                correlation: 1,
                outcome: ResponseOutcome::Accepted,
            },
        ];
        for frame in frames {
            let (mut s, _p, notes) = scanning();
            open(&mut s);
            let (step, out) = send(&mut s, &msg(frame));
            assert_eq!(step, Step::Close(1002), "{frame:?}");
            assert!(out.is_empty(), "{frame:?}");
            assert_eq!(
                *notes.lock().unwrap(),
                vec![Note::UnexpectedDirection],
                "{frame:?}"
            );
        }
    }

    /// A `block` is a provider-to-consumer form (frame version 2): the
    /// provider never reassembles, so a block from the client is a violation.
    #[test]
    fn a_block_from_the_client_closes_with_1002_and_records_unexpected_direction() {
        let (mut s, _p, notes) = scanning();
        open(&mut s);
        let (step, out) = send(&mut s, &block_last());
        assert_eq!(step, Step::Close(1002));
        assert!(out.is_empty());
        assert_eq!(*notes.lock().unwrap(), vec![Note::UnexpectedDirection]);
    }

    #[test]
    fn a_block_before_attach_closes_with_1002_as_a_message_before_attach() {
        let (mut s, _p, notes) = scanning();
        let (step, out) = send(&mut s, &block_last());
        assert_eq!(step, Step::Close(1002));
        assert!(out.is_empty());
        assert_eq!(*notes.lock().unwrap(), vec![Note::MessageBeforeAttach]);
    }

    /// A `publish` or a `response` with bytes after a header that carries
    /// no payload, which a consumer would discard, is still a
    /// provider-to-consumer form: the server closes with 1002, as for one
    /// without them.
    #[test]
    fn a_discardable_frame_after_attach_closes_with_1002() {
        let mut publish_init = msg(publish(SIGNAL, 0, 0, PublishState::Init));
        publish_init.push(0);
        let mut response_accepted = msg(Frame::Response {
            target: target(Kind::Command, 3),
            envelope: Envelope {
                stamp: Timestamp(0),
                seq: 1,
            },
            correlation: 1,
            outcome: ResponseOutcome::Accepted,
        });
        response_accepted.push(0);
        for m in [publish_init, response_accepted] {
            let (mut s, _p, notes) = scanning();
            open(&mut s);
            let (step, out) = send(&mut s, &m);
            assert_eq!(step, Step::Close(1002), "{m:?}");
            assert!(out.is_empty(), "{m:?}");
            assert_eq!(
                *notes.lock().unwrap(),
                vec![Note::UnexpectedDirection],
                "{m:?}"
            );
        }
    }

    #[test]
    fn an_unsubscribe_of_a_query_is_dropped_and_recorded() {
        let (mut s, _p, notes) = scanning();
        open(&mut s);
        let t = target(Kind::Query, 4);
        let (step, out) = send(&mut s, &msg(Frame::Unsubscribe(t)));
        assert_eq!(step, Step::Continue);
        assert!(out.is_empty());
        assert_eq!(
            *notes.lock().unwrap(),
            vec![Note::KindNotAdmitted { target: t }]
        );
    }

    // -- D-13: signals -------------------------------------------------------

    #[test]
    fn subscribing_a_signal_with_no_publication_answers_then_publishes_init_seq_0() {
        let (mut s, _p, _n) = scanning();
        open(&mut s);
        let (step, out) = send(&mut s, &msg(Frame::Subscribe(SIGNAL)));
        assert_eq!(step, Step::Continue);
        assert_eq!(out.len(), 2);
        assert_eq!(decode(&out[0]).unwrap(), accepted(SIGNAL));
        assert_eq!(
            decode(&out[1]).unwrap(),
            publish(SIGNAL, 0, 0, PublishState::Init)
        );
    }

    #[test]
    fn subscribing_a_published_signal_publishes_live_with_its_bytes_and_stamp() {
        let (mut s, mut p, _n) = scanning();
        open(&mut s);
        p.advance(Duration(250));
        commit(&mut p, &[4, 5, 6]);
        let (_, out) = send(&mut s, &msg(Frame::Subscribe(SIGNAL)));
        assert_eq!(out.len(), 2);
        assert_eq!(decode(&out[0]).unwrap(), accepted(SIGNAL));
        assert_eq!(
            decode(&out[1]).unwrap(),
            publish(SIGNAL, 250, 1, PublishState::Live(&[4, 5, 6]))
        );
    }

    #[test]
    fn a_second_subscribe_is_accepted_and_publishes_nothing_more() {
        let (mut s, mut p, _n) = scanning();
        open(&mut s);
        commit(&mut p, &[1]);
        send(&mut s, &msg(Frame::Subscribe(SIGNAL)));
        let (step, out) = send(&mut s, &msg(Frame::Subscribe(SIGNAL)));
        assert_eq!(step, Step::Continue);
        assert_eq!(out.len(), 1);
        assert_eq!(decode(&out[0]).unwrap(), accepted(SIGNAL));
    }

    /// A `read` of a signal that was never published is answered `Init`
    /// with `seq` 0 and leaves no channel state, so reads of many distinct
    /// keys do not grow the session. A read after a publication then counts
    /// from 1 on that channel.
    #[test]
    fn a_read_answered_init_keeps_no_channel_state() {
        let (mut s, mut p, _n) = scanning();
        open(&mut s);
        for ord in 100..200 {
            let t = target(Kind::Signal, ord);
            let (step, out) = send(&mut s, &msg(Frame::Read(t)));
            assert_eq!(step, Step::Continue);
            assert_eq!(out.len(), 1);
            assert_eq!(
                decode(&out[0]).unwrap(),
                publish(t, 0, 0, PublishState::Init)
            );
        }
        let (_, out) = send(&mut s, &msg(Frame::Read(SIGNAL)));
        assert_eq!(
            decode(&out[0]).unwrap(),
            publish(SIGNAL, 0, 0, PublishState::Init)
        );
        assert_eq!(s.signals.len(), 0);
        commit(&mut p, &[1]);
        let (_, out) = send(&mut s, &msg(Frame::Read(SIGNAL)));
        assert_eq!(
            decode(&out[0]).unwrap(),
            publish(SIGNAL, 0, 1, PublishState::Live(&[1]))
        );
        commit(&mut p, &[2]);
        let (_, out) = send(&mut s, &msg(Frame::Read(SIGNAL)));
        assert_eq!(
            decode(&out[0]).unwrap(),
            publish(SIGNAL, 0, 2, PublishState::Live(&[2]))
        );
        assert_eq!(s.signals.len(), 1);
    }

    #[test]
    fn an_invalidation_is_published_as_invalid_declared_with_no_payload() {
        let (mut s, mut p, _n) = scanning();
        open(&mut s);
        commit(&mut p, &[1]);
        send(&mut s, &msg(Frame::Subscribe(SIGNAL)));
        p.advance(Duration(3));
        p.invalidate(IFACE, Ordinal(1)).unwrap();
        p.commit();
        let (_, out) = tick(&mut s);
        assert_eq!(out.len(), 1);
        assert_eq!(
            decode(&out[0]).unwrap(),
            publish(SIGNAL, 3, 2, PublishState::InvalidDeclared)
        );
    }

    #[test]
    fn a_signal_larger_than_the_first_buffer_is_read_again() {
        // The signal's limit is raised to 4,096 bytes in the member table,
        // which the session applies, and on the loopback, which refuses a
        // value above its member's limit on send.
        let mut t = (*table()).clone();
        assert!(t.set_limit(IFACE, SIGNAL.ord, 4096));
        let (mut s, mut p, _n) = described_with(t, |c| c);
        open(&mut s);
        p.set_limit(SIGNAL.iface, SIGNAL.ord, 4096);
        let value = vec![0xAB; 4096];
        commit(&mut p, &value);
        let (_, out) = send(&mut s, &msg(Frame::Subscribe(SIGNAL)));
        assert_eq!(out.len(), 2);
        assert_eq!(
            decode(&out[1]).unwrap(),
            publish(SIGNAL, 0, 1, PublishState::Live(&value))
        );
    }

    #[test]
    fn a_value_larger_than_the_message_limit_is_recorded_and_not_sent() {
        let notes = Notes::default();
        let rt = Loopback::new(CATALOG);
        let mut p = rt.attach();
        let config = config(&notes)
            .with_max_message_bytes(1024)
            .expect("above the minimum");
        let mut s = Session::new(Scanning(rt), &config);
        open(&mut s);
        let value = vec![1; 2000];
        commit(&mut p, &value);
        let (step, out) = send(&mut s, &msg(Frame::Subscribe(SIGNAL)));
        assert_eq!(step, Step::Continue);
        assert_eq!(out.len(), 1);
        assert_eq!(decode(&out[0]).unwrap(), accepted(SIGNAL));
        assert_eq!(
            *notes.lock().unwrap(),
            vec![Note::ValueTooLarge {
                target: SIGNAL,
                needed: 2000
            }]
        );
        // The signal stays subscribed: a value that fits reaches the client.
        commit(&mut p, &[9]);
        let (_, out) = tick(&mut s);
        assert_eq!(out.len(), 1);
        assert_eq!(
            decode(&out[0]).unwrap(),
            publish(SIGNAL, 0, 1, PublishState::Live(&[9]))
        );
    }

    // -- D-14 and D-24, in both modes ---------------------------------------

    /// Defines one test body as a function generic over the backend and one
    /// `#[test]` per mode calling it.
    macro_rules! both_modes {
        ($name:ident, $scanning:ident, $polling:ident, |$s:ident, $p:ident| $body:block) => {
            fn $name<B: Backend>(mut $s: Session<B>, mut $p: Loopback) {
                let _ = &mut $p;
                $body
            }
            #[test]
            fn $scanning() {
                let (s, p, _n) = scanning();
                $name(s, p);
            }
            #[test]
            fn $polling() {
                let (s, p, _n) = polling();
                $name(s, p);
            }
        };
    }

    both_modes!(
        commit_after_subscribe,
        a_commit_after_subscribe_is_published_on_the_next_tick_scanning,
        a_commit_after_subscribe_is_published_on_the_next_tick_polling,
        |s, p| {
            open(&mut s);
            send(&mut s, &msg(Frame::Subscribe(SIGNAL)));
            let (_, out) = tick(&mut s);
            assert!(out.is_empty());
            p.advance(Duration(7));
            commit(&mut p, &[3]);
            let (step, out) = tick(&mut s);
            assert_eq!(step, Step::Continue);
            assert_eq!(out.len(), 1);
            assert_eq!(
                decode(&out[0]).unwrap(),
                publish(SIGNAL, 7, 1, PublishState::Live(&[3]))
            );
            let (_, out) = tick(&mut s);
            assert!(out.is_empty());
        }
    );

    both_modes!(
        read_does_not_subscribe,
        a_read_publishes_once_and_does_not_subscribe_scanning,
        a_read_publishes_once_and_does_not_subscribe_polling,
        |s, p| {
            open(&mut s);
            commit(&mut p, &[1]);
            let (step, out) = send(&mut s, &msg(Frame::Read(SIGNAL)));
            assert_eq!(step, Step::Continue);
            assert_eq!(out.len(), 1);
            assert_eq!(
                decode(&out[0]).unwrap(),
                publish(SIGNAL, 0, 1, PublishState::Live(&[1]))
            );
            let subscribed = s
                .signals
                .get(&(IFACE, Ordinal(1)))
                .is_some_and(|ch| ch.subscribed);
            assert!(!subscribed);
            commit(&mut p, &[2]);
            let (_, out) = tick(&mut s);
            assert!(out.is_empty());
        }
    );

    both_modes!(
        signal_seq_outlives_subscription,
        a_signal_channel_seq_outlives_its_subscription_scanning,
        a_signal_channel_seq_outlives_its_subscription_polling,
        |s, p| {
            open(&mut s);
            send(&mut s, &msg(Frame::Subscribe(SIGNAL)));
            commit(&mut p, &[1]);
            let (_, out) = tick(&mut s);
            assert_eq!(
                decode(&out[0]).unwrap(),
                publish(SIGNAL, 0, 1, PublishState::Live(&[1]))
            );
            send(&mut s, &msg(Frame::Unsubscribe(SIGNAL)));
            commit(&mut p, &[2]);
            let (_, out) = tick(&mut s);
            assert!(out.is_empty());
            // The counter goes on from 1: the channel's state lasts as long
            // as the session (frame specification §7).
            let (_, out) = send(&mut s, &msg(Frame::Subscribe(SIGNAL)));
            assert_eq!(out.len(), 2);
            assert_eq!(
                decode(&out[1]).unwrap(),
                publish(SIGNAL, 0, 2, PublishState::Live(&[2]))
            );
        }
    );

    /// A `Changed` entry of a signal of a marked interface that the client
    /// did not subscribe is ignored.
    #[test]
    fn a_scan_entry_of_a_signal_that_is_not_subscribed_is_not_published() {
        let (mut s, mut p, _n) = scanning();
        open(&mut s);
        send(&mut s, &msg(Frame::Subscribe(SIGNAL)));
        p.set(IFACE, Ordinal(2), &[2]).unwrap();
        p.commit();
        let (_, out) = tick(&mut s);
        assert!(out.is_empty());
    }

    /// Unsubscribing one signal keeps the interface's mark while a sibling
    /// is still subscribed, so the sibling's changes are still scanned.
    #[test]
    fn the_interface_mark_stays_while_a_sibling_signal_is_subscribed() {
        let (mut s, mut p, _n) = scanning();
        open(&mut s);
        let sibling = target(Kind::Signal, 2);
        send(&mut s, &msg(Frame::Subscribe(SIGNAL)));
        send(&mut s, &msg(Frame::Subscribe(sibling)));
        send(&mut s, &msg(Frame::Unsubscribe(sibling)));
        commit(&mut p, &[5]);
        let (_, out) = tick(&mut s);
        assert_eq!(out.len(), 1);
        assert_eq!(
            decode(&out[0]).unwrap(),
            publish(SIGNAL, 0, 1, PublishState::Live(&[5]))
        );
    }

    both_modes!(
        two_commits_coalesced,
        two_commits_between_ticks_are_coalesced_into_the_newest_scanning,
        two_commits_between_ticks_are_coalesced_into_the_newest_polling,
        |s, p| {
            open(&mut s);
            send(&mut s, &msg(Frame::Subscribe(SIGNAL)));
            commit(&mut p, &[1]);
            commit(&mut p, &[2]);
            let (_, out) = tick(&mut s);
            assert_eq!(out.len(), 1);
            assert_eq!(
                decode(&out[0]).unwrap(),
                publish(SIGNAL, 0, 1, PublishState::Live(&[2]))
            );
        }
    );

    both_modes!(
        unsubscribed_not_published,
        an_unsubscribed_signal_is_not_published_scanning,
        an_unsubscribed_signal_is_not_published_polling,
        |s, p| {
            open(&mut s);
            send(&mut s, &msg(Frame::Subscribe(SIGNAL)));
            let (step, out) = send(&mut s, &msg(Frame::Unsubscribe(SIGNAL)));
            assert_eq!(step, Step::Continue);
            assert!(out.is_empty());
            commit(&mut p, &[1]);
            // Another signal of the interface, never subscribed.
            p.set(IFACE, Ordinal(2), &[2]).unwrap();
            p.commit();
            let (_, out) = tick(&mut s);
            assert!(out.is_empty());
        }
    );

    both_modes!(
        session_seq_from_1,
        session_seq_counts_from_1_per_channel_scanning,
        session_seq_counts_from_1_per_channel_polling,
        |s, p| {
            open(&mut s);
            for i in 1..=5u8 {
                commit(&mut p, &[i]);
            }
            let (_, out) = send(&mut s, &msg(Frame::Subscribe(SIGNAL)));
            assert_eq!(
                decode(&out[1]).unwrap(),
                publish(SIGNAL, 0, 1, PublishState::Live(&[5]))
            );
            commit(&mut p, &[6]);
            let (_, out) = tick(&mut s);
            assert_eq!(
                decode(&out[0]).unwrap(),
                publish(SIGNAL, 0, 2, PublishState::Live(&[6]))
            );
        }
    );

    both_modes!(
        backend_seq_restart,
        a_backend_seq_restart_still_reaches_the_client_scanning,
        a_backend_seq_restart_still_reaches_the_client_polling,
        |s, p| {
            open(&mut s);
            send(&mut s, &msg(Frame::Subscribe(SIGNAL)));
            commit(&mut p, &[1]);
            commit(&mut p, &[2]);
            let (_, out) = tick(&mut s);
            assert_eq!(
                decode(&out[0]).unwrap(),
                publish(SIGNAL, 0, 1, PublishState::Live(&[2]))
            );
            // A new writer on the same store starts its counter again at 1.
            let mut fresh = p.attach();
            drop(p);
            commit(&mut fresh, &[3]);
            let (_, out) = tick(&mut s);
            assert_eq!(out.len(), 1);
            assert_eq!(
                decode(&out[0]).unwrap(),
                publish(SIGNAL, 0, 2, PublishState::Live(&[3]))
            );
        }
    );

    both_modes!(
        read_reuses_seq,
        a_read_of_an_unchanged_signal_reuses_its_session_seq_scanning,
        a_read_of_an_unchanged_signal_reuses_its_session_seq_polling,
        |s, p| {
            open(&mut s);
            commit(&mut p, &[1]);
            let (_, out) = send(&mut s, &msg(Frame::Subscribe(SIGNAL)));
            assert_eq!(
                decode(&out[1]).unwrap(),
                publish(SIGNAL, 0, 1, PublishState::Live(&[1]))
            );
            let (_, out) = send(&mut s, &msg(Frame::Read(SIGNAL)));
            assert_eq!(
                decode(&out[0]).unwrap(),
                publish(SIGNAL, 0, 1, PublishState::Live(&[1]))
            );
            commit(&mut p, &[2]);
            let (_, out) = send(&mut s, &msg(Frame::Read(SIGNAL)));
            assert_eq!(
                decode(&out[0]).unwrap(),
                publish(SIGNAL, 0, 2, PublishState::Live(&[2]))
            );
        }
    );

    /// After a `read` sent a change, the scan still reports it, and the
    /// scanning tick sends it again under the next `seq`.
    #[test]
    fn a_change_a_read_sent_is_sent_again_by_the_scan() {
        let (mut s, mut p, _n) = scanning();
        open(&mut s);
        send(&mut s, &msg(Frame::Subscribe(SIGNAL)));
        commit(&mut p, &[2]);
        send(&mut s, &msg(Frame::Read(SIGNAL)));
        let (_, out) = tick(&mut s);
        assert_eq!(out.len(), 1);
        assert_eq!(
            decode(&out[0]).unwrap(),
            publish(SIGNAL, 0, 2, PublishState::Live(&[2]))
        );
    }

    /// After a `read` sent a change, the polling tick finds the sample equal
    /// to the one sent and sends nothing.
    #[test]
    fn a_change_a_read_sent_is_not_sent_again_by_polling() {
        let (mut s, mut p, _n) = polling();
        open(&mut s);
        send(&mut s, &msg(Frame::Subscribe(SIGNAL)));
        commit(&mut p, &[2]);
        send(&mut s, &msg(Frame::Read(SIGNAL)));
        let (_, out) = tick(&mut s);
        assert!(out.is_empty());
    }

    both_modes!(
        new_writer_reuses_seq,
        a_new_writer_whose_first_commit_reuses_the_last_seq_is_still_published_scanning,
        a_new_writer_whose_first_commit_reuses_the_last_seq_is_still_published_polling,
        |s, p| {
            open(&mut s);
            send(&mut s, &msg(Frame::Subscribe(SIGNAL)));
            commit(&mut p, &[1]);
            let (_, out) = tick(&mut s);
            assert_eq!(
                decode(&out[0]).unwrap(),
                publish(SIGNAL, 0, 1, PublishState::Live(&[1]))
            );
            // The new writer's first commit is backend seq 1 again, under
            // the same stamp: only the bytes differ.
            let mut fresh = p.attach();
            drop(p);
            commit(&mut fresh, &[3]);
            let (_, out) = tick(&mut s);
            assert_eq!(out.len(), 1);
            assert_eq!(
                decode(&out[0]).unwrap(),
                publish(SIGNAL, 0, 2, PublishState::Live(&[3]))
            );
        }
    );

    /// The stamp half of the polling comparison: the same backend `seq`,
    /// provenance and bytes under a later stamp is a change.
    #[test]
    fn polling_publishes_a_new_stamp_under_the_same_seq_and_bytes() {
        let (mut s, mut p, _n) = polling();
        open(&mut s);
        send(&mut s, &msg(Frame::Subscribe(SIGNAL)));
        commit(&mut p, &[1]);
        tick(&mut s);
        let mut fresh = p.attach();
        drop(p);
        fresh.advance(Duration(5));
        commit(&mut fresh, &[1]);
        let (_, out) = tick(&mut s);
        assert_eq!(out.len(), 1);
        assert_eq!(
            decode(&out[0]).unwrap(),
            publish(SIGNAL, 5, 2, PublishState::Live(&[1]))
        );
    }

    /// The backend-`seq` half of the polling comparison: a `touch` committed
    /// with the clock held has the same stamp, provenance and bytes, and a
    /// new backend `seq`, and is a change.
    #[test]
    fn polling_publishes_a_touch_under_the_same_stamp_and_bytes() {
        let (mut s, mut p, _n) = polling();
        open(&mut s);
        send(&mut s, &msg(Frame::Subscribe(SIGNAL)));
        commit(&mut p, &[1]);
        let (_, out) = tick(&mut s);
        assert_eq!(
            decode(&out[0]).unwrap(),
            publish(SIGNAL, 0, 1, PublishState::Live(&[1]))
        );
        p.touch(IFACE, Ordinal(1)).unwrap();
        p.commit();
        let (_, out) = tick(&mut s);
        assert_eq!(out.len(), 1);
        assert_eq!(
            decode(&out[0]).unwrap(),
            publish(SIGNAL, 0, 2, PublishState::Live(&[1]))
        );
    }

    /// A reader whose sample is fixed but for its provenance, which the test
    /// changes from outside. Every other port delegates to a loopback.
    struct Fixed {
        inner: Loopback,
        provenance: Rc<Cell<Provenance>>,
    }

    impl Attached for Fixed {
        fn catalog(&self) -> &CatalogRef {
            self.inner.catalog()
        }
    }

    impl Encoded for Fixed {
        type Encoding = <Loopback as Encoded>::Encoding;
    }

    impl Clock for Fixed {
        fn now(&self) -> Timestamp {
            self.inner.now()
        }
    }

    impl SignalReader for Fixed {
        fn check_with(
            &self,
            _: ridl_rt::contract::InterfaceNo,
            _: ridl_rt::contract::Ordinal,
            _: ridl_rt::port::Check,
        ) {
            // This double receives no payload from a peer.
        }
        fn read(&self, _: InterfaceNo, _: Ordinal, out: &mut [u8]) -> Result<RawSample, ReadError> {
            out[0] = 1;
            Ok(RawSample {
                provenance: self.provenance.get(),
                freshness: Freshness::Unbounded,
                envelope: Envelope {
                    stamp: Timestamp(0),
                    seq: 1,
                },
                len: 1,
            })
        }
    }

    impl EventSource for Fixed {
        fn subscribe(
            &mut self,
            iface: InterfaceNo,
            ords: &[Ordinal],
        ) -> Result<(), SubscribeError> {
            self.inner.subscribe(iface, ords)
        }
        fn unsubscribe(&mut self, iface: InterfaceNo, ords: &[Ordinal]) {
            self.inner.unsubscribe(iface, ords);
        }
        fn next(&mut self, out: &mut [u8]) -> Result<Option<RawOccurrence>, ReadError> {
            self.inner.next(out)
        }
    }

    impl Caller for Fixed {
        fn command(
            &mut self,
            iface: InterfaceNo,
            ord: Ordinal,
            args: &[u8],
            trace: Option<TraceContext>,
        ) -> Result<Correlation, SendError> {
            self.inner.command(iface, ord, args, trace)
        }
        fn query(
            &mut self,
            iface: InterfaceNo,
            ord: Ordinal,
            args: &[u8],
            trace: Option<TraceContext>,
        ) -> Result<Correlation, SendError> {
            self.inner.query(iface, ord, args, trace)
        }
        fn ack(&mut self, c: Correlation) -> Option<Result<(), CallError>> {
            self.inner.ack(c)
        }
        fn reply(
            &mut self,
            c: Correlation,
            out: &mut [u8],
        ) -> Result<Option<Result<usize, CallError>>, ReadError> {
            self.inner.reply(c, out)
        }
        fn forget(&mut self, c: Correlation) {
            self.inner.forget(c);
        }
        fn expire_at(&mut self, c: Correlation, deadline: Timestamp) {
            self.inner.expire_at(c, deadline);
        }
    }

    /// The provenance half of the polling comparison: the same backend
    /// `seq`, stamp and bytes under another provenance is a change.
    #[test]
    fn polling_publishes_a_provenance_change_under_the_same_seq_stamp_and_bytes() {
        let provenance = Rc::new(Cell::new(Provenance::Live));
        let backend = Polling(Fixed {
            inner: Loopback::new(CATALOG),
            provenance: Rc::clone(&provenance),
        });
        let mut s = Session::new(backend, &Config::default());
        open(&mut s);
        let (_, out) = send(&mut s, &msg(Frame::Subscribe(SIGNAL)));
        assert_eq!(
            decode(&out[1]).unwrap(),
            publish(SIGNAL, 0, 1, PublishState::Live(&[1]))
        );
        let (_, out) = tick(&mut s);
        assert!(out.is_empty());
        provenance.set(Provenance::Invalid(Cause::Declared));
        let (_, out) = tick(&mut s);
        assert_eq!(out.len(), 1);
        assert_eq!(
            decode(&out[0]).unwrap(),
            publish(SIGNAL, 0, 2, PublishState::InvalidDeclared)
        );
    }

    /// `Invalid(Detected(_))` never crosses (frame specification §9.6): it
    /// is sent as `InvalidDeclared`, with no payload.
    #[test]
    fn a_detected_invalidity_is_published_as_invalid_declared_with_no_payload() {
        let provenance = Rc::new(Cell::new(Provenance::Invalid(Cause::Detected(
            Detection::Corrupt,
        ))));
        let backend = Polling(Fixed {
            inner: Loopback::new(CATALOG),
            provenance: Rc::clone(&provenance),
        });
        let mut s = Session::new(backend, &Config::default());
        open(&mut s);
        let (_, out) = send(&mut s, &msg(Frame::Subscribe(SIGNAL)));
        assert_eq!(out.len(), 2);
        assert_eq!(
            decode(&out[1]).unwrap(),
            publish(SIGNAL, 0, 1, PublishState::InvalidDeclared)
        );
        assert_eq!(out[1].len(), PUBLISH_HEADER);
    }

    /// One commit of more signals than the scan buffer holds: the buffer
    /// grows and every subscribed one is published.
    #[test]
    fn more_changed_signals_than_the_first_scan_buffer_are_all_published() {
        let (mut s, mut p, _n) = scanning();
        open(&mut s);
        let count = 20u32;
        for ord in 1..=count {
            send(&mut s, &msg(Frame::Subscribe(target(Kind::Signal, ord))));
        }
        for ord in 1..=count {
            p.set(IFACE, Ordinal(ord), &[ord as u8]).unwrap();
        }
        p.commit();
        let (_, out) = tick(&mut s);
        assert_eq!(out.len(), count as usize);
        let mut seen: Vec<u32> = out
            .iter()
            .map(|m| match decode(m).unwrap() {
                Frame::Publish {
                    target,
                    envelope,
                    state: PublishState::Live(bytes),
                } => {
                    assert_eq!(envelope.seq, 1);
                    assert_eq!(bytes, &[target.ord.0 as u8]);
                    target.ord.0
                }
                other => panic!("not a live publish: {other:?}"),
            })
            .collect();
        seen.sort_unstable();
        assert_eq!(seen, (1..=count).collect::<Vec<_>>());
        let (_, out) = tick(&mut s);
        assert!(out.is_empty());
    }

    /// Each attach has every field wrong from one check on, so that the
    /// reason given is the first check's.
    #[test]
    fn the_attach_checks_run_in_the_design_order() {
        let cases = [
            (1, 2, [8u8; 32], "ws.other", Reason::FrameVersionUnsupported),
            (
                FRAME_VERSION,
                2,
                [8u8; 32],
                "ws.other",
                Reason::UnknownCatalog,
            ),
            (
                FRAME_VERSION,
                2,
                [8u8; 32],
                "ws.test",
                Reason::CatalogMismatch,
            ),
            (
                FRAME_VERSION,
                2,
                [7u8; 32],
                "ws.test",
                Reason::EncodingUnsupported,
            ),
        ];
        for (version, encoding, hash, name, reason) in cases {
            let (mut s, _p, _n) = scanning();
            refused(&mut s, &attach_msg(version, encoding, hash, name), reason);
        }
    }

    /// A value too large at subscribe is recorded once, not again by the
    /// polling ticks that read it again.
    #[test]
    fn a_too_large_value_is_recorded_once_across_subscribe_and_polling_ticks() {
        let notes = Notes::default();
        let rt = Loopback::new(CATALOG);
        let mut p = rt.attach();
        let config = config(&notes)
            .with_max_message_bytes(1024)
            .expect("above the minimum");
        let mut s = Session::new(Polling(rt), &config);
        open(&mut s);
        commit(&mut p, &[1; 2000]);
        send(&mut s, &msg(Frame::Subscribe(SIGNAL)));
        tick(&mut s);
        tick(&mut s);
        assert_eq!(
            *notes.lock().unwrap(),
            vec![Note::ValueTooLarge {
                target: SIGNAL,
                needed: 2000
            }]
        );
    }

    /// A value that fits resets the record, so a value too large again
    /// afterwards, of the same size, is recorded again.
    #[test]
    fn a_value_too_large_again_after_one_that_fit_is_recorded_again() {
        let (mut s, mut p, notes) = limited();
        open(&mut s);
        commit(&mut p, &[1; 2000]);
        send(&mut s, &msg(Frame::Subscribe(SIGNAL)));
        commit(&mut p, &[9]);
        let (_, out) = tick(&mut s);
        assert_eq!(out.len(), 1);
        commit(&mut p, &[2; 2000]);
        let (_, out) = tick(&mut s);
        assert!(out.is_empty());
        let too_large = Note::ValueTooLarge {
            target: SIGNAL,
            needed: 2000,
        };
        assert_eq!(*notes.lock().unwrap(), vec![too_large, too_large]);
    }

    #[test]
    fn after_a_close_nothing_more_is_sent_and_the_close_is_repeated() {
        let (mut s, mut p, _n) = scanning();
        open(&mut s);
        send(&mut s, &msg(Frame::Subscribe(SIGNAL)));
        let (step, _) = send(
            &mut s,
            &msg(publish(SIGNAL, 0, 1, PublishState::Live(&[1]))),
        );
        assert_eq!(step, Step::Close(1002));
        let (step, out) = send(&mut s, &msg(Frame::Read(SIGNAL)));
        assert_eq!(step, Step::Close(1002));
        assert!(out.is_empty());
        commit(&mut p, &[2]);
        let (step, out) = tick(&mut s);
        assert_eq!(step, Step::Close(1002));
        assert!(out.is_empty());
    }

    #[test]
    fn after_a_refusal_the_close_is_repeated() {
        let (mut s, _p, _n) = scanning();
        send(&mut s, &attach_msg(FRAME_VERSION, 1, [7u8; 32], "ws.other"));
        let (step, out) = send(&mut s, &attach_msg(FRAME_VERSION, 1, [7u8; 32], "ws.test"));
        assert_eq!(step, Step::Close(1000));
        assert!(out.is_empty());
    }

    // -- D-17: fixed ---------------------------------------------------------

    #[test]
    fn a_read_of_a_fixed_publishes_kind_fixed_seq_0_live() {
        let (mut s, mut p, _n) = scanning();
        open(&mut s);
        p.provision_fixed(IFACE, Ordinal(5), &[0xF1, 0xF2])
            .expect("the loopback stores the fixed");
        p.advance(Duration(11));
        let (step, out) = send(&mut s, &msg(Frame::Read(FIXED)));
        assert_eq!(step, Step::Continue);
        assert_eq!(out.len(), 1);
        assert_eq!(
            decode(&out[0]).unwrap(),
            publish(FIXED, 11, 0, PublishState::Live(&[0xF1, 0xF2]))
        );
    }

    #[test]
    fn a_read_of_an_unprovisioned_fixed_is_unknown_interaction() {
        let (mut s, _p, _n) = scanning();
        open(&mut s);
        let (_, out) = send(&mut s, &msg(Frame::Read(FIXED)));
        assert_eq!(out.len(), 1);
        assert_eq!(decode(&out[0]).unwrap(), unknown(FIXED));
    }

    #[test]
    fn a_read_of_a_fixed_through_polling_is_unknown_interaction() {
        let (mut s, mut p, _n) = polling();
        open(&mut s);
        p.provision_fixed(IFACE, Ordinal(5), &[1])
            .expect("the loopback stores the fixed");
        let (_, out) = send(&mut s, &msg(Frame::Read(FIXED)));
        assert_eq!(out.len(), 1);
        assert_eq!(decode(&out[0]).unwrap(), unknown(FIXED));
    }

    #[test]
    fn a_subscribe_of_a_fixed_is_unknown_interaction() {
        let (mut s, mut p, _n) = scanning();
        open(&mut s);
        p.provision_fixed(IFACE, Ordinal(5), &[1])
            .expect("the loopback stores the fixed");
        let (_, out) = send(&mut s, &msg(Frame::Subscribe(FIXED)));
        assert_eq!(out.len(), 1);
        assert_eq!(decode(&out[0]).unwrap(), unknown(FIXED));
    }

    // -- D-15: events --------------------------------------------------------

    const EVENT: Target = Target {
        kind: Kind::Event,
        iface: IFACE,
        ord: Ordinal(2),
    };
    const EVENT_B: Target = Target {
        kind: Kind::Event,
        iface: IFACE,
        ord: Ordinal(3),
    };

    fn raise(p: &mut Loopback, target: Target, bytes: &[u8]) {
        p.raise(target.iface, target.ord, bytes, None).unwrap();
    }

    fn occurrence(target: Target, stamp: i64, seq: u64, payload: &[u8]) -> Frame<'_> {
        Frame::Occurrence {
            target,
            envelope: Envelope {
                stamp: Timestamp(stamp),
                seq,
            },
            payload,
        }
    }

    #[test]
    fn an_event_subscribe_is_answered_accepted() {
        let (mut s, _p, _n) = scanning();
        open(&mut s);
        let (step, out) = send(&mut s, &msg(Frame::Subscribe(EVENT)));
        assert_eq!(step, Step::Continue);
        assert_eq!(out.len(), 1);
        assert_eq!(decode(&out[0]).unwrap(), accepted(EVENT));
    }

    #[test]
    fn an_occurrence_raised_after_subscribe_is_sent_on_the_next_tick() {
        let (mut s, mut p, _n) = scanning();
        open(&mut s);
        send(&mut s, &msg(Frame::Subscribe(EVENT)));
        p.advance(Duration(9));
        raise(&mut p, EVENT, &[1, 2]);
        let (step, out) = tick(&mut s);
        assert_eq!(step, Step::Continue);
        assert_eq!(out.len(), 1);
        assert_eq!(decode(&out[0]).unwrap(), occurrence(EVENT, 9, 1, &[1, 2]));
        let (_, out) = tick(&mut s);
        assert!(out.is_empty());
    }

    #[test]
    fn an_occurrence_raised_before_subscribe_is_never_sent() {
        let (mut s, mut p, _n) = scanning();
        open(&mut s);
        raise(&mut p, EVENT, &[1]);
        send(&mut s, &msg(Frame::Subscribe(EVENT)));
        let (_, out) = tick(&mut s);
        assert!(out.is_empty());
        // The backend's counter is at 2; the session's starts at 1.
        raise(&mut p, EVENT, &[2]);
        let (_, out) = tick(&mut s);
        assert_eq!(out.len(), 1);
        assert_eq!(decode(&out[0]).unwrap(), occurrence(EVENT, 0, 1, &[2]));
    }

    #[test]
    fn occurrences_keep_their_order_and_count_session_seq_from_1() {
        let (mut s, mut p, _n) = scanning();
        open(&mut s);
        send(&mut s, &msg(Frame::Subscribe(EVENT)));
        send(&mut s, &msg(Frame::Subscribe(EVENT_B)));
        raise(&mut p, EVENT, &[1]);
        raise(&mut p, EVENT_B, &[10]);
        raise(&mut p, EVENT, &[2]);
        raise(&mut p, EVENT, &[3]);
        let (_, out) = tick(&mut s);
        let frames: Vec<Frame<'_>> = out.iter().map(|m| decode(m).unwrap()).collect();
        assert_eq!(
            frames,
            vec![
                occurrence(EVENT, 0, 1, &[1]),
                occurrence(EVENT_B, 0, 1, &[10]),
                occurrence(EVENT, 0, 2, &[2]),
                occurrence(EVENT, 0, 3, &[3]),
            ]
        );
    }

    #[test]
    fn unsubscribe_stops_delivery() {
        let (mut s, mut p, _n) = scanning();
        open(&mut s);
        send(&mut s, &msg(Frame::Subscribe(EVENT)));
        raise(&mut p, EVENT, &[1]);
        let (_, out) = tick(&mut s);
        assert_eq!(out.len(), 1);
        let (step, out) = send(&mut s, &msg(Frame::Unsubscribe(EVENT)));
        assert_eq!(step, Step::Continue);
        assert!(out.is_empty());
        raise(&mut p, EVENT, &[2]);
        let (_, out) = tick(&mut s);
        assert!(out.is_empty());
        // The channel's session counter outlives the subscription.
        send(&mut s, &msg(Frame::Subscribe(EVENT)));
        raise(&mut p, EVENT, &[3]);
        let (_, out) = tick(&mut s);
        assert_eq!(out.len(), 1);
        assert_eq!(decode(&out[0]).unwrap(), occurrence(EVENT, 0, 2, &[3]));
    }

    #[test]
    fn a_large_occurrence_is_read_again() {
        // As in `a_signal_larger_than_the_first_buffer_is_read_again`: the
        // event's limit is raised in the table and on the loopback.
        let mut t = (*table()).clone();
        assert!(t.set_limit(IFACE, EVENT.ord, 4096));
        let (mut s, mut p, _n) = described_with(t, |c| c);
        open(&mut s);
        send(&mut s, &msg(Frame::Subscribe(EVENT)));
        p.set_limit(EVENT.iface, EVENT.ord, 4096);
        let value = vec![0xCD; 4096];
        raise(&mut p, EVENT, &value);
        let (_, out) = tick(&mut s);
        assert_eq!(out.len(), 1);
        assert_eq!(decode(&out[0]).unwrap(), occurrence(EVENT, 0, 1, &value));
    }

    /// An occurrence that does not fit one message is recorded and dropped,
    /// and the ones behind it in the queue still reach the client. The
    /// channel's `seq` advances for the dropped one, so the client sees the
    /// gap.
    #[test]
    fn an_occurrence_larger_than_the_message_limit_is_recorded_and_not_sent() {
        let notes = Notes::default();
        let rt = Loopback::new(CATALOG);
        let mut p = rt.attach();
        let config = config(&notes)
            .with_max_message_bytes(1024)
            .expect("above the minimum");
        let mut s = Session::new(Scanning(rt), &config);
        open(&mut s);
        send(&mut s, &msg(Frame::Subscribe(EVENT)));
        raise(&mut p, EVENT, &[1; 2000]);
        raise(&mut p, EVENT, &[1]);
        let (step, out) = tick(&mut s);
        assert_eq!(step, Step::Continue);
        assert_eq!(out.len(), 1);
        assert_eq!(decode(&out[0]).unwrap(), occurrence(EVENT, 0, 2, &[1]));
        assert_eq!(
            *notes.lock().unwrap(),
            vec![Note::ValueTooLarge {
                target: EVENT,
                needed: 2000
            }]
        );
    }

    /// An event raised to 65,280 bytes is sent as one `occurrence` when the
    /// message limit carries it, well above the default message limit.
    ///
    /// Mutation: take the smaller of the message limit and 16,164 for the
    /// occurrence cap.
    #[test]
    fn an_occurrence_above_the_default_message_limit_is_sent_whole_under_a_raised_limit() {
        let mut t = (*table()).clone();
        assert!(t.set_limit(IFACE, EVENT.ord, 65_280));
        let (mut s, mut p, notes) = described_with(t, |c| {
            c.with_max_message_bytes(crate::frame::MAX_MESSAGE_LIMIT)
                .unwrap()
        });
        open(&mut s);
        send(&mut s, &msg(Frame::Subscribe(EVENT)));
        p.set_limit(EVENT.iface, EVENT.ord, 65_280);
        let value = vec![0x5A; 40_000];
        raise(&mut p, EVENT, &value);
        let (_, out) = tick(&mut s);
        assert_eq!(out.len(), 1);
        assert_eq!(decode(&out[0]).unwrap(), occurrence(EVENT, 0, 1, &value));
        assert!(notes.lock().unwrap().is_empty());
    }

    // -- Bounded work per tick ------------------------------------------------

    /// The sequence numbers of the occurrences in `out`, in order.
    fn occurrence_seqs(out: &[Vec<u8>]) -> Vec<u64> {
        out.iter()
            .map(|m| match decode(m).unwrap() {
                Frame::Occurrence { envelope, .. } => envelope.seq,
                other => panic!("not an occurrence: {other:?}"),
            })
            .collect()
    }

    #[test]
    fn a_tick_sends_at_most_64_occurrences_and_the_rest_on_the_next_tick() {
        let (mut s, mut p, _n) = scanning();
        open(&mut s);
        send(&mut s, &msg(Frame::Subscribe(EVENT)));
        for i in 0..100u8 {
            raise(&mut p, EVENT, &[i]);
        }
        let (step, out) = tick(&mut s);
        assert_eq!(step, Step::Continue);
        assert_eq!(occurrence_seqs(&out), (1..=64).collect::<Vec<_>>());
        let (_, out) = tick(&mut s);
        assert_eq!(occurrence_seqs(&out), (65..=100).collect::<Vec<_>>());
        let (_, out) = tick(&mut s);
        assert!(out.is_empty());
    }

    /// Two occurrences whose frames total exactly the message limit stop the
    /// tick: the limit is reached, so the third waits.
    #[test]
    fn a_tick_stops_draining_once_it_has_sent_a_message_limit_of_occurrences() {
        let (mut s, mut p, _n) = limited();
        open(&mut s);
        send(&mut s, &msg(Frame::Subscribe(EVENT)));
        let header = occurrence(EVENT, 0, 0, &[]).encoded_len();
        let first = occurrence_cap() / 2;
        let second = LIMIT - (header + first) - header;
        raise(&mut p, EVENT, &vec![1; first]);
        raise(&mut p, EVENT, &vec![2; second]);
        raise(&mut p, EVENT, &[3]);
        let (_, out) = tick(&mut s);
        assert_eq!(occurrence_seqs(&out), vec![1, 2]);
        assert_eq!(out[0].len() + out[1].len(), LIMIT);
        let (_, out) = tick(&mut s);
        assert_eq!(occurrence_seqs(&out), vec![3]);
        let (_, out) = tick(&mut s);
        assert!(out.is_empty());
    }

    /// A dropped occurrence counts against the budget of 64 as a read one
    /// does, so a provider that raises oversized occurrences cannot hold the
    /// tick either.
    #[test]
    fn a_dropped_occurrence_counts_against_the_budget_of_a_tick() {
        let (mut s, mut p, notes) = limited();
        open(&mut s);
        send(&mut s, &msg(Frame::Subscribe(EVENT)));
        for _ in 0..100 {
            raise(&mut p, EVENT, &[1; 2000]);
        }
        raise(&mut p, EVENT, &[9]);
        let (_, out) = tick(&mut s);
        assert!(out.is_empty());
        assert_eq!(notes.lock().unwrap().len(), 64);
        let (_, out) = tick(&mut s);
        assert_eq!(occurrence_seqs(&out), vec![101]);
        assert_eq!(notes.lock().unwrap().len(), 100);
    }

    /// One tick with a changed signal, a waiting occurrence and a settled
    /// call sends them in that order.
    #[test]
    fn a_tick_sends_signals_then_occurrences_then_responses() {
        let (mut s, mut p, _n) = scanning();
        open(&mut s);
        send(&mut s, &msg(Frame::Subscribe(SIGNAL)));
        send(&mut s, &msg(Frame::Subscribe(EVENT)));
        let (_, out) = send(&mut s, &request(COMMAND, 1, &[]));
        assert!(out.is_empty());
        let c = claim(&mut p, COMMAND);
        p.settle(c.id, Ok(&[])).unwrap();
        raise(&mut p, EVENT, &[2]);
        commit(&mut p, &[1]);
        let (_, out) = tick(&mut s);
        let frames: Vec<Frame<'_>> = out.iter().map(|m| decode(m).unwrap()).collect();
        assert_eq!(
            frames,
            vec![
                publish(SIGNAL, 0, 1, PublishState::Live(&[1])),
                occurrence(EVENT, 0, 1, &[2]),
                response(COMMAND, 0, 1, 1, ResponseOutcome::Accepted),
            ]
        );
    }

    /// A scanning backend that counts its `scan` calls and, when asked,
    /// reports the first changed entry twice.
    struct Counted {
        inner: Loopback,
        scans: Cell<usize>,
        duplicate: bool,
    }

    impl Backend for Counted {
        type Ports = Loopback;

        fn ports(&mut self) -> &mut Loopback {
            &mut self.inner
        }

        fn scannable(&self) -> Option<&dyn ScannableSignals> {
            Some(self)
        }
    }

    impl Attached for Counted {
        fn catalog(&self) -> &CatalogRef {
            self.inner.catalog()
        }
    }

    impl SignalReader for Counted {
        fn check_with(
            &self,
            _: ridl_rt::contract::InterfaceNo,
            _: ridl_rt::contract::Ordinal,
            _: ridl_rt::port::Check,
        ) {
            // This double receives no payload from a peer.
        }
        fn read(
            &self,
            iface: InterfaceNo,
            ord: Ordinal,
            out: &mut [u8],
        ) -> Result<RawSample, ReadError> {
            self.inner.read(iface, ord, out)
        }
    }

    impl ScannableSignals for Counted {
        fn generation(&self, iface: InterfaceNo) -> u64 {
            self.inner.generation(iface)
        }

        fn scan(&self, marks: &mut [Watermark], out: &mut [Changed]) -> usize {
            self.scans.set(self.scans.get() + 1);
            let n = self.inner.scan(marks, out);
            if self.duplicate && n > 0 && n < out.len() {
                out[n] = out[0];
                return n + 1;
            }
            n
        }
    }

    fn counted(duplicate: bool) -> (Session<Counted>, Loopback) {
        let rt = Loopback::new(CATALOG);
        let provider = rt.attach();
        let backend = Counted {
            inner: rt,
            scans: Cell::new(0),
            duplicate,
        };
        (Session::new(backend, &Config::default()), provider)
    }

    #[test]
    fn a_tick_scans_once_when_the_scan_buffer_holds_the_changes() {
        let (mut s, mut p) = counted(false);
        open(&mut s);
        send(&mut s, &msg(Frame::Subscribe(SIGNAL)));
        commit(&mut p, &[1]);
        s.backend.scans.set(0);
        let (_, out) = tick(&mut s);
        assert_eq!(out.len(), 1);
        assert_eq!(s.backend.scans.get(), 1);
        let (_, out) = tick(&mut s);
        assert!(out.is_empty());
        assert_eq!(s.backend.scans.get(), 2);
    }

    #[test]
    fn a_key_a_scan_reports_twice_is_published_once_per_tick() {
        let (mut s, mut p) = counted(true);
        open(&mut s);
        send(&mut s, &msg(Frame::Subscribe(SIGNAL)));
        commit(&mut p, &[1]);
        let (_, out) = tick(&mut s);
        assert_eq!(out.len(), 1);
        assert_eq!(
            decode(&out[0]).unwrap(),
            publish(SIGNAL, 0, 1, PublishState::Live(&[1]))
        );
    }

    // -- D-16: calls ---------------------------------------------------------

    const COMMAND: Target = Target {
        kind: Kind::Command,
        iface: IFACE,
        ord: Ordinal(3),
    };
    const QUERY: Target = Target {
        kind: Kind::Query,
        iface: IFACE,
        ord: Ordinal(4),
    };

    fn request(target: Target, seq: u64, payload: &[u8]) -> Vec<u8> {
        request_at(target, seq, 0, payload)
    }

    /// The same, with the request stamped at `stamp`.
    fn request_at(target: Target, seq: u64, stamp: i64, payload: &[u8]) -> Vec<u8> {
        msg(Frame::Request {
            target,
            envelope: Envelope {
                stamp: Timestamp(stamp),
                seq,
            },
            payload,
        })
    }

    fn response(
        target: Target,
        stamp: i64,
        seq: u64,
        correlation: u64,
        outcome: ResponseOutcome<'_>,
    ) -> Frame<'_> {
        Frame::Response {
            target,
            envelope: Envelope {
                stamp: Timestamp(stamp),
                seq,
            },
            correlation,
            outcome,
        }
    }

    /// Makes the provider serve the member and takes the next claim on it.
    fn claim(p: &mut Loopback, target: Target) -> Claim {
        p.serve(target.iface, &[target.ord]).unwrap();
        let mut buf = [0; 64];
        p.next_claim(&mut buf)
            .expect("a claim is waiting")
            .expect("a claim is waiting")
    }

    /// Sends a request, settles it on the provider, and returns the frames
    /// of the next tick.
    fn settled<B: Backend>(
        s: &mut Session<B>,
        p: &mut Loopback,
        target: Target,
        seq: u64,
        outcome: Result<&[u8], CallError>,
    ) -> Vec<Vec<u8>> {
        let (_, out) = send(s, &request(target, seq, &[7]));
        assert!(out.is_empty());
        let c = claim(p, target);
        p.settle(c.id, outcome).unwrap();
        tick(s).1
    }

    #[test]
    fn a_command_request_is_answered_accepted_with_the_client_seq_as_correlation() {
        let (mut s, mut p, _n) = scanning();
        open(&mut s);
        let (step, out) = send(&mut s, &request(COMMAND, 5, &[1, 2]));
        assert_eq!(step, Step::Continue);
        assert!(out.is_empty());
        // Nothing is settled yet: the tick sends nothing.
        let (_, out) = tick(&mut s);
        assert!(out.is_empty());
        let c = claim(&mut p, COMMAND);
        assert_eq!((c.iface, c.ord, c.len), (IFACE, Ordinal(3), 2));
        assert_eq!(c.trace, None);
        p.settle(c.id, Ok(&[])).unwrap();
        p.advance(Duration(40));
        let (step, out) = tick(&mut s);
        assert_eq!(step, Step::Continue);
        assert_eq!(out.len(), 1);
        assert_eq!(
            decode(&out[0]).unwrap(),
            response(COMMAND, 40, 1, 5, ResponseOutcome::Accepted)
        );
        let (_, out) = tick(&mut s);
        assert!(out.is_empty());
    }

    #[test]
    fn a_query_request_is_answered_reply_with_the_reply_bytes() {
        let (mut s, mut p, _n) = scanning();
        open(&mut s);
        let out = settled(&mut s, &mut p, QUERY, 1, Ok(&[8, 9]));
        assert_eq!(out.len(), 1);
        assert_eq!(
            decode(&out[0]).unwrap(),
            response(QUERY, 0, 1, 1, ResponseOutcome::Reply(&[8, 9]))
        );
    }

    #[test]
    fn a_contract_settlement_crosses_as_contract_with_its_rule() {
        let (mut s, mut p, _n) = scanning();
        open(&mut s);
        let violation = Contract::InvalidValue(Violation {
            type_name: Some("Speed"),
            rule: Rule::Range,
        });
        let out = settled(
            &mut s,
            &mut p,
            QUERY,
            1,
            Err(CallError::Contract(violation)),
        );
        assert_eq!(out.len(), 1);
        assert_eq!(
            decode(&out[0]).unwrap(),
            response(
                QUERY,
                0,
                1,
                1,
                ResponseOutcome::Contract(Contract::InvalidValue(Violation {
                    type_name: None,
                    rule: Rule::Range,
                }))
            )
        );
    }

    #[test]
    fn a_utf8_violation_is_carried_from_version_3_only() {
        for version in [FRAME_VERSION_3, 2] {
            let (mut s, mut p, notes) = scanning();
            s.upgraded(version);
            let (step, out) = send(&mut s, &attach_msg(version, 1, [7u8; 32], "ws.test"));
            assert_eq!(step, Step::Continue);
            assert_eq!(out.len(), 1);
            assert_eq!(
                decode(&out[0]),
                Ok(Frame::Attached(AttachOutcome::Accepted))
            );
            let violation = Contract::InvalidValue(Violation {
                type_name: Some("Text"),
                rule: Rule::Utf8,
            });
            let out = settled(
                &mut s,
                &mut p,
                QUERY,
                1,
                Err(CallError::Contract(violation)),
            );
            assert_eq!(out.len(), 1, "version {version}");
            let (outcome, expected_notes) = if version == FRAME_VERSION_3 {
                assert_eq!(out[0][35], 7);
                (
                    ResponseOutcome::Contract(Contract::InvalidValue(Violation {
                        type_name: None,
                        rule: Rule::Utf8,
                    })),
                    vec![],
                )
            } else {
                (
                    ResponseOutcome::Corrupt,
                    vec![Note::RuleNotCarried { target: QUERY }],
                )
            };
            assert_eq!(
                decode(&out[0]),
                Ok(response(QUERY, 0, 1, 1, outcome)),
                "version {version}"
            );
            assert_eq!(*notes.lock().unwrap(), expected_notes, "version {version}");
        }
    }

    #[test]
    fn a_corrupt_settlement_crosses_as_corrupt() {
        let (mut s, mut p, _n) = scanning();
        open(&mut s);
        let out = settled(
            &mut s,
            &mut p,
            COMMAND,
            1,
            Err(CallError::Transport(Transport::Corrupt)),
        );
        assert_eq!(out.len(), 1);
        assert_eq!(
            decode(&out[0]).unwrap(),
            response(COMMAND, 0, 1, 1, ResponseOutcome::Corrupt)
        );
    }

    #[test]
    fn a_busy_settlement_crosses_as_busy() {
        let (mut s, mut p, _n) = scanning();
        open(&mut s);
        let out = settled(
            &mut s,
            &mut p,
            QUERY,
            1,
            Err(CallError::Transport(Transport::Busy)),
        );
        assert_eq!(out.len(), 1);
        assert_eq!(
            decode(&out[0]).unwrap(),
            response(QUERY, 0, 1, 1, ResponseOutcome::Busy)
        );
    }

    /// Sends `count` command requests from `first_seq` and returns the frames
    /// they drew.
    fn send_commands<B: Backend>(s: &mut Session<B>, first_seq: u64, count: u64) -> Vec<Vec<u8>> {
        let mut all = Vec::new();
        for seq in first_seq..first_seq + count {
            let (step, out) = send(s, &request(COMMAND, seq, &[]));
            assert_eq!(step, Step::Continue);
            all.extend(out);
        }
        all
    }

    /// A timeout settlement sends nothing, and the call is forgotten on the
    /// backend: its slot takes a new call.
    #[test]
    fn a_timeout_settlement_sends_nothing_and_frees_the_slot() {
        let (mut s, mut p, _n) = scanning();
        open(&mut s);
        let out = settled(
            &mut s,
            &mut p,
            COMMAND,
            1,
            Err(CallError::Transport(Transport::Timeout)),
        );
        assert!(out.is_empty());
        assert!(send_commands(&mut s, 2, Loopback::SLOTS as u64).is_empty());
    }

    #[test]
    fn a_full_call_table_answers_busy_at_once() {
        let (mut s, _p, _n) = scanning();
        open(&mut s);
        assert!(send_commands(&mut s, 1, Loopback::SLOTS as u64).is_empty());
        let (step, out) = send(&mut s, &request(COMMAND, 17, &[]));
        assert_eq!(step, Step::Continue);
        assert_eq!(out.len(), 1);
        assert_eq!(
            decode(&out[0]).unwrap(),
            response(COMMAND, 0, 1, 17, ResponseOutcome::Busy)
        );
    }

    #[test]
    fn response_seq_counts_from_1_per_session() {
        let (mut s, mut p, _n) = scanning();
        open(&mut s);
        let out = settled(&mut s, &mut p, COMMAND, 1, Ok(&[]));
        assert_eq!(
            decode(&out[0]).unwrap(),
            response(COMMAND, 0, 1, 1, ResponseOutcome::Accepted)
        );
        let out = settled(&mut s, &mut p, QUERY, 2, Ok(&[]));
        assert_eq!(
            decode(&out[0]).unwrap(),
            response(QUERY, 0, 2, 2, ResponseOutcome::Reply(&[]))
        );
    }

    #[test]
    fn a_duplicate_seq_in_flight_is_not_sent_again() {
        let (mut s, mut p, notes) = scanning();
        open(&mut s);
        send(&mut s, &request(COMMAND, 1, &[]));
        let (step, out) = send(&mut s, &request(COMMAND, 1, &[]));
        assert_eq!(step, Step::Continue);
        assert!(out.is_empty());
        assert_eq!(
            *notes.lock().unwrap(),
            vec![Note::DuplicateDropped { seq: 1 }]
        );
        claim(&mut p, COMMAND);
        let mut buf = [0; 64];
        assert_eq!(p.next_claim(&mut buf).unwrap(), None);
    }

    #[test]
    fn a_duplicate_seq_already_settled_gets_the_same_response_again() {
        let (mut s, mut p, notes) = scanning();
        open(&mut s);
        let out = settled(&mut s, &mut p, QUERY, 1, Ok(&[3]));
        assert_eq!(out.len(), 1);
        p.advance(Duration(50));
        let (step, again) = send(&mut s, &request(QUERY, 1, &[7]));
        assert_eq!(step, Step::Continue);
        // The same bytes: the same response seq and stamp as the first time.
        assert_eq!(again, out);
        assert!(notes.lock().unwrap().is_empty());
        // The repeat did not advance the response counter.
        let out = settled(&mut s, &mut p, QUERY, 2, Ok(&[]));
        assert_eq!(
            decode(&out[0]).unwrap(),
            response(QUERY, 50, 2, 2, ResponseOutcome::Reply(&[]))
        );
    }

    #[test]
    fn an_older_unknown_seq_is_recorded_and_dropped() {
        let (mut s, mut p, notes) = scanning();
        open(&mut s);
        send(&mut s, &request(COMMAND, 5, &[5]));
        let (step, out) = send(&mut s, &request(COMMAND, 3, &[3]));
        assert_eq!(step, Step::Continue);
        assert!(out.is_empty());
        assert_eq!(
            *notes.lock().unwrap(),
            vec![Note::DuplicateDropped { seq: 3 }]
        );
        // The one call the provider sees is the first: the loopback stamps
        // its own caller `seq` on a claim, so the arguments identify it.
        p.serve(IFACE, &[Ordinal(3)]).unwrap();
        let mut buf = [0; 64];
        let c = p.next_claim(&mut buf).unwrap().expect("the first call");
        assert_eq!(&buf[..c.len], &[5]);
        assert_eq!(p.next_claim(&mut buf).unwrap(), None);
    }

    /// Sixty-five responses settled at once, through requests of a kind the
    /// form does not admit: the first leaves the retention, the second stays.
    #[test]
    fn the_retention_of_settled_responses_holds_the_last_64() {
        let (mut s, _p, notes) = scanning();
        open(&mut s);
        let mut responses = Vec::new();
        for seq in 1..=65 {
            let (_, out) = send(&mut s, &request(SIGNAL, seq, &[]));
            assert_eq!(out.len(), 1);
            responses.push(out.into_iter().next().unwrap());
        }
        let (_, out) = send(&mut s, &request(SIGNAL, 1, &[]));
        assert!(out.is_empty());
        assert_eq!(
            *notes.lock().unwrap(),
            vec![Note::DuplicateDropped { seq: 1 }]
        );
        let (_, out) = send(&mut s, &request(SIGNAL, 2, &[]));
        assert_eq!(out, vec![responses[1].clone()]);
    }

    #[test]
    fn a_call_unsettled_after_call_abandon_after_is_forgotten_and_answered_nothing() {
        let (mut s, _p, notes) = scanning();
        open(&mut s);
        let t0 = now();
        let mut out = Vec::new();
        assert_eq!(
            s.on_message(&request(COMMAND, 1, &[]), t0, &mut out),
            Step::Continue
        );
        let after = Config::default().call_abandon_after;
        assert_eq!(
            s.tick(t0 + after - std::time::Duration::from_secs(1), &mut out),
            Step::Continue
        );
        assert!(out.is_empty());
        assert!(notes.lock().unwrap().is_empty());
        assert_eq!(s.tick(t0 + after, &mut out), Step::Continue);
        assert!(out.is_empty());
        assert_eq!(*notes.lock().unwrap(), vec![Note::CallAbandoned { seq: 1 }]);
        // The loopback slot is free again: a full table's worth of new calls
        // is accepted.
        assert!(send_commands(&mut s, 2, Loopback::SLOTS as u64).is_empty());
    }

    /// A reply that does not fit one message is answered `corrupt` and
    /// recorded, and the call is forgotten: its slot takes a new call.
    #[test]
    fn a_reply_larger_than_the_message_limit_is_answered_corrupt_and_recorded() {
        let notes = Notes::default();
        let rt = Loopback::new(CATALOG);
        let mut p = rt.attach();
        let config = config(&notes)
            .with_max_message_bytes(1024)
            .expect("above the minimum");
        let mut s = Session::new(Scanning(rt), &config);
        open(&mut s);
        let out = settled(&mut s, &mut p, QUERY, 1, Ok(&[1; 2000]));
        assert_eq!(out.len(), 1);
        assert_eq!(
            decode(&out[0]).unwrap(),
            response(QUERY, 0, 1, 1, ResponseOutcome::Corrupt)
        );
        assert_eq!(
            *notes.lock().unwrap(),
            vec![Note::ValueTooLarge {
                target: QUERY,
                needed: 2000
            }]
        );
        assert!(send_commands(&mut s, 2, Loopback::SLOTS as u64).is_empty());
    }

    // -- The message limit holds whatever the buffer has grown to -----------

    const LIMIT: usize = 1024;

    /// A session over a scanning loopback under [`LIMIT`].
    fn limited() -> (Session<Scanning<Loopback>>, Loopback, Notes) {
        let notes = Notes::default();
        let rt = Loopback::new(CATALOG);
        let p = rt.attach();
        let config = config(&notes)
            .with_max_message_bytes(LIMIT)
            .expect("above the minimum");
        (Session::new(Scanning(rt), &config), p, notes)
    }

    /// The largest payload `frame` may carry under [`LIMIT`], with `frame`
    /// built with an empty payload.
    fn cap(frame: Frame<'_>) -> usize {
        LIMIT - frame.encoded_len()
    }

    fn signal_cap() -> usize {
        cap(publish(SIGNAL, 0, 0, PublishState::Live(&[])))
    }

    fn occurrence_cap() -> usize {
        cap(occurrence(EVENT, 0, 0, &[]))
    }

    fn reply_cap() -> usize {
        cap(response(QUERY, 0, 0, 0, ResponseOutcome::Reply(&[])))
    }

    fn assert_within_limit(out: &[Vec<u8>]) {
        for m in out {
            assert!(m.len() <= LIMIT, "a frame of {} bytes", m.len());
        }
    }

    /// Drains one oversized occurrence, which grows nothing the later reads
    /// can use, and then an occurrence of the cap, which fills the buffer to
    /// one byte above the signal cap.
    fn grow_by_occurrences(s: &mut Session<Scanning<Loopback>>, p: &mut Loopback) {
        send(s, &msg(Frame::Subscribe(EVENT)));
        raise(p, EVENT, &[1; 2000]);
        raise(p, EVENT, &vec![2; occurrence_cap()]);
        let (_, out) = tick(s);
        assert_eq!(out.len(), 1);
        assert_within_limit(&out);
    }

    #[test]
    fn a_signal_is_capped_after_the_buffer_grew_on_occurrences() {
        let (mut s, mut p, notes) = limited();
        open(&mut s);
        grow_by_occurrences(&mut s, &mut p);
        // One byte over the signal cap, and inside the buffer's size.
        commit(&mut p, &vec![3; signal_cap() + 1]);
        let (_, out) = send(&mut s, &msg(Frame::Subscribe(SIGNAL)));
        assert_eq!(out.len(), 1);
        assert_eq!(decode(&out[0]).unwrap(), accepted(SIGNAL));
        assert!(notes.lock().unwrap().contains(&Note::ValueTooLarge {
            target: SIGNAL,
            needed: signal_cap() + 1
        }));
        commit(&mut p, &vec![4; signal_cap()]);
        let (_, out) = tick(&mut s);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].len(), LIMIT);
        assert_within_limit(&out);
    }

    #[test]
    fn an_occurrence_is_capped_after_the_buffer_grew_on_an_occurrence() {
        let (mut s, mut p, notes) = limited();
        open(&mut s);
        grow_by_occurrences(&mut s, &mut p);
        raise(&mut p, EVENT, &vec![3; occurrence_cap() + 1]);
        raise(&mut p, EVENT, &vec![4; occurrence_cap()]);
        let (_, out) = tick(&mut s);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].len(), LIMIT);
        assert_eq!(
            decode(&out[0]).unwrap(),
            occurrence(EVENT, 0, 4, &vec![4; occurrence_cap()])
        );
        assert!(notes.lock().unwrap().contains(&Note::ValueTooLarge {
            target: EVENT,
            needed: occurrence_cap() + 1
        }));
    }

    /// A message limit of 1,024 bytes is below one block message, so it also
    /// pins the rule for such a limit: a `fixed` is read up to what one
    /// `publish` carries, and a larger one is not sent.
    #[test]
    fn a_fixed_is_capped_after_the_buffer_grew_on_occurrences() {
        let (mut s, mut p, notes) = limited();
        open(&mut s);
        grow_by_occurrences(&mut s, &mut p);
        p.provision_fixed(IFACE, Ordinal(5), &vec![3; signal_cap() + 1])
            .expect("the loopback stores the fixed");
        let (_, out) = send(&mut s, &msg(Frame::Read(FIXED)));
        assert_eq!(out.len(), 1);
        assert_eq!(decode(&out[0]).unwrap(), unknown(FIXED));
        assert!(notes.lock().unwrap().contains(&Note::ValueTooLarge {
            target: FIXED,
            needed: signal_cap() + 1
        }));
        p.provision_fixed(IFACE, Ordinal(5), &vec![4; signal_cap()])
            .expect("the loopback stores the fixed");
        let (_, out) = send(&mut s, &msg(Frame::Read(FIXED)));
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].len(), LIMIT);
    }

    /// The review's probe: a 2000-byte occurrence, then a 1500-byte reply.
    #[test]
    fn a_reply_is_capped_after_the_buffer_grew_on_occurrences() {
        let (mut s, mut p, notes) = limited();
        open(&mut s);
        grow_by_occurrences(&mut s, &mut p);
        let out = settled(&mut s, &mut p, QUERY, 1, Ok(&[1; 1500]));
        assert_eq!(out.len(), 1);
        assert_eq!(
            decode(&out[0]).unwrap(),
            response(QUERY, 0, 1, 1, ResponseOutcome::Corrupt)
        );
        assert!(notes.lock().unwrap().contains(&Note::ValueTooLarge {
            target: QUERY,
            needed: 1500
        }));
    }

    /// The reply cap is below the signal cap: after a signal of the signal
    /// cap, a reply one byte over its own cap fits the buffer and is still
    /// not sent; the call is answered `corrupt`.
    #[test]
    fn a_reply_one_byte_over_its_cap_is_not_sent_after_a_full_size_signal() {
        let (mut s, mut p, notes) = limited();
        open(&mut s);
        commit(&mut p, &vec![1; signal_cap()]);
        let (_, out) = send(&mut s, &msg(Frame::Subscribe(SIGNAL)));
        assert_eq!(out.len(), 2);
        assert_within_limit(&out);
        let out = settled(&mut s, &mut p, QUERY, 1, Ok(&vec![2; reply_cap() + 1]));
        assert_eq!(out.len(), 1);
        assert_eq!(
            decode(&out[0]).unwrap(),
            response(QUERY, 0, 1, 1, ResponseOutcome::Corrupt)
        );
        assert_eq!(
            *notes.lock().unwrap(),
            vec![Note::ValueTooLarge {
                target: QUERY,
                needed: reply_cap() + 1
            }]
        );
        let out = settled(&mut s, &mut p, QUERY, 2, Ok(&vec![3; reply_cap()]));
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].len(), LIMIT);
    }

    // -- The cap boundaries, above the first buffer ---------------------------

    /// A limit above the first buffer, so that a value at the cap is first
    /// reported as `Short` and the comparison with the cap decides.
    const ROOMY_LIMIT: usize = 4096;

    fn roomy() -> (Session<Described<Scanning<Loopback>>>, Loopback, Notes) {
        // The default ceiling of a signal and an event is below
        // `ROOMY_LIMIT`, so the table raises both to it, and the loopback,
        // which refuses a value above its member's limit on send, is given
        // the same raise: the session's message cap is what these tests
        // observe.
        let mut t = (*table()).clone();
        assert!(t.set_limit(IFACE, SIGNAL.ord, ROOMY_LIMIT as u32));
        assert!(t.set_limit(IFACE, EVENT.ord, ROOMY_LIMIT as u32));
        let (s, mut p, notes) = described_with(t, |c| {
            c.with_max_message_bytes(ROOMY_LIMIT)
                .expect("above the minimum")
        });
        p.set_limit(SIGNAL.iface, SIGNAL.ord, ROOMY_LIMIT);
        p.set_limit(EVENT.iface, EVENT.ord, ROOMY_LIMIT);
        (s, p, notes)
    }

    fn roomy_cap(frame: Frame<'_>) -> usize {
        ROOMY_LIMIT - frame.encoded_len()
    }

    #[test]
    fn a_signal_of_exactly_the_cap_is_sent_and_one_byte_more_is_not() {
        let (mut s, mut p, notes) = roomy();
        open(&mut s);
        send(&mut s, &msg(Frame::Subscribe(SIGNAL)));
        let cap = roomy_cap(publish(SIGNAL, 0, 0, PublishState::Live(&[])));
        commit(&mut p, &vec![1; cap]);
        let (_, out) = tick(&mut s);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].len(), ROOMY_LIMIT);
        commit(&mut p, &vec![2; cap + 1]);
        let (_, out) = tick(&mut s);
        assert!(out.is_empty());
        assert_eq!(
            *notes.lock().unwrap(),
            vec![Note::ValueTooLarge {
                target: SIGNAL,
                needed: cap + 1
            }]
        );
    }

    /// A message limit of 4,096 bytes is below one block message, 4,130
    /// bytes, so this pins the rule for such a limit: the cap is what one
    /// `publish` carries, and no `block` is sent.
    #[test]
    fn a_fixed_of_exactly_the_cap_is_sent_and_one_byte_more_is_not() {
        let (mut s, mut p, notes) = roomy();
        open(&mut s);
        let cap = roomy_cap(publish(FIXED, 0, 0, PublishState::Live(&[])));
        p.provision_fixed(IFACE, Ordinal(5), &vec![1; cap])
            .expect("the loopback stores the fixed");
        let (_, out) = send(&mut s, &msg(Frame::Read(FIXED)));
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].len(), ROOMY_LIMIT);
        p.provision_fixed(IFACE, Ordinal(5), &vec![2; cap + 1])
            .expect("the loopback stores the fixed");
        let (_, out) = send(&mut s, &msg(Frame::Read(FIXED)));
        assert_eq!(out.len(), 1);
        assert_eq!(decode(&out[0]).unwrap(), unknown(FIXED));
        assert_eq!(
            *notes.lock().unwrap(),
            vec![Note::ValueTooLarge {
                target: FIXED,
                needed: cap + 1
            }]
        );
    }

    #[test]
    fn an_occurrence_of_exactly_the_cap_is_sent_and_one_byte_more_is_not() {
        let (mut s, mut p, notes) = roomy();
        open(&mut s);
        send(&mut s, &msg(Frame::Subscribe(EVENT)));
        let cap = roomy_cap(occurrence(EVENT, 0, 0, &[]));
        raise(&mut p, EVENT, &vec![1; cap]);
        let (_, out) = tick(&mut s);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].len(), ROOMY_LIMIT);
        raise(&mut p, EVENT, &vec![2; cap + 1]);
        let (_, out) = tick(&mut s);
        assert!(out.is_empty());
        assert_eq!(
            *notes.lock().unwrap(),
            vec![Note::ValueTooLarge {
                target: EVENT,
                needed: cap + 1
            }]
        );
    }

    #[test]
    fn a_reply_of_exactly_the_cap_is_sent_and_one_byte_more_is_not() {
        let (mut s, mut p, notes) = roomy();
        open(&mut s);
        let cap = roomy_cap(response(QUERY, 0, 0, 0, ResponseOutcome::Reply(&[])));
        let out = settled(&mut s, &mut p, QUERY, 1, Ok(&vec![1; cap]));
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].len(), ROOMY_LIMIT);
        let out = settled(&mut s, &mut p, QUERY, 2, Ok(&vec![2; cap + 1]));
        assert_eq!(out.len(), 1);
        assert_eq!(
            decode(&out[0]).unwrap(),
            response(QUERY, 0, 2, 2, ResponseOutcome::Corrupt)
        );
        assert_eq!(
            *notes.lock().unwrap(),
            vec![Note::ValueTooLarge {
                target: QUERY,
                needed: cap + 1
            }]
        );
    }

    // -- D-18: the end of a session -----------------------------------------

    #[test]
    fn the_end_of_a_session_forgets_its_calls_in_flight() {
        let (mut s, mut p, _n) = scanning();
        open(&mut s);
        assert!(send_commands(&mut s, 1, Loopback::SLOTS as u64).is_empty());
        s.close();
        for _ in 0..Loopback::SLOTS {
            p.command(IFACE, Ordinal(3), &[], None).unwrap();
        }
    }

    /// Which port call of [`Faulty`] fails.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Fail {
        None,
        /// `Caller::ack` reports a timeout while the provider remains pending.
        AckTimeout,
        /// `Caller::ack` reports busy while the provider remains pending.
        AckBusy,
        /// `EventSource::subscribe` answers `Detached`.
        Subscribe,
        /// `EventSource::subscribe` answers `Contract(PreconditionFailed)`.
        SubscribeContract,
        /// `EventSource::next` answers `Detached`.
        Next,
        /// `Caller::command` answers `Detached`.
        Command,
        /// `Caller::query` answers `Detached`.
        Query,
        /// `Caller::query` answers `Contract(PreconditionFailed)`.
        QueryContract,
        /// `Caller::query` answers `TooLarge`.
        QueryTooLarge,
        /// `Caller::reply` answers `Detached`.
        Reply,
        /// `Caller::command` answers `TooLarge`.
        CommandTooLarge,
        /// `SignalReader::read` answers `Detached`.
        ReadDetached,
        /// `SignalReader::read` of ordinal 1 answers
        /// `Contract(PreconditionFailed)`.
        ReadContract,
        /// `FixedReader::read_fixed` answers `Detached`.
        FixedDetached,
        /// `FixedReader::read_fixed` holds a value one byte above the
        /// default ceiling of a `fixed`: it answers `Short` with that size
        /// when `out` is shorter, and fills that many bytes otherwise.
        FixedOverCeiling,
        /// `StreamCaller::push` answers `Contract(PreconditionFailed)`.
        PushContract,
        /// `StreamCaller::push` answers `TooLarge`.
        PushTooLarge,
        /// `StreamCaller::push` answers `Ended`.
        PushEnded,
        /// `StreamCaller::push` answers `Detached`.
        PushDetached,
    }

    /// Ports that delegate to a loopback, but for one call that fails, and
    /// that record what is forgotten. The failing call can be changed while
    /// the session runs.
    struct Faulty {
        inner: Loopback,
        fail: Rc<Cell<Fail>>,
        forgotten: Rc<RefCell<Vec<Correlation>>>,
        aborted: Rc<RefCell<Vec<(Correlation, CallError)>>>,
    }

    /// A scanning backend over [`Faulty`], with the loopback's `fixed`.
    struct FaultyBackend(Faulty);

    impl Backend for FaultyBackend {
        type Ports = Faulty;

        fn ports(&mut self) -> &mut Faulty {
            &mut self.0
        }

        fn scannable(&self) -> Option<&dyn ScannableSignals> {
            Some(&self.0.inner)
        }

        fn read_fixed(
            &self,
            iface: InterfaceNo,
            ord: Ordinal,
            out: &mut [u8],
        ) -> Result<usize, ReadError> {
            match self.0.fail.get() {
                Fail::FixedDetached => return Err(ReadError::Detached),
                Fail::FixedOverCeiling => {
                    let needed = FIXED_CEILING + 1;
                    let Some(out) = out.get_mut(..needed) else {
                        return Err(ReadError::Short { needed });
                    };
                    out.fill(1);
                    return Ok(needed);
                }
                _ => {}
            }
            FixedReader::read_fixed(&self.0.inner, iface, ord, out)
        }
    }

    /// An open session over a [`FaultyBackend`], the provider's handle on
    /// the same store, the switch of the failing call, and the correlations
    /// forgotten.
    struct FaultyRig {
        s: Session<FaultyBackend>,
        p: Loopback,
        fail: Rc<Cell<Fail>>,
        forgotten: Rc<RefCell<Vec<Correlation>>>,
        notes: Notes,
    }

    fn faulty(fail: Fail) -> FaultyRig {
        let forgotten = Rc::new(RefCell::new(Vec::new()));
        let fail = Rc::new(Cell::new(fail));
        let rt = Loopback::new(CATALOG);
        let p = rt.attach();
        let backend = FaultyBackend(Faulty {
            inner: rt,
            fail: Rc::clone(&fail),
            forgotten: Rc::clone(&forgotten),
            aborted: Rc::default(),
        });
        let notes = Notes::default();
        let n = Arc::clone(&notes);
        let config = Config::default().with_record(move |x| n.lock().unwrap().push(*x));
        let mut s = Session::new(backend, &config);
        open(&mut s);
        FaultyRig {
            s,
            p,
            fail,
            forgotten,
            notes,
        }
    }

    impl Attached for Faulty {
        fn catalog(&self) -> &CatalogRef {
            self.inner.catalog()
        }
    }

    impl Encoded for Faulty {
        type Encoding = <Loopback as Encoded>::Encoding;
    }

    impl Clock for Faulty {
        fn now(&self) -> Timestamp {
            self.inner.now()
        }
    }

    impl SignalReader for Faulty {
        fn check_with(
            &self,
            _: ridl_rt::contract::InterfaceNo,
            _: ridl_rt::contract::Ordinal,
            _: ridl_rt::port::Check,
        ) {
            // This double receives no payload from a peer.
        }
        fn read(
            &self,
            iface: InterfaceNo,
            ord: Ordinal,
            out: &mut [u8],
        ) -> Result<RawSample, ReadError> {
            match self.fail.get() {
                Fail::ReadDetached => Err(ReadError::Detached),
                Fail::ReadContract if ord == Ordinal(1) => {
                    Err(ReadError::Contract(Contract::PreconditionFailed))
                }
                _ => self.inner.read(iface, ord, out),
            }
        }
    }

    impl EventSource for Faulty {
        fn subscribe(
            &mut self,
            iface: InterfaceNo,
            ords: &[Ordinal],
        ) -> Result<(), SubscribeError> {
            match self.fail.get() {
                Fail::Subscribe => Err(SubscribeError::Detached),
                Fail::SubscribeContract => {
                    Err(SubscribeError::Contract(Contract::PreconditionFailed))
                }
                _ => self.inner.subscribe(iface, ords),
            }
        }
        fn unsubscribe(&mut self, iface: InterfaceNo, ords: &[Ordinal]) {
            self.inner.unsubscribe(iface, ords);
        }
        fn next(&mut self, out: &mut [u8]) -> Result<Option<RawOccurrence>, ReadError> {
            if self.fail.get() == Fail::Next {
                return Err(ReadError::Detached);
            }
            self.inner.next(out)
        }
    }

    impl Caller for Faulty {
        fn command(
            &mut self,
            iface: InterfaceNo,
            ord: Ordinal,
            args: &[u8],
            trace: Option<TraceContext>,
        ) -> Result<Correlation, SendError> {
            match self.fail.get() {
                Fail::Command => Err(SendError::Detached),
                Fail::CommandTooLarge => Err(SendError::TooLarge { cap: 8 }),
                _ => self.inner.command(iface, ord, args, trace),
            }
        }
        fn query(
            &mut self,
            iface: InterfaceNo,
            ord: Ordinal,
            args: &[u8],
            trace: Option<TraceContext>,
        ) -> Result<Correlation, SendError> {
            match self.fail.get() {
                Fail::Query => Err(SendError::Detached),
                Fail::QueryContract => Err(SendError::Contract(Contract::PreconditionFailed)),
                Fail::QueryTooLarge => Err(SendError::TooLarge { cap: 8 }),
                _ => self.inner.query(iface, ord, args, trace),
            }
        }
        fn ack(&mut self, c: Correlation) -> Option<Result<(), CallError>> {
            match self.fail.get() {
                Fail::AckTimeout => Some(Err(CallError::Transport(Transport::Timeout))),
                Fail::AckBusy => Some(Err(CallError::Transport(Transport::Busy))),
                _ => self.inner.ack(c),
            }
        }
        fn reply(
            &mut self,
            c: Correlation,
            out: &mut [u8],
        ) -> Result<Option<Result<usize, CallError>>, ReadError> {
            if self.fail.get() == Fail::Reply {
                return Err(ReadError::Detached);
            }
            self.inner.reply(c, out)
        }
        fn forget(&mut self, c: Correlation) {
            self.forgotten.borrow_mut().push(c);
            self.inner.forget(c);
        }
        fn expire_at(&mut self, c: Correlation, deadline: Timestamp) {
            self.inner.expire_at(c, deadline);
        }
    }

    impl StreamCaller for Faulty {
        fn pull(&mut self, c: Correlation, s: StreamNo, out: &mut [u8]) -> Result<Pull, ReadError> {
            self.inner.pull(c, s, out)
        }
        fn push(&mut self, c: Correlation, s: StreamNo, chunk: &[u8]) -> Result<usize, PushError> {
            match self.fail.get() {
                Fail::PushContract => {
                    return Err(PushError::Contract(Contract::PreconditionFailed))
                }
                Fail::PushTooLarge => return Err(PushError::TooLarge { cap: 1 }),
                Fail::PushEnded => return Err(PushError::Ended),
                Fail::PushDetached => return Err(PushError::Detached),
                _ => {}
            }
            self.inner.push(c, s, chunk)
        }
        fn end(&mut self, c: Correlation, s: StreamNo) -> Result<(), PushError> {
            self.inner.end(c, s)
        }
        fn abort(&mut self, c: Correlation, s: StreamNo, e: CallError) -> Result<(), PushError> {
            self.aborted.borrow_mut().push((c, e));
            self.inner.abort(c, s, e)
        }
    }

    /// The query of the streaming rig whose reply is a stream.
    const STREAMED: Target = Target {
        kind: Kind::Query,
        iface: IFACE,
        ord: Ordinal(10),
    };

    /// A streaming rig: a version 3 session over [`Faulty`] ports that carry
    /// streams, with a member table that holds [`QUERY`] and [`STREAMED`]; the
    /// provider's handle, which serves both queries; the notes; the
    /// correlations forgotten on the backend; and the aborts the backend saw.
    struct StreamRig {
        s: Session<Described<Streaming<FaultyBackend>>>,
        p: Loopback,
        notes: Notes,
        forgotten: Rc<RefCell<Vec<Correlation>>>,
        aborted: Rc<RefCell<Vec<(Correlation, CallError)>>>,
    }

    /// A [`StreamRig`] whose [`STREAMED`] has the payload limit `limit` when
    /// one is given, and whose backend fails as `fail` says.
    fn stream_rig(fail: Fail, limit: Option<u32>) -> StreamRig {
        stream_rig_with(fail, limit, |c| c)
    }

    /// The same, with `configure` applied to the session's configuration.
    fn stream_rig_with(
        fail: Fail,
        limit: Option<u32>,
        configure: impl FnOnce(Config) -> Config,
    ) -> StreamRig {
        let rt = Loopback::new(CATALOG);
        let mut p = rt.attach();
        p.serve(IFACE, &[QUERY.ord, STREAMED.ord]).unwrap();
        let mut t = MemberTable::new(CATALOG.name, CATALOG.hash);
        t.insert(IFACE, QUERY.ord, Kind::Query, None);
        t.insert(IFACE, STREAMED.ord, Kind::Query, None);
        t.set_reply_stream(IFACE, STREAMED.ord);
        if let Some(limit) = limit {
            assert!(t.set_limit(IFACE, STREAMED.ord, limit));
        }
        let forgotten = Rc::new(RefCell::new(Vec::new()));
        let aborted = Rc::new(RefCell::new(Vec::new()));
        let backend = FaultyBackend(Faulty {
            inner: rt,
            fail: Rc::new(Cell::new(fail)),
            forgotten: Rc::clone(&forgotten),
            aborted: Rc::clone(&aborted),
        });
        let backend = Described::new(Streaming(backend), Arc::new(t)).unwrap();
        let notes = Notes::default();
        let mut s = Session::new(backend, &configure(config(&notes)));
        s.upgraded(FRAME_VERSION_3);
        let (step, _) = send(
            &mut s,
            &attach_msg(FRAME_VERSION_3, 1, [7u8; 32], "ws.test"),
        );
        assert_eq!(step, Step::Continue);
        StreamRig {
            s,
            p,
            notes,
            forgotten,
            aborted,
        }
    }

    /// A version 3 session over [`Faulty`] ports that carry streams, with a
    /// member table that holds [`QUERY`] and [`STREAMED`], the second with
    /// the payload limit `limit` when one is given; the provider's handle,
    /// which serves both queries; and the notes.
    fn streaming(
        fail: Fail,
        limit: Option<u32>,
    ) -> (
        Session<Described<Streaming<FaultyBackend>>>,
        Loopback,
        Notes,
    ) {
        let rig = stream_rig(fail, limit);
        (rig.s, rig.p, rig.notes)
    }

    /// The `stream_end` of the reply stream of [`STREAMED`] for the request
    /// `correlation`, under the stream `seq` `seq`.
    fn streamed_end(correlation: u64, seq: u64, outcome: StreamOutcome) -> Frame<'static> {
        Frame::StreamEnd {
            target: STREAMED,
            envelope: Envelope {
                stamp: Timestamp(0),
                seq,
            },
            correlation,
            stream: 0,
            outcome,
        }
    }

    /// A refusal before the first chunk is one `stream_end` with the mapped
    /// outcome and `seq` 1, never a `response`.
    ///
    /// Mutations: answer a `Contract` or a `TooLarge` refusal, or arguments
    /// over the limit, with a `response`.
    #[test]
    fn a_refused_dispatch_of_a_streamed_reply_is_one_stream_end_with_seq_1() {
        let cases: [(Fail, Option<u32>, &[u8], StreamOutcome); 3] = [
            (
                Fail::QueryContract,
                None,
                &[1],
                StreamOutcome::Contract(Contract::PreconditionFailed),
            ),
            (Fail::QueryTooLarge, None, &[1], StreamOutcome::Corrupt),
            (Fail::None, Some(2), &[1, 2, 3], StreamOutcome::Corrupt),
        ];
        for (fail, limit, args, outcome) in cases {
            let (mut s, _p, _n) = streaming(fail, limit);
            let (step, out) = send(&mut s, &request(STREAMED, 1, args));
            assert_eq!(step, Step::Continue, "{fail:?}");
            assert_eq!(out.len(), 1, "{fail:?}");
            assert_eq!(
                decode(&out[0]).unwrap(),
                streamed_end(1, 1, outcome),
                "{fail:?}"
            );
        }
    }

    /// Mutation: send every `Pull::Failed` as `interrupted`.
    #[test]
    fn a_provider_contract_error_crosses_as_a_stream_end_contract() {
        let (mut s, mut p, _n) = streaming(Fail::None, None);
        let (_, out) = send(&mut s, &request(STREAMED, 1, &[1]));
        assert!(out.is_empty());
        let claim = p.next_claim(&mut [0; 64]).unwrap().expect("a claim");
        let refused = Err(CallError::Contract(Contract::PreconditionFailed));
        p.settle(claim.id, refused).unwrap();
        let (_, out) = tick(&mut s);
        assert_eq!(out.len(), 1);
        assert_eq!(
            decode(&out[0]).unwrap(),
            streamed_end(1, 1, StreamOutcome::Contract(Contract::PreconditionFailed))
        );
    }

    /// Mutation: add the credit with a wrapping add.
    #[test]
    fn a_credit_saturates_at_the_largest_u32() {
        let (mut s, _p, _n) = streaming(Fail::None, None);
        send(&mut s, &request(STREAMED, 1, &[1]));
        let credit = msg(Frame::StreamCredit {
            target: STREAMED,
            correlation: 1,
            stream: 0,
            credit: u32::MAX,
        });
        assert_eq!(send(&mut s, &credit).0, Step::Continue);
        let call = s.calls.streamed(1).expect("the call streams");
        assert_eq!(call.stream.as_ref().map(|r| r.credit), Some(u32::MAX));
    }

    /// A client `stream_end` that names a plain query in flight, or no call,
    /// changes nothing: the plain query is still answered.
    ///
    /// Mutations: let `Calls::streamed` find a plain call; close the session
    /// on a `stream_end` for a call that is not streaming.
    #[test]
    fn a_client_stream_end_for_a_call_that_is_not_streaming_is_ignored() {
        let (mut s, mut p, notes) = streaming(Fail::None, None);
        send(&mut s, &request(QUERY, 1, &[1]));
        for correlation in [1, 99] {
            let stop = msg(Frame::StreamEnd {
                target: QUERY,
                envelope: Envelope {
                    stamp: Timestamp(0),
                    seq: 1,
                },
                correlation,
                stream: 0,
                outcome: StreamOutcome::Interrupted,
            });
            let (step, out) = send(&mut s, &stop);
            assert_eq!(step, Step::Continue);
            assert!(out.is_empty());
        }
        let claim = p.next_claim(&mut [0; 64]).unwrap().expect("a claim");
        p.settle(claim.id, Ok(&[5])).unwrap();
        let (_, out) = tick(&mut s);
        assert_eq!(out.len(), 1);
        assert_eq!(
            decode(&out[0]).unwrap(),
            response(QUERY, 0, 1, 1, ResponseOutcome::Reply(&[5]))
        );
        assert!(notes.lock().unwrap().is_empty());
    }

    /// The `chunk` of `payload` the session sends as the element after
    /// `seq - 1` others of the reply stream of the request 1.
    fn streamed_chunk(seq: u64, payload: &[u8]) -> Frame<'_> {
        Frame::Chunk {
            target: STREAMED,
            envelope: Envelope {
                stamp: Timestamp(0),
                seq,
            },
            correlation: 1,
            stream: 0,
            payload,
        }
    }

    /// A `request` of [`STREAMED`] under `seq` 1, and the claim the provider
    /// takes for it.
    fn start_stream(r: &mut StreamRig) -> ridl_rt::port::ClaimId {
        let (step, out) = send(&mut r.s, &request(STREAMED, 1, &[1]));
        assert_eq!(step, Step::Continue);
        assert!(out.is_empty());
        r.p.next_claim(&mut [0; 64]).unwrap().expect("a claim").id
    }

    /// The backend's correlation of the streamed call started by
    /// [`start_stream`].
    fn backend_correlation(r: &mut StreamRig) -> Correlation {
        r.s.calls.streamed(1).expect("the call streams").correlation
    }

    /// A pulled chunk of exactly the member's limit is sent, and one byte
    /// more stops the stream with `corrupt`.
    ///
    /// Mutation: the `Short` arm accepts `needed < cap`.
    #[test]
    fn a_chunk_of_exactly_the_members_limit_is_sent_and_one_byte_more_is_not() {
        for (len, sent) in [(1_100, true), (1_101, false)] {
            let mut r = stream_rig(Fail::None, Some(1_100));
            let claim = start_stream(&mut r);
            let element = vec![7u8; len];
            assert_eq!(
                r.p.push_claim(claim, REPLY_STREAM, &element),
                Ok(element.len())
            );
            let (_, out) = tick(&mut r.s);
            assert_eq!(out.len(), 1, "{len}");
            let want = if sent {
                streamed_chunk(1, &element)
            } else {
                streamed_end(1, 1, StreamOutcome::Corrupt)
            };
            assert_eq!(decode(&out[0]).unwrap(), want, "{len}");
        }
    }

    /// A member limit above the message limit does not raise the cap: a
    /// chunk is at most what one message carries.
    ///
    /// Mutations: take the member's limit alone as the cap; leave the header
    /// out of the message cap.
    #[test]
    fn a_member_limit_above_the_message_limit_is_capped_by_the_message() {
        let header = Frame::Chunk {
            target: STREAMED,
            envelope: Envelope {
                stamp: Timestamp(0),
                seq: 0,
            },
            correlation: 0,
            stream: 0,
            payload: &[],
        }
        .encoded_len();
        let cap = 2_048 - header;
        for (len, sent) in [(cap, true), (cap + 1, false)] {
            let mut r = stream_rig_with(Fail::None, Some(5_000), |c| {
                c.with_max_message_bytes(2_048).expect("above the minimum")
            });
            let claim = start_stream(&mut r);
            let element = vec![7u8; len];
            assert_eq!(
                r.p.push_claim(claim, REPLY_STREAM, &element),
                Ok(element.len())
            );
            let (_, out) = tick(&mut r.s);
            assert_eq!(out.len(), 1, "{len}");
            if sent {
                assert_eq!(out[0].len(), 2_048);
                assert_eq!(decode(&out[0]).unwrap(), streamed_chunk(1, &element));
            } else {
                assert_eq!(
                    decode(&out[0]).unwrap(),
                    streamed_end(1, 1, StreamOutcome::Corrupt)
                );
            }
        }
    }

    /// A member raised to 40,000 bytes sends a chunk of 40,000 bytes whole
    /// under a raised message limit, well above the default message limit,
    /// and one byte more stops the stream with `corrupt`.
    ///
    /// Mutation: take the smaller of the message limit and 16,164 for the
    /// chunk cap.
    #[test]
    fn a_chunk_above_the_default_message_limit_is_sent_whole_under_a_raised_limit() {
        for (len, sent) in [(40_000, true), (40_001, false)] {
            let mut r = stream_rig_with(Fail::None, Some(40_000), |c| {
                c.with_max_message_bytes(crate::frame::MAX_MESSAGE_LIMIT)
                    .expect("the largest limit")
            });
            r.p.set_limit(STREAMED.iface, STREAMED.ord, 65_280);
            let claim = start_stream(&mut r);
            let element = vec![7u8; len];
            assert_eq!(
                r.p.push_claim(claim, REPLY_STREAM, &element),
                Ok(element.len())
            );
            let (_, out) = tick(&mut r.s);
            assert_eq!(out.len(), 1, "{len}");
            let want = if sent {
                streamed_chunk(1, &element)
            } else {
                streamed_end(1, 1, StreamOutcome::Corrupt)
            };
            assert_eq!(decode(&out[0]).unwrap(), want, "{len}");
        }
    }

    /// A tick exactly `call_abandon_after` after the last activity of a
    /// stream abandons it; one just before does not.
    ///
    /// Mutation: abandon only when the time is above the bound.
    #[test]
    fn a_stream_is_abandoned_exactly_at_the_bound() {
        let mut r = stream_rig(Fail::None, None);
        start_stream(&mut r);
        let last =
            r.s.calls
                .streamed(1)
                .and_then(|call| call.stream.as_ref())
                .map(|stream| stream.last_activity)
                .expect("the call streams");
        let bound = Config::default().call_abandon_after;
        let mut out = Vec::new();
        let before = last + bound - std::time::Duration::from_nanos(1);
        assert_eq!(r.s.tick(before, &mut out), Step::Continue);
        assert!(out.is_empty());
        assert_eq!(r.s.tick(last + bound, &mut out), Step::Continue);
        assert_eq!(out.len(), 1);
        assert_eq!(
            decode(&out[0]).unwrap(),
            streamed_end(1, 1, StreamOutcome::Interrupted)
        );
    }

    /// An element larger than the session's first buffer is read after the
    /// buffer grows, and is sent whole.
    ///
    /// Mutation: never grow the buffer (the guard of the `Short` arm that
    /// grows it made `false`).
    #[test]
    fn a_chunk_larger_than_the_first_buffer_is_sent_whole() {
        let mut r = stream_rig(Fail::None, None);
        let claim = start_stream(&mut r);
        let element = vec![7u8; super::FIRST_BUFFER + 476];
        assert_eq!(
            r.p.push_claim(claim, REPLY_STREAM, &element),
            Ok(element.len())
        );
        let (step, out) = tick(&mut r.s);
        assert_eq!(step, Step::Continue);
        assert_eq!(out.len(), 1);
        assert_eq!(decode(&out[0]).unwrap(), streamed_chunk(1, &element));
        assert!(r.notes.lock().unwrap().is_empty());
    }

    /// A pulled chunk longer than its member's limit stops the stream with
    /// `stream_end corrupt`, is recorded, aborts the stream on the backend
    /// with `corrupt`, and forgets the call; a repeat of the request is
    /// answered from the kept `stream_end interrupted`.
    ///
    /// Mutations: leave out the note; leave out the abort; leave out the
    /// forget; send `stream_end interrupted`; send the chunk.
    #[test]
    fn a_pulled_chunk_over_the_limit_is_stream_end_corrupt_and_recorded() {
        let mut r = stream_rig(Fail::None, Some(1_100));
        let claim = start_stream(&mut r);
        let call = backend_correlation(&mut r);
        let element = vec![7u8; 1_200];
        assert_eq!(
            r.p.push_claim(claim, REPLY_STREAM, &element),
            Ok(element.len())
        );
        let (step, out) = tick(&mut r.s);
        assert_eq!(step, Step::Continue);
        assert_eq!(out.len(), 1);
        assert_eq!(
            decode(&out[0]).unwrap(),
            streamed_end(1, 1, StreamOutcome::Corrupt)
        );
        assert_eq!(
            *r.notes.lock().unwrap(),
            vec![Note::ValueTooLarge {
                target: STREAMED,
                needed: 1_200
            }]
        );
        let corrupt = CallError::Transport(Transport::Corrupt);
        assert_eq!(r.aborted.borrow().len(), 1);
        assert_eq!(r.aborted.borrow()[0], (call, corrupt));
        assert_eq!(*r.forgotten.borrow(), vec![call]);
        let (_, out) = send(&mut r.s, &request(STREAMED, 1, &[1]));
        assert_eq!(out.len(), 1);
        assert_eq!(
            decode(&out[0]).unwrap(),
            streamed_end(1, 1, StreamOutcome::Interrupted)
        );
    }

    /// A stream abandoned after `call_abandon_after` is ended `interrupted`,
    /// forgotten on the backend, and a repeat of the request is answered
    /// from the kept `stream_end interrupted`.
    ///
    /// Mutations: remove the call from the session without forgetting it on
    /// the backend; leave out the kept `stream_end` after an abandon.
    #[test]
    fn an_abandoned_stream_is_forgotten_on_the_backend_and_kept() {
        let mut r = stream_rig(Fail::None, None);
        start_stream(&mut r);
        let call = backend_correlation(&mut r);
        let later = now() + std::time::Duration::from_secs(3_600);
        let mut out = Vec::new();
        assert_eq!(r.s.tick(later, &mut out), Step::Continue);
        assert_eq!(out.len(), 1);
        assert_eq!(
            decode(&out[0]).unwrap(),
            streamed_end(1, 1, StreamOutcome::Interrupted)
        );
        assert_eq!(
            *r.notes.lock().unwrap(),
            vec![Note::CallAbandoned { seq: 1 }]
        );
        assert_eq!(*r.forgotten.borrow(), vec![call]);
        let (_, out) = send(&mut r.s, &request(STREAMED, 1, &[1]));
        assert_eq!(out.len(), 1);
        assert_eq!(
            decode(&out[0]).unwrap(),
            streamed_end(1, 1, StreamOutcome::Interrupted)
        );
    }

    /// A refusal before the first chunk keeps a `stream_end interrupted` for
    /// a repeat of the request, as a client stop does.
    ///
    /// Mutation: leave out the kept `stream_end` on the refusal path.
    #[test]
    fn a_refused_stream_is_kept_as_stream_end_interrupted() {
        let mut r = stream_rig(Fail::QueryContract, None);
        let (_, out) = send(&mut r.s, &request(STREAMED, 1, &[1]));
        assert_eq!(out.len(), 1);
        let (_, out) = send(&mut r.s, &request(STREAMED, 1, &[1]));
        assert_eq!(out.len(), 1);
        assert_eq!(
            decode(&out[0]).unwrap(),
            streamed_end(1, 1, StreamOutcome::Interrupted)
        );
    }

    /// The end of a session forgets a reply stream still open, as it does a
    /// plain call.
    ///
    /// Mutation: leave a streamed call out of the calls the end forgets.
    #[test]
    fn the_end_of_a_session_forgets_an_open_reply_stream() {
        let mut r = stream_rig(Fail::None, None);
        start_stream(&mut r);
        let call = backend_correlation(&mut r);
        assert!(r.forgotten.borrow().is_empty());
        r.s.close();
        assert_eq!(*r.forgotten.borrow(), vec![call]);
    }

    /// A client `stream_end` with `interrupted`, `contract` or `corrupt` is
    /// accepted: the stream is aborted on the backend with that error, the
    /// call is forgotten and the stop is recorded.
    ///
    /// Mutations: make `contract` or `corrupt` a violation; abort with
    /// another error.
    #[test]
    fn a_client_stream_end_of_any_stopping_outcome_aborts_the_stream() {
        let cases = [
            (
                StreamOutcome::Interrupted,
                CallError::Transport(Transport::Interrupted),
            ),
            (
                StreamOutcome::Corrupt,
                CallError::Transport(Transport::Corrupt),
            ),
            (
                StreamOutcome::Contract(Contract::PreconditionFailed),
                CallError::Contract(Contract::PreconditionFailed),
            ),
        ];
        for (outcome, error) in cases {
            let mut r = stream_rig(Fail::None, None);
            start_stream(&mut r);
            let call = backend_correlation(&mut r);
            let (step, out) = send(&mut r.s, &msg(client_stream_end(0, outcome)));
            assert_eq!(step, Step::Continue, "{outcome:?}");
            assert!(out.is_empty(), "{outcome:?}");
            assert_eq!(r.aborted.borrow().len(), 1, "{outcome:?}");
            assert_eq!(r.aborted.borrow()[0], (call, error), "{outcome:?}");
            assert_eq!(*r.forgotten.borrow(), vec![call], "{outcome:?}");
            assert_eq!(
                *r.notes.lock().unwrap(),
                vec![Note::StreamStopped { seq: 1 }],
                "{outcome:?}"
            );
        }
    }

    /// The client's `stream_end` for the request 1 of [`STREAMED`] on
    /// `stream`.
    fn client_stream_end(stream: u8, outcome: StreamOutcome) -> Frame<'static> {
        Frame::StreamEnd {
            target: STREAMED,
            envelope: Envelope {
                stamp: Timestamp(0),
                seq: 1,
            },
            correlation: 1,
            stream,
            outcome,
        }
    }

    /// Mutation: grant reply credit without comparing the frame and call targets.
    #[test]
    fn a_mismatched_reply_stream_credit_grants_nothing() {
        for target in [
            Target {
                kind: Kind::Command,
                ..STREAMED
            },
            Target {
                iface: InterfaceNo(99),
                ..STREAMED
            },
            Target {
                ord: QUERY.ord,
                ..STREAMED
            },
        ] {
            let mut r = stream_rig(Fail::None, None);
            let claim = start_stream(&mut r);
            for _ in 0..4 {
                r.p.push_claim(claim, REPLY_STREAM, &[1]).unwrap();
            }
            assert_eq!(tick(&mut r.s).1.len(), 4);
            r.p.push_claim(claim, REPLY_STREAM, &[2]).unwrap();
            assert!(tick(&mut r.s).1.is_empty());
            let credit = msg(Frame::StreamCredit {
                target,
                correlation: 1,
                stream: 0,
                credit: 1,
            });
            assert_eq!(send(&mut r.s, &credit), (Step::Continue, vec![]));
            assert_eq!(tick(&mut r.s), (Step::Continue, vec![]));
            assert_eq!(
                *r.notes.lock().unwrap(),
                vec![Note::UnknownInteraction { target }]
            );
            let valid = msg(Frame::StreamCredit {
                target: STREAMED,
                correlation: 1,
                stream: 0,
                credit: 1,
            });
            assert_eq!(send(&mut r.s, &valid), (Step::Continue, vec![]));
            let (step, out) = tick(&mut r.s);
            assert_eq!(step, Step::Continue);
            assert_eq!(out.len(), 1);
            assert_eq!(decode(&out[0]).unwrap(), streamed_chunk(5, &[2]));
        }
    }

    /// Mutation: stop a reply stream without checking the frame's target.
    #[test]
    fn a_mismatched_reply_stream_end_does_not_stop_the_provider() {
        let mut r = stream_rig(Fail::None, None);
        let claim = start_stream(&mut r);
        let target = Target {
            ord: QUERY.ord,
            ..STREAMED
        };
        let frame = msg(Frame::StreamEnd {
            target,
            envelope: Envelope {
                stamp: Timestamp(0),
                seq: 1,
            },
            correlation: 1,
            stream: 0,
            outcome: StreamOutcome::Interrupted,
        });
        assert_eq!(send(&mut r.s, &frame), (Step::Continue, vec![]));
        assert_eq!(r.p.push_claim(claim, REPLY_STREAM, &[3]), Ok(1));
        let (step, out) = tick(&mut r.s);
        assert_eq!(step, Step::Continue);
        assert_eq!(out.len(), 1);
        assert_eq!(decode(&out[0]).unwrap(), streamed_chunk(1, &[3]));
        assert_eq!(
            *r.notes.lock().unwrap(),
            vec![Note::UnknownInteraction { target }]
        );
    }

    /// A client `stream_end` on an undeclared parameter stream, or a
    /// `stream_credit` on a stream other than 0, is ignored: the reply stream
    /// keeps its credit and is not stopped.
    ///
    /// Mutations: drop the stream check of `stop_stream`; drop that of
    /// `grant`.
    #[test]
    fn a_client_stream_end_or_credit_on_another_stream_is_ignored() {
        let mut r = stream_rig(Fail::None, None);
        start_stream(&mut r);
        let (step, out) = send(
            &mut r.s,
            &msg(client_stream_end(1, StreamOutcome::Interrupted)),
        );
        assert_eq!(step, Step::Continue);
        assert!(out.is_empty());
        let credit = msg(Frame::StreamCredit {
            target: STREAMED,
            correlation: 1,
            stream: 1,
            credit: 9,
        });
        let (step, out) = send(&mut r.s, &credit);
        assert_eq!(step, Step::Continue);
        assert!(out.is_empty());
        assert!(r.aborted.borrow().is_empty());
        assert!(r.forgotten.borrow().is_empty());
        assert!(r.notes.lock().unwrap().is_empty());
        let call = r.s.calls.streamed(1).expect("the call still streams");
        assert_eq!(call.stream.as_ref().map(|s| s.credit), Some(4));
    }

    /// A stream failed with `corrupt` or `busy` keeps that outcome in its
    /// `stream_end`; another transport error is sent as `interrupted`.
    ///
    /// Mutations: map `Corrupt` or `Busy` to `Interrupted`.
    #[test]
    fn a_stream_failure_keeps_corrupt_and_busy() {
        use super::stream_outcome;
        assert_eq!(
            stream_outcome(CallError::Transport(Transport::Corrupt)),
            StreamOutcome::Corrupt
        );
        assert_eq!(
            stream_outcome(CallError::Transport(Transport::Busy)),
            StreamOutcome::Busy
        );
        for e in [Transport::Down, Transport::Timeout, Transport::Undelivered] {
            assert_eq!(
                stream_outcome(CallError::Transport(e)),
                StreamOutcome::Interrupted,
                "{e:?}"
            );
        }
    }

    #[test]
    fn close_forgets_each_call_on_the_backend() {
        let mut r = faulty(Fail::None);
        send(&mut r.s, &request(COMMAND, 1, &[]));
        send(&mut r.s, &request(QUERY, 2, &[]));
        assert!(r.forgotten.borrow().is_empty());
        r.s.close();
        let mut forgotten = r.forgotten.borrow().clone();
        forgotten.sort_unstable();
        assert_eq!(forgotten.len(), 2);
        assert_ne!(forgotten[0], forgotten[1]);
    }

    #[test]
    fn a_backend_that_detaches_closes_1001() {
        let cases = [
            (Fail::Subscribe, msg(Frame::Subscribe(EVENT))),
            (Fail::Command, request(COMMAND, 1, &[])),
            (Fail::Query, request(QUERY, 1, &[])),
            (Fail::ReadDetached, msg(Frame::Subscribe(SIGNAL))),
            (Fail::ReadDetached, msg(Frame::Read(SIGNAL))),
            (Fail::FixedDetached, msg(Frame::Read(FIXED))),
        ];
        for (fail, m) in cases {
            let mut r = faulty(fail);
            let (step, out) = send(&mut r.s, &m);
            assert_eq!(step, Step::Close(1001), "{fail:?}");
            assert!(out.is_empty(), "{fail:?}");
        }
        let mut r = faulty(Fail::Next);
        let (step, out) = tick(&mut r.s);
        assert_eq!(step, Step::Close(1001));
        assert!(out.is_empty());
        let mut r = faulty(Fail::Reply);
        let (step, _) = send(&mut r.s, &request(QUERY, 1, &[]));
        assert_eq!(step, Step::Continue);
        let (step, out) = tick(&mut r.s);
        assert_eq!(step, Step::Close(1001));
        assert!(out.is_empty());
    }

    /// A signal subscribed while the backend was healthy, read on a tick
    /// after the backend detached.
    #[test]
    fn a_signal_read_that_detaches_on_a_tick_closes_1001() {
        let mut r = faulty(Fail::None);
        send(&mut r.s, &msg(Frame::Subscribe(SIGNAL)));
        commit(&mut r.p, &[1]);
        r.fail.set(Fail::ReadDetached);
        let (step, out) = tick(&mut r.s);
        assert_eq!(step, Step::Close(1001));
        assert!(out.is_empty());
    }

    /// A signal `subscribe` the backend refuses with a contract error is
    /// answered `contract` and subscribes nothing: no mark is left on the
    /// interface, so a sibling subscribed later, after a commit, does not
    /// get that commit sent again by the next tick.
    #[test]
    fn a_signal_subscribe_the_backend_refuses_is_answered_contract_and_leaves_no_mark() {
        let mut r = faulty(Fail::ReadContract);
        let (step, out) = send(&mut r.s, &msg(Frame::Subscribe(SIGNAL)));
        assert_eq!(step, Step::Continue);
        assert_eq!(out.len(), 1);
        assert_eq!(
            decode(&out[0]).unwrap(),
            Frame::Answer {
                target: SIGNAL,
                outcome: AnswerOutcome::Contract(Contract::PreconditionFailed),
            }
        );
        assert!(r.s.marks.is_empty());
        assert!(!r.s.signals.contains_key(&(IFACE, Ordinal(1))));
        let sibling = target(Kind::Signal, 2);
        r.p.set(IFACE, Ordinal(2), &[2]).unwrap();
        r.p.commit();
        let (_, out) = send(&mut r.s, &msg(Frame::Subscribe(sibling)));
        assert_eq!(out.len(), 2);
        assert_eq!(
            decode(&out[1]).unwrap(),
            publish(sibling, 0, 1, PublishState::Live(&[2]))
        );
        let (_, out) = tick(&mut r.s);
        assert!(out.is_empty());
    }

    #[test]
    fn a_signal_read_the_backend_refuses_is_answered_contract() {
        let mut r = faulty(Fail::ReadContract);
        let (step, out) = send(&mut r.s, &msg(Frame::Read(SIGNAL)));
        assert_eq!(step, Step::Continue);
        assert_eq!(out.len(), 1);
        assert_eq!(
            decode(&out[0]).unwrap(),
            Frame::Answer {
                target: SIGNAL,
                outcome: AnswerOutcome::Contract(Contract::PreconditionFailed),
            }
        );
    }

    #[test]
    fn an_event_subscribe_the_backend_refuses_is_answered_contract() {
        let mut r = faulty(Fail::SubscribeContract);
        let (step, out) = send(&mut r.s, &msg(Frame::Subscribe(EVENT)));
        assert_eq!(step, Step::Continue);
        assert_eq!(out.len(), 1);
        assert_eq!(
            decode(&out[0]).unwrap(),
            Frame::Answer {
                target: EVENT,
                outcome: AnswerOutcome::Contract(Contract::PreconditionFailed),
            }
        );
    }

    #[test]
    fn a_query_the_backend_refuses_at_send_is_answered_contract() {
        let mut r = faulty(Fail::QueryContract);
        let (step, out) = send(&mut r.s, &request(QUERY, 1, &[]));
        assert_eq!(step, Step::Continue);
        assert_eq!(out.len(), 1);
        assert_eq!(
            decode(&out[0]).unwrap(),
            response(
                QUERY,
                0,
                1,
                1,
                ResponseOutcome::Contract(Contract::PreconditionFailed)
            )
        );
    }

    #[test]
    fn a_send_refused_as_too_large_is_answered_corrupt() {
        let mut r = faulty(Fail::CommandTooLarge);
        let (step, out) = send(&mut r.s, &request(COMMAND, 1, &[1; 9]));
        assert_eq!(step, Step::Continue);
        assert_eq!(out.len(), 1);
        assert_eq!(
            decode(&out[0]).unwrap(),
            response(COMMAND, 0, 1, 1, ResponseOutcome::Corrupt)
        );
    }

    // -- The member table (frame specification §6.4) -------------------------

    /// The member table of the test catalog: signal 1, event 2, command 3,
    /// query 4, fixed 5, and command 7 with no bound; ordinal 6 is reserved
    /// and has no entry.
    fn table() -> Arc<MemberTable> {
        let mut t = MemberTable::new("ws.test", CatalogHash([7; 32]));
        let bound = Some(std::time::Duration::from_secs(1));
        t.insert(IFACE, Ordinal(1), Kind::Signal, None);
        t.insert(IFACE, Ordinal(2), Kind::Event, None);
        t.insert(IFACE, Ordinal(3), Kind::Command, bound);
        t.insert(IFACE, Ordinal(4), Kind::Query, bound);
        t.insert(IFACE, Ordinal(5), Kind::Fixed, None);
        t.insert(IFACE, COMMAND_UNBOUNDED.ord, Kind::Command, None);
        Arc::new(t)
    }

    /// A command the member table gives no bound.
    const COMMAND_UNBOUNDED: Target = Target {
        kind: Kind::Command,
        iface: IFACE,
        ord: Ordinal(7),
    };

    fn described_scanning() -> (Session<Described<Scanning<Loopback>>>, Loopback, Notes) {
        let notes = Notes::default();
        let rt = Loopback::new(CATALOG);
        let provider = rt.attach();
        let backend = Described::new(Scanning(rt), table()).unwrap();
        (Session::new(backend, &config(&notes)), provider, notes)
    }
    // -- The payload limit of a member (ADR-0030 decision 15) ----------------

    /// The test table with a payload limit of `limit` on `COMMAND`, and on
    /// `QUERY` when `query` is set.
    fn limited_table(limit: u32, query: bool) -> MemberTable {
        let mut t = (*table()).clone();
        assert!(t.set_limit(IFACE, COMMAND.ord, limit));
        if query {
            assert!(t.set_limit(IFACE, QUERY.ord, limit));
        }
        t
    }

    /// Sends a request of `target` with `payload` and checks that the one
    /// frame sent back is `corrupt` and that the backend saw no call.
    fn assert_answered_corrupt(
        s: &mut Session<Described<Scanning<Loopback>>>,
        p: &mut Loopback,
        target: Target,
        seq: u64,
        payload: &[u8],
    ) -> Vec<u8> {
        let (step, out) = send(s, &request(target, seq, payload));
        assert_eq!(step, Step::Continue);
        assert_eq!(out.len(), 1);
        assert_eq!(
            decode(&out[0]).unwrap(),
            response(target, 0, 1, seq, ResponseOutcome::Corrupt)
        );
        p.serve(target.iface, &[target.ord]).unwrap();
        let mut buf = [0; 64];
        assert_eq!(p.next_claim(&mut buf).unwrap(), None);
        out.into_iter().next().unwrap()
    }

    #[test]
    fn a_request_above_its_members_limit_is_answered_corrupt() {
        let (mut s, mut p, notes) = described_with(limited_table(4, false), |c| c);
        open(&mut s);
        assert_answered_corrupt(&mut s, &mut p, COMMAND, 1, &[1; 5]);
        assert!(notes.lock().unwrap().is_empty());
    }

    #[test]
    fn a_request_at_its_members_limit_reaches_the_backend() {
        let (mut s, mut p, _n) = described_with(limited_table(4, false), |c| c);
        open(&mut s);
        let (step, out) = send(&mut s, &request(COMMAND, 1, &[1; 4]));
        assert_eq!(step, Step::Continue);
        assert!(out.is_empty());
        assert_eq!(claim(&mut p, COMMAND).len, 4);
    }

    #[test]
    fn a_query_above_its_members_limit_is_answered_corrupt() {
        let (mut s, mut p, _n) = described_with(limited_table(4, true), |c| c);
        open(&mut s);
        assert_answered_corrupt(&mut s, &mut p, QUERY, 1, &[1; 5]);
    }

    #[test]
    fn a_limit_of_zero_admits_only_empty_arguments() {
        let (mut s, mut p, _n) = described_with(limited_table(0, false), |c| c);
        open(&mut s);
        let (_, out) = send(&mut s, &request(COMMAND, 1, &[]));
        assert!(out.is_empty());
        assert_eq!(claim(&mut p, COMMAND).len, 0);
        assert_answered_corrupt(&mut s, &mut p, COMMAND, 2, &[1]);
    }

    /// A loopback whose members admit any value a catalog could allow, as a
    /// backend that does not refuse a value on send: the session's own
    /// checks are then what a test observes.
    fn permissive(p: &mut Loopback) {
        for ord in [1, 2, 3, 4, 5, COMMAND_UNBOUNDED.ord.0] {
            p.set_limit(IFACE, Ordinal(ord), FIXED_CEILING);
        }
    }

    #[test]
    fn a_member_with_no_limit_is_checked_against_the_default_ceiling_of_its_kind() {
        let (mut s, mut p, _n) = described_with(limited_table(4, false), |c| c);
        permissive(&mut p);
        open(&mut s);
        let over = vec![1; CALL_CEILING + 1];
        assert_answered_corrupt(&mut s, &mut p, COMMAND_UNBOUNDED, 1, &over);
        let (_, out) = send(&mut s, &request(COMMAND_UNBOUNDED, 2, &over[1..]));
        assert!(out.is_empty());
        let mut buf = vec![0; CALL_CEILING];
        let claim = p.next_claim(&mut buf).unwrap().expect("a claim is waiting");
        assert_eq!(claim.len, CALL_CEILING);
    }

    #[test]
    fn a_request_above_the_default_ceiling_of_its_kind_is_answered_corrupt_without_a_table() {
        let (mut s, mut p, notes) = scanning();
        permissive(&mut p);
        open(&mut s);
        p.serve(IFACE, &[COMMAND.ord]).unwrap();
        let over = vec![1; CALL_CEILING + 1];
        let (step, out) = send(&mut s, &request(COMMAND, 1, &over));
        assert_eq!(step, Step::Continue);
        assert_eq!(out.len(), 1);
        assert_eq!(
            decode(&out[0]).unwrap(),
            response(COMMAND, 0, 1, 1, ResponseOutcome::Corrupt)
        );
        let mut buf = vec![0; CALL_CEILING];
        assert_eq!(p.next_claim(&mut buf).unwrap(), None);
        assert!(notes.lock().unwrap().is_empty());
        let (_, out) = send(&mut s, &request(COMMAND, 2, &over[1..]));
        assert!(out.is_empty());
        let claim = p.next_claim(&mut buf).unwrap().expect("a claim is waiting");
        assert_eq!(claim.len, CALL_CEILING);
    }

    // -- The limit of a member on the send side (ADR-0030 decision 19) -------

    #[test]
    fn a_signal_above_the_default_ceiling_of_its_kind_is_recorded_and_not_sent() {
        let (mut s, mut p, notes) = scanning();
        permissive(&mut p);
        open(&mut s);
        send(&mut s, &msg(Frame::Subscribe(SIGNAL)));
        commit(&mut p, &vec![1; SIGNAL_EVENT_CEILING + 1]);
        let (_, out) = tick(&mut s);
        assert!(out.is_empty());
        assert_eq!(
            *notes.lock().unwrap(),
            vec![Note::ValueTooLarge {
                target: SIGNAL,
                needed: SIGNAL_EVENT_CEILING + 1
            }]
        );
        let value = vec![2; SIGNAL_EVENT_CEILING];
        commit(&mut p, &value);
        let (_, out) = tick(&mut s);
        assert_eq!(out.len(), 1);
        assert_eq!(
            decode(&out[0]).unwrap(),
            publish(SIGNAL, 0, 1, PublishState::Live(&value))
        );
    }

    #[test]
    fn a_signal_is_checked_against_the_limit_its_table_entry_gives() {
        let mut t = (*table()).clone();
        assert!(t.set_limit(IFACE, SIGNAL.ord, 4096));
        let (mut s, mut p, notes) = described_with(t, |c| c);
        permissive(&mut p);
        open(&mut s);
        send(&mut s, &msg(Frame::Subscribe(SIGNAL)));
        commit(&mut p, &vec![1; 4097]);
        let (_, out) = tick(&mut s);
        assert!(out.is_empty());
        assert_eq!(
            *notes.lock().unwrap(),
            vec![Note::ValueTooLarge {
                target: SIGNAL,
                needed: 4097
            }]
        );
        commit(&mut p, &vec![2; 4096]);
        let (_, out) = tick(&mut s);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].len(), 4096 + PUBLISH_HEADER);
    }

    #[test]
    fn an_occurrence_above_the_default_ceiling_of_its_kind_is_recorded_and_dropped() {
        let (mut s, mut p, notes) = scanning();
        permissive(&mut p);
        open(&mut s);
        send(&mut s, &msg(Frame::Subscribe(EVENT)));
        raise(&mut p, EVENT, &vec![1; SIGNAL_EVENT_CEILING + 1]);
        let value = vec![2; SIGNAL_EVENT_CEILING];
        raise(&mut p, EVENT, &value);
        let (_, out) = tick(&mut s);
        assert_eq!(out.len(), 1);
        // The dropped occurrence advances the channel's `seq`.
        assert_eq!(decode(&out[0]).unwrap(), occurrence(EVENT, 0, 2, &value));
        assert_eq!(
            *notes.lock().unwrap(),
            vec![Note::ValueTooLarge {
                target: EVENT,
                needed: SIGNAL_EVENT_CEILING + 1
            }]
        );
    }

    #[test]
    fn a_reply_above_the_default_ceiling_of_its_kind_is_answered_corrupt_and_recorded() {
        let (mut s, mut p, notes) = scanning();
        permissive(&mut p);
        open(&mut s);
        let out = settled(&mut s, &mut p, QUERY, 1, Ok(&vec![1; CALL_CEILING + 1]));
        assert_eq!(out.len(), 1);
        assert_eq!(
            decode(&out[0]).unwrap(),
            response(QUERY, 0, 1, 1, ResponseOutcome::Corrupt)
        );
        assert_eq!(
            *notes.lock().unwrap(),
            vec![Note::ValueTooLarge {
                target: QUERY,
                needed: CALL_CEILING + 1
            }]
        );
        let out = settled(&mut s, &mut p, QUERY, 2, Ok(&vec![2; CALL_CEILING]));
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].len(), crate::frame::DEFAULT_MESSAGE_LIMIT);
    }

    /// The reply cap is the member's limit from the table when the table
    /// gives one, below the message cap: a reply one byte above it is
    /// answered `corrupt` and recorded, one of exactly the limit is sent.
    #[test]
    fn a_reply_above_the_limit_its_table_entry_gives_is_answered_corrupt_and_recorded() {
        let (mut s, mut p, notes) = described_with(limited_table(900, true), |c| c);
        permissive(&mut p);
        open(&mut s);
        let out = settled(&mut s, &mut p, QUERY, 1, Ok(&vec![1; 901]));
        assert_eq!(out.len(), 1);
        assert_eq!(
            decode(&out[0]).unwrap(),
            response(QUERY, 0, 1, 1, ResponseOutcome::Corrupt)
        );
        assert_eq!(
            *notes.lock().unwrap(),
            vec![Note::ValueTooLarge {
                target: QUERY,
                needed: 901
            }]
        );
        let out = settled(&mut s, &mut p, QUERY, 2, Ok(&vec![2; 900]));
        assert_eq!(out.len(), 1);
        assert_eq!(
            decode(&out[0]).unwrap(),
            response(QUERY, 0, 2, 2, ResponseOutcome::Reply(&[2; 900]))
        );
        assert_eq!(notes.lock().unwrap().len(), 1);
    }

    /// A `fixed` above what one `publish` carries is answered in blocks: the
    /// read is served, nothing is recorded, and the session goes on serving
    /// every other member.
    #[test]
    fn a_read_of_a_fixed_above_one_message_is_answered_in_blocks_and_the_session_goes_on() {
        let (mut s, mut p, notes) = scanning();
        open(&mut s);
        let value = pattern(20_000);
        p.provision_fixed(IFACE, Ordinal(5), &value)
            .expect("within the default ceiling of a fixed");
        let (step, out) = send(&mut s, &msg(Frame::Read(FIXED)));
        assert_eq!(step, Step::Continue);
        assert_eq!(lengths(&out), [4_130, 4_130, 4_130, 4_130, 3_650]);
        assert_eq!(blocks_joined(&out, 20_000, stamped(0)), value);
        assert!(notes.lock().unwrap().is_empty());
        commit(&mut p, &[9]);
        let (_, out) = send(&mut s, &msg(Frame::Subscribe(SIGNAL)));
        assert_eq!(out.len(), 2);
        assert_eq!(
            decode(&out[1]).unwrap(),
            publish(SIGNAL, 0, 1, PublishState::Live(&[9]))
        );
    }

    // -- A `fixed` in blocks (frame specification §11.1, binding version 2) ---

    /// The `n` bytes whose byte `i` is `i mod 251`, so that a block at a
    /// wrong offset changes the bytes.
    fn pattern(len: usize) -> Vec<u8> {
        (0..len).map(|i| (i % 251) as u8).collect()
    }

    /// The length of each message of `out`.
    fn lengths(out: &[Vec<u8>]) -> Vec<usize> {
        out.iter().map(Vec::len).collect()
    }

    /// An envelope with `seq` 0 and the stamp `stamp`.
    fn stamped(stamp: i64) -> Envelope {
        Envelope {
            stamp: Timestamp(stamp),
            seq: 0,
        }
    }

    /// Decodes each message of `out` as a `block` of `FIXED`, checks that
    /// they are the `ceil(total / 4,096)` blocks of one payload of `total`
    /// bytes under `envelope`, `index` 0 to n − 1 in order, every block but
    /// the last with 4,096 bytes and the last with the rest, and returns
    /// their payloads joined.
    fn blocks_joined(out: &[Vec<u8>], total: usize, envelope: Envelope) -> Vec<u8> {
        let n = total.div_ceil(BLOCK_BYTES);
        assert_eq!(out.len(), n, "the number of blocks");
        let mut joined = Vec::new();
        for (k, m) in out.iter().enumerate() {
            let Frame::Block {
                target,
                envelope: got,
                total: t,
                index,
                payload,
            } = decode(m).unwrap()
            else {
                panic!("message {k} is not a block");
            };
            assert_eq!(target, FIXED);
            assert_eq!(got, envelope, "the envelope of block {k}");
            assert_eq!(t as usize, total, "the total of block {k}");
            assert_eq!(index as usize, k);
            let len = if k + 1 < n {
                BLOCK_BYTES
            } else {
                total - BLOCK_BYTES * k
            };
            assert_eq!(payload.len(), len, "the length of block {k}");
            joined.extend_from_slice(payload);
        }
        joined
    }

    /// A session over a scanning loopback under the message limit `limit`,
    /// with no member table.
    fn scanning_under(limit: usize) -> (Session<Scanning<Loopback>>, Loopback, Notes) {
        let notes = Notes::default();
        let rt = Loopback::new(CATALOG);
        let p = rt.attach();
        let config = config(&notes)
            .with_max_message_bytes(limit)
            .expect("within the range");
        (Session::new(Scanning(rt), &config), p, notes)
    }

    /// Provisions `value` as the `fixed` and reads it.
    fn read_fixed_of<B: Backend>(
        s: &mut Session<B>,
        p: &mut Loopback,
        value: &[u8],
    ) -> Vec<Vec<u8>> {
        p.provision_fixed(IFACE, Ordinal(5), value)
            .expect("the loopback stores the fixed");
        let (step, out) = send(s, &msg(Frame::Read(FIXED)));
        assert_eq!(step, Step::Continue);
        out
    }

    /// At the default message limit, 16,164 bytes, a `fixed` of up to
    /// 16,137 bytes fits one `publish` and is sent whole; one byte more is
    /// sent in blocks.
    ///
    /// Mutation: split at the block size instead of at the `publish` cap.
    #[test]
    fn a_fixed_of_16_137_bytes_is_sent_whole_and_one_of_16_138_bytes_in_4_blocks() {
        let (mut s, mut p, notes) = scanning();
        open(&mut s);
        let whole = pattern(16_137);
        let out = read_fixed_of(&mut s, &mut p, &whole);
        assert_eq!(lengths(&out), [16_164]);
        assert_eq!(
            decode(&out[0]).unwrap(),
            publish(FIXED, 0, 0, PublishState::Live(&whole))
        );
        let split = pattern(16_138);
        let out = read_fixed_of(&mut s, &mut p, &split);
        assert_eq!(lengths(&out), [4_130, 4_130, 4_130, 3_884]);
        assert_eq!(blocks_joined(&out, 16_138, stamped(0)), split);
        assert!(notes.lock().unwrap().is_empty());
    }

    /// The header of block 0 of the shared 65,280-byte split: `block`,
    /// `Fixed`, interface 1, ordinal 5, stamp `0x0123456789AB`, `seq` 0,
    /// `total` 65,280, `index` 0.
    const BLOCK_0_HEADER: [u8; 34] = [
        0x0b, 0x05, 0x01, 0x00, 0x00, 0x00, 0x05, 0x00, 0x00, 0x00, 0xab, 0x89, 0x67, 0x45, 0x23,
        0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xff, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00,
    ];

    /// The largest `fixed`, 65,280 bytes, crosses as the 16 blocks of the
    /// shared vectors, with the backend's clock in every envelope.
    ///
    /// Mutation: place block `k` at the offset of block `k + 1`.
    #[test]
    fn the_16_blocks_of_a_65_280_byte_fixed_match_the_shared_vectors() {
        let (mut s, mut p, notes) = scanning();
        open(&mut s);
        p.advance(Duration(0x0123_4567_89AB));
        let value = pattern(65_280);
        let out = read_fixed_of(&mut s, &mut p, &value);
        let mut expected = vec![4_130; 15];
        expected.push(3_874);
        assert_eq!(lengths(&out), expected);
        for (k, m) in out.iter().enumerate() {
            let start = BLOCK_BYTES * k;
            let end = (start + BLOCK_BYTES).min(65_280);
            let block = msg(Frame::Block {
                target: FIXED,
                envelope: stamped(0x0123_4567_89AB),
                total: 65_280,
                index: k as u32,
                payload: &value[start..end],
            });
            assert_eq!(*m, block, "block {k}");
        }
        assert_eq!(out[0][..34], BLOCK_0_HEADER);
        let mut header_15 = BLOCK_0_HEADER;
        header_15[30] = 0x0f;
        assert_eq!(out[15][..34], header_15);
        assert_eq!(out[15][34..38], [0xc4, 0xc5, 0xc6, 0xc7]);
        assert!(notes.lock().unwrap().is_empty());
    }

    /// A `fixed` whose length is an exact multiple of 4,096 ends with a full
    /// block, and no empty ninth block follows.
    ///
    /// Mutation: count the blocks as `len / 4,096 + 1`.
    #[test]
    fn a_fixed_of_an_exact_multiple_of_4096_bytes_ends_with_a_full_block() {
        let (mut s, mut p, _notes) = scanning();
        open(&mut s);
        let value = pattern(32_768);
        let out = read_fixed_of(&mut s, &mut p, &value);
        assert_eq!(lengths(&out), [4_130; 8]);
        assert_eq!(blocks_joined(&out, 32_768, stamped(0)), value);
    }

    /// The whole-or-blocks threshold is the configured message limit minus
    /// the 27-byte `publish` header, from one block message, 4,130 bytes, up.
    /// Below one block message no block can be sent, and a `fixed` above one
    /// `publish` is not sent, as before blocks.
    ///
    /// Mutation: compare the message limit with 4,129 instead of 4,130.
    #[test]
    fn a_lowered_message_limit_moves_the_split_to_the_limit_minus_27() {
        // The lengths of the messages one read sends, each checked against
        // the configured limit.
        fn read_under<B: Backend>(
            s: &mut Session<B>,
            p: &mut Loopback,
            limit: usize,
            value: &[u8],
        ) -> Vec<Vec<u8>> {
            let out = read_fixed_of(s, p, value);
            for m in &out {
                assert!(m.len() <= limit, "a message of {} bytes", m.len());
            }
            out
        }

        let (mut s, mut p, notes) = scanning_under(5_000);
        open(&mut s);
        let out = read_under(&mut s, &mut p, 5_000, &pattern(4_973));
        assert_eq!(lengths(&out), [5_000]);
        let out = read_under(&mut s, &mut p, 5_000, &pattern(4_974));
        assert_eq!(lengths(&out), [4_130, 912]);
        assert_eq!(blocks_joined(&out, 4_974, stamped(0)), pattern(4_974));
        assert!(notes.lock().unwrap().is_empty());

        let (mut s, mut p, notes) = scanning_under(4_130);
        open(&mut s);
        let out = read_under(&mut s, &mut p, 4_130, &pattern(4_103));
        assert_eq!(lengths(&out), [4_130]);
        let out = read_under(&mut s, &mut p, 4_130, &pattern(4_104));
        assert_eq!(lengths(&out), [4_130, 42]);
        assert_eq!(blocks_joined(&out, 4_104, stamped(0)), pattern(4_104));
        assert!(notes.lock().unwrap().is_empty());

        let (mut s, mut p, notes) = scanning_under(4_129);
        open(&mut s);
        let out = read_under(&mut s, &mut p, 4_129, &pattern(4_102));
        assert_eq!(lengths(&out), [4_129]);
        let out = read_under(&mut s, &mut p, 4_129, &pattern(4_103));
        assert_eq!(out, [msg(unknown(FIXED))]);
        assert_eq!(
            *notes.lock().unwrap(),
            vec![Note::ValueTooLarge {
                target: FIXED,
                needed: 4_103
            }]
        );
    }

    /// Without a member table, a `fixed` is read up to the default ceiling of
    /// its kind, 65,280 bytes; a backend that holds more is answered
    /// `contract(UnknownInteraction)`.
    ///
    /// Mutation: read a `fixed` with no cap.
    #[test]
    fn a_fixed_above_the_default_ceiling_without_a_table_is_answered_unknown_interaction() {
        let FaultyRig { mut s, notes, .. } = faulty(Fail::FixedOverCeiling);
        let (step, out) = send(&mut s, &msg(Frame::Read(FIXED)));
        assert_eq!(step, Step::Continue);
        assert_eq!(out, [msg(unknown(FIXED))]);
        assert_eq!(
            *notes.lock().unwrap(),
            vec![Note::ValueTooLarge {
                target: FIXED,
                needed: 65_281
            }]
        );
    }

    /// A member table may give a `fixed` any `u32` limit; the session still
    /// reads at most the default ceiling of a `fixed`, 65,280 bytes, so its
    /// buffer never grows past it.
    ///
    /// Mutation: cap the read at the table's limit alone.
    #[test]
    fn a_table_limit_above_the_fixed_ceiling_is_held_to_the_ceiling() {
        let mut t = (*table()).clone();
        assert!(t.set_limit(IFACE, FIXED.ord, u32::MAX));
        let (mut s, mut p, notes) = described_with(t, |c| c);
        p.set_limit(IFACE, Ordinal(5), FIXED_CEILING + 1);
        open(&mut s);
        let out = read_fixed_of(&mut s, &mut p, &pattern(FIXED_CEILING + 1));
        assert_eq!(out, [msg(unknown(FIXED))]);
        assert_eq!(
            *notes.lock().unwrap(),
            vec![Note::ValueTooLarge {
                target: FIXED,
                needed: FIXED_CEILING + 1
            }]
        );
    }

    #[test]
    fn a_fixed_above_the_limit_its_table_entry_gives_is_answered_unknown_interaction() {
        let mut t = (*table()).clone();
        assert!(t.set_limit(IFACE, FIXED.ord, 8));
        let (mut s, mut p, notes) = described_with(t, |c| c);
        permissive(&mut p);
        open(&mut s);
        p.provision_fixed(IFACE, Ordinal(5), &[1; 9]).unwrap();
        let (_, out) = send(&mut s, &msg(Frame::Read(FIXED)));
        assert_eq!(out.len(), 1);
        assert_eq!(decode(&out[0]).unwrap(), unknown(FIXED));
        assert_eq!(
            *notes.lock().unwrap(),
            vec![Note::ValueTooLarge {
                target: FIXED,
                needed: 9
            }]
        );
        p.provision_fixed(IFACE, Ordinal(5), &[2; 8]).unwrap();
        let (_, out) = send(&mut s, &msg(Frame::Read(FIXED)));
        assert_eq!(out.len(), 1);
        assert_eq!(
            decode(&out[0]).unwrap(),
            publish(FIXED, 0, 0, PublishState::Live(&[2; 8]))
        );
    }

    /// Below one block message, a `fixed` is read up to the smaller of what one
    /// `publish` carries and the limit its table entry gives. At a message
    /// limit of 1,024 bytes and a table limit of 8, a value of 9 bytes is
    /// refused and a value of 8 bytes is sent in one `publish`.
    ///
    /// Mutation: clamp the read to the `publish` capacity alone, ignoring the
    /// table limit.
    #[test]
    fn a_fixed_above_its_table_limit_is_refused_below_one_block_message() {
        let mut t = (*table()).clone();
        assert!(t.set_limit(IFACE, FIXED.ord, 8));
        let (mut s, mut p, notes) = described_with(t, |c| c.with_max_message_bytes(1024).unwrap());
        permissive(&mut p);
        open(&mut s);
        p.provision_fixed(IFACE, Ordinal(5), &[1; 9]).unwrap();
        let (_, out) = send(&mut s, &msg(Frame::Read(FIXED)));
        assert_eq!(out, [msg(unknown(FIXED))]);
        assert_eq!(
            *notes.lock().unwrap(),
            vec![Note::ValueTooLarge {
                target: FIXED,
                needed: 9
            }]
        );
        p.provision_fixed(IFACE, Ordinal(5), &[2; 8]).unwrap();
        let (_, out) = send(&mut s, &msg(Frame::Read(FIXED)));
        assert_eq!(out.len(), 1);
        assert_eq!(
            decode(&out[0]).unwrap(),
            publish(FIXED, 0, 0, PublishState::Live(&[2; 8]))
        );
    }

    /// A `read` of a signal whose value is above the limit its table entry
    /// gives is answered `contract(UnknownInteraction)`, as a `read` of a
    /// `fixed` above its limit is, so that the client's read ends; the value
    /// is recorded and no `publish` is sent.
    ///
    /// Mutation: record the value and send no frame.
    #[test]
    fn a_signal_read_above_the_limit_its_table_entry_gives_is_answered_unknown_interaction() {
        let mut t = (*table()).clone();
        assert!(t.set_limit(IFACE, SIGNAL.ord, 4096));
        let (mut s, mut p, notes) = described_with(t, |c| c);
        permissive(&mut p);
        open(&mut s);
        commit(&mut p, &vec![1; 4097]);
        let (step, out) = send(&mut s, &msg(Frame::Read(SIGNAL)));
        assert_eq!(step, Step::Continue);
        assert_eq!(out.len(), 1);
        assert_eq!(decode(&out[0]).unwrap(), unknown(SIGNAL));
        assert_eq!(
            *notes.lock().unwrap(),
            vec![Note::ValueTooLarge {
                target: SIGNAL,
                needed: 4097
            }]
        );
        // The read did not subscribe, and a value within the limit is read.
        commit(&mut p, &vec![2; 4096]);
        let (_, out) = tick(&mut s);
        assert!(out.is_empty());
        let (_, out) = send(&mut s, &msg(Frame::Read(SIGNAL)));
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].len(), 4096 + PUBLISH_HEADER);
    }

    /// The same without a table: the signal is read against the default
    /// ceiling of its kind.
    #[test]
    fn a_signal_read_above_the_default_ceiling_of_its_kind_is_answered_unknown_interaction() {
        let (mut s, mut p, notes) = scanning();
        permissive(&mut p);
        open(&mut s);
        commit(&mut p, &vec![1; SIGNAL_EVENT_CEILING + 1]);
        let (_, out) = send(&mut s, &msg(Frame::Read(SIGNAL)));
        assert_eq!(out.len(), 1);
        assert_eq!(decode(&out[0]).unwrap(), unknown(SIGNAL));
        assert_eq!(
            *notes.lock().unwrap(),
            vec![Note::ValueTooLarge {
                target: SIGNAL,
                needed: SIGNAL_EVENT_CEILING + 1
            }]
        );
    }

    #[test]
    fn a_repeat_of_a_request_answered_corrupt_for_its_length_gets_the_same_response() {
        let (mut s, mut p, notes) = described_with(limited_table(4, false), |c| c);
        open(&mut s);
        let first = assert_answered_corrupt(&mut s, &mut p, COMMAND, 1, &[1; 5]);
        let (_, again) = send(&mut s, &request(COMMAND, 1, &[1; 5]));
        assert_eq!(again, vec![first]);
        let mut buf = [0; 64];
        assert_eq!(p.next_claim(&mut buf).unwrap(), None);
        assert!(notes.lock().unwrap().is_empty());
    }

    #[test]
    fn an_unknown_member_is_answered_unknown_interaction_whatever_its_length() {
        let (mut s, _p, _n) = described_with(limited_table(4, false), |c| c);
        open(&mut s);
        // Ordinal 1 is a signal in the table, so it is unknown under `Command`
        // and holds no limit. `COMMAND`'s ordinal is a command with a limit of
        // 4, so it is unknown under `Query`: the length check must not run
        // before the member is found to be unknown.
        let targets = [
            Target {
                kind: Kind::Command,
                iface: IFACE,
                ord: Ordinal(1),
            },
            Target {
                kind: Kind::Query,
                iface: IFACE,
                ord: COMMAND.ord,
            },
        ];
        for (seq, target) in (1..).zip(targets) {
            let (_, out) = send(&mut s, &request(target, seq, &[1; 5]));
            assert_eq!(out.len(), 1, "{target:?}");
            assert_eq!(
                decode(&out[0]).unwrap(),
                response(
                    target,
                    0,
                    seq,
                    seq,
                    ResponseOutcome::Contract(Contract::UnknownInteraction)
                ),
                "{target:?}"
            );
        }
    }

    #[test]
    fn a_request_under_another_kind_than_command_or_query_is_unknown_whatever_its_length() {
        // Ordinals 1, 2 and 5 are a signal, an event and a fixed in the table;
        // a limit on them must not turn the unknown-interaction answer into
        // `corrupt`.
        let kinds = [
            (Kind::Signal, Ordinal(1)),
            (Kind::Event, Ordinal(2)),
            (Kind::Fixed, Ordinal(5)),
        ];
        let mut t = (*table()).clone();
        for (_, ord) in kinds {
            assert!(t.set_limit(IFACE, ord, 4));
        }
        let (mut s, _p, _n) = described_with(t, |c| c);
        open(&mut s);
        for (seq, (kind, ord)) in (1..).zip(kinds) {
            let target = Target {
                kind,
                iface: IFACE,
                ord,
            };
            let (_, out) = send(&mut s, &request(target, seq, &[1; 5]));
            assert_eq!(out.len(), 1, "{target:?}");
            assert_eq!(
                decode(&out[0]).unwrap(),
                response(
                    target,
                    0,
                    seq,
                    seq,
                    ResponseOutcome::Contract(Contract::UnknownInteraction)
                ),
                "{target:?}"
            );
        }
    }

    #[test]
    fn an_attach_naming_a_listed_earlier_hash_is_accepted_and_an_unlisted_one_is_catalog_mismatch()
    {
        let notes = Notes::default();
        let rt = Loopback::new(CATALOG);
        let mut t = MemberTable::new("ws.test", CatalogHash([7; 32]));
        t.add_compatible(CatalogHash([6; 32]));
        let backend = Described::new(Scanning(rt.attach()), Arc::new(t)).unwrap();
        let mut s = Session::new(backend, &config(&notes));
        let (step, out) = send(&mut s, &attach_msg(FRAME_VERSION, 1, [6u8; 32], "ws.test"));
        assert_eq!(step, Step::Continue);
        assert_eq!(
            decode(&out[0]).unwrap(),
            Frame::Attached(AttachOutcome::Accepted)
        );

        let backend = Described::new(Scanning(rt.attach()), table()).unwrap();
        let mut s = Session::new(backend, &config(&notes));
        refused(
            &mut s,
            &attach_msg(FRAME_VERSION, 1, [5u8; 32], "ws.test"),
            Reason::CatalogMismatch,
        );
    }

    /// A session attached under a compatible earlier hash (§6.4) is served
    /// from the current table: a request for an ordinal that table no longer
    /// holds is refused, and a member it holds is sent to the backend. The
    /// session keeps no record of the hash the `attach` named, so the test
    /// guards against a later lookup conditioned on that hash.
    #[test]
    fn a_request_for_a_retired_ordinal_under_a_compatible_earlier_hash_is_refused() {
        let notes = Notes::default();
        let rt = Loopback::new(CATALOG);
        let mut p = rt.attach();
        let mut t = (*table()).clone();
        t.add_compatible(CatalogHash([6; 32]));
        let backend = Described::new(Scanning(rt), Arc::new(t)).unwrap();
        let mut s = Session::new(backend, &config(&notes));
        let (_, out) = send(&mut s, &attach_msg(FRAME_VERSION, 1, [6u8; 32], "ws.test"));
        assert_eq!(
            decode(&out[0]).unwrap(),
            Frame::Attached(AttachOutcome::Accepted)
        );
        let retired = target(Kind::Command, 9);
        let (step, out) = send(&mut s, &request(retired, 1, &[]));
        assert_eq!((step, out.len()), (Step::Continue, 1));
        assert_eq!(
            decode(&out[0]).unwrap(),
            response(
                retired,
                0,
                1,
                1,
                ResponseOutcome::Contract(Contract::UnknownInteraction)
            )
        );
        assert_eq!(
            *notes.lock().unwrap(),
            vec![Note::UnknownInteraction { target: retired }]
        );
        let (step, out) = send(&mut s, &request(COMMAND, 2, &[]));
        assert_eq!((step, out.is_empty()), (Step::Continue, true));
        assert_eq!(claim(&mut p, COMMAND).ord, COMMAND.ord);
    }

    /// With a table, a refused `request` is kept like any settled response
    /// (D-12), so a repeat of its `seq` gets the same bytes and is neither
    /// refused again nor dropped.
    ///
    /// Mutation: send a refused response without keeping it.
    #[test]
    fn a_refused_request_is_kept_and_its_repeat_gets_the_same_bytes() {
        let (mut s, _p, notes) = described_scanning();
        open(&mut s);
        let t = target(Kind::Command, 9);
        let (_, out) = send(&mut s, &request(t, 1, &[]));
        assert_eq!(
            decode(&out[0]).unwrap(),
            response(
                t,
                0,
                1,
                1,
                ResponseOutcome::Contract(Contract::UnknownInteraction)
            )
        );
        let (step, again) = send(&mut s, &request(t, 1, &[]));
        assert_eq!(step, Step::Continue);
        assert_eq!(again, out);
        assert_eq!(
            *notes.lock().unwrap(),
            vec![Note::UnknownInteraction { target: t }]
        );
    }

    // -- Retention by bound, and the retained-bytes cap (frame specification §7)

    /// Mutations: never expire; expire at once.
    #[test]
    fn a_repeat_within_the_bound_gets_the_response_and_one_after_it_is_dropped() {
        let (mut s, mut p, notes) = described_scanning();
        open(&mut s);
        // COMMAND's max is 1 s = 1_000_000 us; the request is stamped at the clock, 0.
        let out = settled(&mut s, &mut p, COMMAND, 1, Ok(&[]));
        assert_eq!(out.len(), 1);
        p.advance(Duration(500_000));
        tick(&mut s);
        let (_, again) = send(&mut s, &request_at(COMMAND, 1, 0, &[7]));
        assert_eq!(again, out);
        p.advance(Duration(500_001)); // the clock is at max + 1
        tick(&mut s);
        let (_, again) = send(&mut s, &request_at(COMMAND, 1, 0, &[7]));
        assert!(again.is_empty());
        assert_eq!(
            *notes.lock().unwrap(),
            vec![Note::DuplicateDropped { seq: 1 }]
        );
    }

    /// Mutation: keep `RETAINED` for a bounded member.
    #[test]
    fn sixty_five_bounded_responses_are_all_kept_within_their_bound() {
        let (mut s, mut p, _n) = described_scanning();
        open(&mut s);
        let first = settled(&mut s, &mut p, COMMAND, 1, Ok(&[]));
        for seq in 2..=65 {
            settled(&mut s, &mut p, COMMAND, seq, Ok(&[]));
        }
        let (_, again) = send(&mut s, &request_at(COMMAND, 1, 0, &[]));
        assert_eq!(again, first);
    }

    /// Mutation: measure from the stamp only.
    #[test]
    fn a_request_stamped_an_hour_ahead_expires_at_receipt_plus_max() {
        let (mut s, mut p, notes) = described_scanning();
        open(&mut s);
        let ahead = 3_600_000_000; // one hour, in microseconds, while the clock is at 0
        let (_, out) = send(&mut s, &request_at(COMMAND, 1, ahead, &[]));
        assert!(out.is_empty());
        let c = claim(&mut p, COMMAND);
        p.settle(c.id, Ok(&[])).unwrap();
        let (_, out) = tick(&mut s);
        assert_eq!(out.len(), 1);
        p.advance(Duration(1_000_001)); // receipt (0) + max + 1
        tick(&mut s);
        let (_, again) = send(&mut s, &request_at(COMMAND, 1, ahead, &[]));
        assert!(again.is_empty());
        assert_eq!(
            *notes.lock().unwrap(),
            vec![Note::DuplicateDropped { seq: 1 }]
        );
    }

    /// Mutation: measure from the receipt only.
    #[test]
    fn a_request_stamped_far_behind_the_clock_keeps_its_response_until_stamp_plus_max() {
        let (mut s, mut p, notes) = described_scanning();
        open(&mut s);
        p.advance(Duration(3_600_000_000)); // the clock is at one hour
        let out = settled(&mut s, &mut p, COMMAND, 1, Ok(&[])); // stamped 0 by `request`
        assert_eq!(out.len(), 1);
        tick(&mut s); // 0 + max is long past: the next tick expires it
        let (_, again) = send(&mut s, &request_at(COMMAND, 1, 0, &[]));
        assert!(again.is_empty());
        assert_eq!(
            *notes.lock().unwrap(),
            vec![Note::DuplicateDropped { seq: 1 }]
        );
    }

    /// Mutation: drop a response with no bound at once.
    #[test]
    fn a_member_with_no_bound_falls_back_to_the_last_64() {
        let (mut s, mut p, notes) = described_scanning();
        open(&mut s);
        let mut responses = Vec::new();
        for seq in 1..=65 {
            responses.push(settled(&mut s, &mut p, COMMAND_UNBOUNDED, seq, Ok(&[])));
        }
        p.advance(Duration(3_600_000_000));
        tick(&mut s);
        let (_, again) = send(&mut s, &request_at(COMMAND_UNBOUNDED, 1, 0, &[]));
        assert!(again.is_empty());
        assert_eq!(
            *notes.lock().unwrap(),
            vec![Note::DuplicateDropped { seq: 1 }]
        );
        let (_, again) = send(&mut s, &request_at(COMMAND_UNBOUNDED, 2, 0, &[]));
        assert_eq!(again, responses[1]);
    }

    /// Sends 65 requests of `target`, each refused `UnknownInteraction`,
    /// over a table that holds ordinal 8 under `eighth` with a bound of one
    /// hour, and checks that the first response is out of the ring after the
    /// 65th: the refused response took no bound from the member.
    fn assert_refused_requests_fall_into_the_last_64(eighth: Kind, target: Target) {
        let mut t = (*table()).clone();
        t.insert(
            IFACE,
            Ordinal(8),
            eighth,
            Some(std::time::Duration::from_secs(3600)),
        );
        let (mut s, _p, notes) = described_with(t, |c| c);
        open(&mut s);
        let mut responses = Vec::new();
        for seq in 1..=65 {
            let (step, out) = send(&mut s, &request(target, seq, &[]));
            assert_eq!(
                (step, out.len()),
                (Step::Continue, 1),
                "{target:?} request {seq}"
            );
            assert_eq!(
                decode(&out[0]).unwrap(),
                response(
                    target,
                    0,
                    seq,
                    seq,
                    ResponseOutcome::Contract(Contract::UnknownInteraction)
                )
            );
            responses.push(out);
        }
        notes.lock().unwrap().clear();
        // The 65th refused response pushed the first out of the ring, within
        // the bound the member would have given.
        let (_, again) = send(&mut s, &request(target, 1, &[]));
        assert!(again.is_empty(), "{target:?}");
        assert_eq!(
            *notes.lock().unwrap(),
            vec![Note::DuplicateDropped { seq: 1 }]
        );
        let (_, again) = send(&mut s, &request(target, 2, &[]));
        assert_eq!(again, responses[1]);
    }

    /// A `request` naming an ordinal the table holds under another kind is
    /// refused, and its response takes no bound from that member: a signal's
    /// `max_us` is not a call bound. The refused response is one of the last
    /// 64.
    ///
    /// Mutation: look the bound up by `(interface, ordinal)` without the kind
    /// (the second case, whose member is a bounded query, catches it alone).
    #[test]
    fn a_refused_request_to_a_bounded_ordinal_of_another_kind_falls_into_the_last_64() {
        assert_refused_requests_fall_into_the_last_64(Kind::Signal, target(Kind::Command, 8));
        assert_refused_requests_fall_into_the_last_64(
            Kind::Signal,
            target(Kind::Command, QUERY.ord.0),
        );
        assert_refused_requests_fall_into_the_last_64(
            Kind::Signal,
            target(Kind::Query, COMMAND.ord.0),
        );
    }

    /// The frame admits a `request` under a kind that is not a call; the
    /// table holds the identity under that kind, so the form check refuses
    /// it, and the member's bound is still not a call bound. `Kind` has three
    /// such kinds, and each is walked.
    ///
    /// Mutations: drop the Command-or-Query condition and keep the kind
    /// comparison; refuse the bound for `Signal` only, or for `Signal` and
    /// `Event` only.
    #[test]
    fn a_refused_request_to_a_bounded_non_call_member_under_its_own_kind_falls_into_the_last_64() {
        for kind in [Kind::Signal, Kind::Event, Kind::Fixed] {
            assert_refused_requests_fall_into_the_last_64(kind, target(kind, 8));
        }
    }

    /// Mutation: keep the bound for `Kind::Command` only.
    #[test]
    fn sixty_five_bounded_query_responses_are_all_kept_within_their_bound() {
        let (mut s, mut p, _n) = described_scanning();
        open(&mut s);
        let first = settled(&mut s, &mut p, QUERY, 1, Ok(&[1]));
        for seq in 2..=65 {
            settled(&mut s, &mut p, QUERY, seq, Ok(&[1]));
        }
        let (_, again) = send(&mut s, &request_at(QUERY, 1, 0, &[]));
        assert_eq!(again, first);
    }

    /// A query raised to 65,280 bytes answers with a reply of 40,000 bytes in
    /// one `response` when the message limit carries it.
    ///
    /// Mutation: take the smaller of the message limit and 16,164 for the
    /// reply cap.
    #[test]
    fn a_reply_above_the_default_message_limit_is_sent_whole_under_a_raised_limit() {
        let mut t = (*table()).clone();
        assert!(t.set_limit(IFACE, QUERY.ord, 65_280));
        let (mut s, mut p, notes) = described_with(t, |c| {
            c.with_max_message_bytes(crate::frame::MAX_MESSAGE_LIMIT)
                .unwrap()
        });
        open(&mut s);
        p.set_limit(QUERY.iface, QUERY.ord, 65_280);
        let reply = vec![0x33; 40_000];
        let out = settled(&mut s, &mut p, QUERY, 1, Ok(&reply));
        assert_eq!(out.len(), 1);
        assert_eq!(
            decode(&out[0]).unwrap(),
            response(QUERY, 0, 1, 1, ResponseOutcome::Reply(&reply))
        );
        assert!(notes.lock().unwrap().is_empty());
    }

    /// The cap applies to the last-64 ring as well: a server with no table
    /// whose replies are large closes with 1008 before the ring holds 64.
    ///
    /// Mutation: leave a response with no bound out of the byte count.
    #[test]
    fn a_server_with_no_table_closes_1008_when_large_replies_pass_the_cap() {
        let notes = Notes::default();
        let rt = Loopback::new(CATALOG);
        let mut p = rt.attach();
        let config = config(&notes)
            .with_max_retained_bytes(crate::frame::DEFAULT_MESSAGE_LIMIT)
            .unwrap();
        let mut s = Session::new(Scanning(rt), &config);
        open(&mut s);
        let big = vec![1u8; 4005];
        // Four replies of 4,005 bytes are 4,041 bytes each with their
        // headers, 16,164 bytes in all, the cap; the fifth passes it, long
        // before the ring holds 64.
        for seq in 1..=5 {
            let (_, out) = send(&mut s, &request(QUERY, seq, &[]));
            assert!(out.is_empty());
            let c = claim(&mut p, QUERY);
            p.settle(c.id, Ok(&big)).unwrap();
            let (step, out) = tick(&mut s);
            assert_eq!(out.len(), 1, "reply {seq}");
            assert_eq!(out[0].len(), 4041, "reply {seq}");
            let expected = if seq < 5 {
                Step::Continue
            } else {
                Step::Close(1008)
            };
            assert_eq!(step, expected, "reply {seq}");
        }
    }

    /// Mutation: close at `>=`.
    #[test]
    fn retained_bytes_equal_to_the_cap_do_not_close_and_one_more_byte_closes_1008() {
        let notes = Notes::default();
        let rt = Loopback::new(CATALOG);
        let mut p = rt.attach();
        // The cap cannot go below 16,164 bytes. Four `response`s of 4,041
        // bytes reach it exactly, and the next one passes it.
        let config = config(&notes)
            .with_max_retained_bytes(crate::frame::DEFAULT_MESSAGE_LIMIT)
            .unwrap();
        let mut s = Session::new(Scanning(rt), &config);
        open(&mut s);
        let reply = vec![1u8; 4005];
        for seq in 1..=4 {
            let (_, out) = send(&mut s, &request(QUERY, seq, &[]));
            assert!(out.is_empty());
            let c = claim(&mut p, QUERY);
            p.settle(c.id, Ok(&reply)).unwrap();
            let (step, out) = tick(&mut s);
            assert_eq!(
                (step, out.len(), out[0].len()),
                (Step::Continue, 1, 4041),
                "response {seq}"
            );
        }
        let (step, out) = send(&mut s, &request(SIGNAL, 5, &[]));
        // The fifth response is still sent, then the session closes.
        assert_eq!((step, out.len()), (Step::Close(1008), 1));
    }

    /// Mutation: remove the expiry at the top of `request`.
    #[test]
    fn a_repeat_after_the_bound_with_no_tick_between_is_dropped() {
        let (mut s, mut p, notes) = described_scanning();
        open(&mut s);
        let out = settled(&mut s, &mut p, COMMAND, 1, Ok(&[]));
        assert_eq!(out.len(), 1);
        p.advance(Duration(1_000_001)); // max + 1, and no tick
        let (_, again) = send(&mut s, &request_at(COMMAND, 1, 0, &[]));
        assert!(again.is_empty());
        assert_eq!(
            *notes.lock().unwrap(),
            vec![Note::DuplicateDropped { seq: 1 }]
        );
    }

    /// Mutation: keep while `now < until` (a zero bound then expires at once).
    #[test]
    fn a_bound_of_zero_keeps_the_response_until_the_clock_passes_the_receipt() {
        let mut t = (*table()).clone();
        t.insert(
            IFACE,
            COMMAND.ord,
            Kind::Command,
            Some(std::time::Duration::ZERO),
        );
        let (mut s, mut p, notes) = described_with(t, |c| c);
        open(&mut s);
        let out = settled(&mut s, &mut p, COMMAND, 1, Ok(&[]));
        assert_eq!(out.len(), 1);
        let (_, again) = send(&mut s, &request_at(COMMAND, 1, 0, &[]));
        assert_eq!(again, out);
        p.advance(Duration(1));
        tick(&mut s);
        let (_, again) = send(&mut s, &request_at(COMMAND, 1, 0, &[]));
        assert!(again.is_empty());
        assert_eq!(
            *notes.lock().unwrap(),
            vec![Note::DuplicateDropped { seq: 1 }]
        );
    }

    /// Mutation: a plain `+` instead of `saturating_add` (it overflows).
    #[test]
    fn a_stamp_and_a_clock_near_the_end_of_time_saturate_the_bound() {
        let (mut s, mut p, _n) = described_scanning();
        open(&mut s);
        let late = i64::MAX - 10;
        p.advance(Duration(late));
        let (_, out) = send(&mut s, &request_at(COMMAND, 1, late, &[]));
        assert!(out.is_empty());
        let c = claim(&mut p, COMMAND);
        p.settle(c.id, Ok(&[])).unwrap();
        let (_, out) = tick(&mut s);
        assert_eq!(out.len(), 1);
        p.advance(Duration(10)); // the clock is at i64::MAX, the saturated bound
        tick(&mut s);
        let (_, again) = send(&mut s, &request_at(COMMAND, 1, late, &[]));
        assert_eq!(again, out);
    }

    #[test]
    fn the_default_retained_cap_is_sixteen_mebibytes() {
        assert_eq!(Config::default().max_retained_bytes(), 16 * 1024 * 1024);
    }

    #[test]
    fn described_new_refuses_a_table_whose_name_or_hash_differs_from_the_ports() {
        let rt = Loopback::new(CATALOG);
        let other_name = Arc::new(MemberTable::new("other", CATALOG.hash));
        let err = Described::new(Scanning(rt.attach()), other_name)
            .err()
            .expect("refused");
        assert_eq!(
            err,
            TableMismatch {
                ports: CATALOG,
                name: "other".to_owned(),
                hash: CATALOG.hash
            }
        );
        let other_hash = Arc::new(MemberTable::new("ws.test", CatalogHash([8; 32])));
        let err = Described::new(Scanning(rt.attach()), other_hash)
            .err()
            .expect("refused");
        assert_eq!(err.hash, CatalogHash([8; 32]));
        assert!(Described::new(Scanning(rt.attach()), table()).is_ok());
    }

    /// Mutation: skip the lookup (the loopback answers `Init` for any key).
    #[test]
    fn a_subscribe_of_an_ordinal_the_table_lacks_is_unknown_and_a_later_commit_sends_nothing() {
        let (mut s, mut p, notes) = described_scanning();
        open(&mut s);
        let t = target(Kind::Signal, 9);
        let (step, out) = send(&mut s, &msg(Frame::Subscribe(t)));
        assert_eq!(step, Step::Continue);
        assert_eq!(out.len(), 1);
        assert_eq!(decode(&out[0]).unwrap(), unknown(t));
        assert_eq!(
            *notes.lock().unwrap(),
            vec![Note::UnknownInteraction { target: t }]
        );
        p.set(IFACE, Ordinal(9), &[1]).unwrap();
        p.commit();
        let (_, out) = tick(&mut s);
        assert!(out.is_empty());
    }

    /// Mutation: look the ordinal up without the kind.
    #[test]
    fn a_subscribe_of_the_event_ordinal_under_kind_signal_is_unknown() {
        let (mut s, _p, _n) = described_scanning();
        open(&mut s);
        let t = target(Kind::Signal, 2);
        let (_, out) = send(&mut s, &msg(Frame::Subscribe(t)));
        assert_eq!(decode(&out[0]).unwrap(), unknown(t));
        // The same ordinal under its own kind is accepted.
        let (_, out) = send(&mut s, &msg(Frame::Subscribe(target(Kind::Event, 2))));
        assert_eq!(decode(&out[0]).unwrap(), accepted(target(Kind::Event, 2)));
    }

    /// Mutation: route by form first (the reserved ordinal would reach the
    /// backend as a signal read; the signal under `Command` would be refused
    /// by the form check with the same frame, so the second half checks the
    /// note too).
    #[test]
    fn a_read_of_the_reserved_ordinal_and_a_request_of_the_signal_as_a_command_are_refused_with_the_identity_echoed(
    ) {
        let (mut s, _p, notes) = described_scanning();
        open(&mut s);
        let reserved = target(Kind::Signal, 6);
        let (_, out) = send(&mut s, &msg(Frame::Read(reserved)));
        assert_eq!(decode(&out[0]).unwrap(), unknown(reserved));
        let as_command = target(Kind::Command, 1);
        let (_, out) = send(&mut s, &request(as_command, 1, &[]));
        assert_eq!(
            decode(&out[0]).unwrap(),
            response(
                as_command,
                0,
                1,
                1,
                ResponseOutcome::Contract(Contract::UnknownInteraction)
            )
        );
        assert_eq!(
            *notes.lock().unwrap(),
            vec![
                Note::UnknownInteraction { target: reserved },
                Note::UnknownInteraction { target: as_command }
            ]
        );
    }

    /// Mutation: drop without recording.
    #[test]
    fn an_unsubscribe_of_an_unknown_key_sends_nothing_and_is_recorded() {
        let (mut s, _p, notes) = described_scanning();
        open(&mut s);
        let t = target(Kind::Event, 9);
        let (step, out) = send(&mut s, &msg(Frame::Unsubscribe(t)));
        assert_eq!((step, out.is_empty()), (Step::Continue, true));
        assert_eq!(
            *notes.lock().unwrap(),
            vec![Note::UnknownInteraction { target: t }]
        );
    }

    /// Mutation: `known` ignores the kind.
    #[test]
    fn a_read_of_the_fixed_ordinal_under_kind_signal_is_unknown() {
        let (mut s, _p, notes) = described_scanning();
        open(&mut s);
        let t = target(Kind::Signal, 5);
        let (_, out) = send(&mut s, &msg(Frame::Read(t)));
        assert_eq!(out.len(), 1);
        assert_eq!(decode(&out[0]).unwrap(), unknown(t));
        assert_eq!(
            *notes.lock().unwrap(),
            vec![Note::UnknownInteraction { target: t }]
        );
    }

    /// Mutation: `known` ignores the kind (the form admits `Signal`, so the
    /// frame would be dropped silently with no note).
    #[test]
    fn an_unsubscribe_of_a_known_ordinal_under_the_wrong_kind_is_dropped_and_recorded() {
        let (mut s, _p, notes) = described_scanning();
        open(&mut s);
        let t = target(Kind::Signal, 2);
        let (step, out) = send(&mut s, &msg(Frame::Unsubscribe(t)));
        assert_eq!((step, out.is_empty()), (Step::Continue, true));
        assert_eq!(
            *notes.lock().unwrap(),
            vec![Note::UnknownInteraction { target: t }]
        );
    }

    /// Review Focus item 1: the table lists the command, no handler serves it.
    #[test]
    fn a_listed_command_no_handler_serves_stays_in_flight() {
        let (mut s, _p, notes) = described_scanning();
        open(&mut s);
        let (_, out) = send(&mut s, &request(COMMAND, 1, &[]));
        assert!(out.is_empty());
        let (_, out) = tick(&mut s);
        assert!(out.is_empty());
        assert!(notes.lock().unwrap().is_empty());
    }

    /// A loopback whose signal reads are counted. It presents every port the
    /// two adapters need.
    struct CountingPorts {
        inner: Loopback,
        reads: Rc<Cell<usize>>,
    }

    impl Attached for CountingPorts {
        fn catalog(&self) -> &CatalogRef {
            self.inner.catalog()
        }
    }

    impl Encoded for CountingPorts {
        type Encoding = <Loopback as Encoded>::Encoding;
    }

    impl Clock for CountingPorts {
        fn now(&self) -> Timestamp {
            self.inner.now()
        }
    }

    impl SignalReader for CountingPorts {
        fn check_with(
            &self,
            _: ridl_rt::contract::InterfaceNo,
            _: ridl_rt::contract::Ordinal,
            _: ridl_rt::port::Check,
        ) {
            // This double receives no payload from a peer.
        }
        fn read(
            &self,
            iface: InterfaceNo,
            ord: Ordinal,
            out: &mut [u8],
        ) -> Result<RawSample, ReadError> {
            self.reads.set(self.reads.get() + 1);
            self.inner.read(iface, ord, out)
        }
    }

    impl ScannableSignals for CountingPorts {
        fn generation(&self, iface: InterfaceNo) -> u64 {
            self.inner.generation(iface)
        }

        fn scan(&self, marks: &mut [Watermark], out: &mut [Changed]) -> usize {
            self.inner.scan(marks, out)
        }
    }

    impl FixedReader for CountingPorts {
        fn read_fixed(
            &self,
            iface: InterfaceNo,
            ord: Ordinal,
            out: &mut [u8],
        ) -> Result<usize, ReadError> {
            self.inner.read_fixed(iface, ord, out)
        }
    }

    impl EventSource for CountingPorts {
        fn subscribe(
            &mut self,
            iface: InterfaceNo,
            ords: &[Ordinal],
        ) -> Result<(), SubscribeError> {
            self.inner.subscribe(iface, ords)
        }
        fn unsubscribe(&mut self, iface: InterfaceNo, ords: &[Ordinal]) {
            self.inner.unsubscribe(iface, ords);
        }
        fn next(&mut self, out: &mut [u8]) -> Result<Option<RawOccurrence>, ReadError> {
            self.inner.next(out)
        }
    }

    impl Caller for CountingPorts {
        fn command(
            &mut self,
            iface: InterfaceNo,
            ord: Ordinal,
            args: &[u8],
            trace: Option<TraceContext>,
        ) -> Result<Correlation, SendError> {
            self.inner.command(iface, ord, args, trace)
        }
        fn query(
            &mut self,
            iface: InterfaceNo,
            ord: Ordinal,
            args: &[u8],
            trace: Option<TraceContext>,
        ) -> Result<Correlation, SendError> {
            self.inner.query(iface, ord, args, trace)
        }
        fn ack(&mut self, c: Correlation) -> Option<Result<(), CallError>> {
            self.inner.ack(c)
        }
        fn reply(
            &mut self,
            c: Correlation,
            out: &mut [u8],
        ) -> Result<Option<Result<usize, CallError>>, ReadError> {
            self.inner.reply(c, out)
        }
        fn forget(&mut self, c: Correlation) {
            self.inner.forget(c);
        }
        fn expire_at(&mut self, c: Correlation, deadline: Timestamp) {
            self.inner.expire_at(c, deadline);
        }
    }

    /// Subscribes 1000 keys the table lacks, commits a value under each, and
    /// checks that a tick publishes nothing and reads nothing.
    fn assert_unknown_subscribes_leave_no_state<B: Backend>(
        mut s: Session<B>,
        mut p: Loopback,
        reads: &Cell<usize>,
        mode: &str,
    ) {
        open(&mut s);
        for ord in 100..1100u32 {
            let (_, out) = send(&mut s, &msg(Frame::Subscribe(target(Kind::Signal, ord))));
            assert_eq!(decode(&out[0]).unwrap(), unknown(target(Kind::Signal, ord)));
            p.set(IFACE, Ordinal(ord), &[1]).unwrap();
        }
        p.commit();
        reads.set(0);
        let (_, out) = tick(&mut s);
        assert!(out.is_empty(), "{mode}");
        assert_eq!(reads.get(), 0, "{mode}: a tick read a signal");
    }

    /// Mutation: insert the signal state before the lookup.
    #[test]
    fn a_thousand_unknown_subscribes_leave_no_signal_state_in_either_mode() {
        for scanning in [false, true] {
            let rt = Loopback::new(CATALOG);
            let provider = rt.attach();
            let reads = Rc::new(Cell::new(0));
            let ports = CountingPorts {
                inner: rt,
                reads: Rc::clone(&reads),
            };
            if scanning {
                let b = Described::new(Scanning(ports), table()).unwrap();
                let s = Session::new(b, &Config::default());
                assert_unknown_subscribes_leave_no_state(s, provider, &reads, "scanning");
            } else {
                let b = Described::new(Polling(ports), table()).unwrap();
                let s = Session::new(b, &Config::default());
                assert_unknown_subscribes_leave_no_state(s, provider, &reads, "polling");
            }
        }
    }
}

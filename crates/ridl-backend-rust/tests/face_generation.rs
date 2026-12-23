//! The generated interaction face over the interaction-face fixture.
//! Asserts that `generate_face_with` emits, per interface, a
//! `Client` bound by exactly the ports that interface needs, a `Publisher`
//! over the writer ports, and a `Provider` trait with the settled method
//! signatures.
//!
//! These assertions read the generated source and pin its text. The face is
//! compiled and run elsewhere: `interaction_face.rs` `include!`s the checked-in
//! generated file and runs the round trips over `ridl-loopback`, including the
//! minimal `Attached + SignalReader` port that constructs the signal-only
//! interface's `Client` (design §6, RA-19), and `face_compile.rs` compiles the
//! face of inline sources with a bare `rustc`. What this file pins is the
//! shape of the text those proofs exercise.

use ridl_backend_rust::{WireEncoding, generate, generate_face_with};

#[path = "support/ir.rs"]
mod ir;

/// Whitespace-stripped copy, so an assertion is robust to how prettyplease
/// spaces and wraps a token stream.
fn dense(source: &str) -> String {
    source.chars().filter(|c| !c.is_whitespace()).collect()
}

/// The source of one generated top-level `pub mod`, so a per-interface
/// assertion cannot be satisfied by another interface's module.
fn module(source: &str, name: &str) -> String {
    let file = syn::parse_file(source).expect("generated source parses");
    let item = file
        .items
        .into_iter()
        .find(|item| matches!(item, syn::Item::Mod(m) if m.ident == name))
        .expect("generated module");
    prettyplease::unparse(&syn::File {
        shebang: None,
        attrs: Vec::new(),
        items: vec![item],
    })
}

/// The slice of `source` from `from` up to `to`, so an assertion about one
/// generated method is not satisfied by another method's body.
fn between(source: &str, from: &str, to: &str) -> String {
    let start = source
        .find(from)
        .unwrap_or_else(|| panic!("generated source has no `{from}`"));
    let rest = &source[start..];
    let end = rest
        .find(to)
        .unwrap_or_else(|| panic!("generated source has no `{to}` after `{from}`"));
    rest[..end].to_string()
}

/// The byte offset of `needle`, or a failure naming it, so two generated
/// statements can be checked for their order.
fn at(source: &str, needle: &str) -> usize {
    source
        .find(needle)
        .unwrap_or_else(|| panic!("generated source has no `{needle}`"))
}

/// The face's encoding predicates for `Cabin`, whitespace-stripped: the
/// interface's `Sizes` bound and one `Payload` bound per payload type the
/// interface uses, in declaration order, over the port type parameter `port`.
/// `prefix` is the path the face names a same-package declaration by, which is
/// one module deeper inside `blocking`.
fn cabin_where(port: &str, prefix: &str) -> String {
    let mut clause = format!("{prefix}Cabin:::ridl_rt::contract::Sizes<{port}::Encoding>,");
    for payload in ["Temperature", "Warning", "Level", "Window", "Average"] {
        clause.push_str(&format!(
            "{prefix}{payload}:::ridl_rt::payload::Payload<{port}::Encoding>,"
        ));
    }
    clause
}

fn face() -> String {
    let package = ir::compile_fixture("interaction_face.ridl");
    generate_face_with(&package, &[WireEncoding::FlatBuffers])
        .expect("generate_face_with")
        .rust_source
}

#[test]
fn each_interface_gets_its_own_face_module() {
    let source = face();
    assert!(source.contains("pub mod cabin {"), "cabin face module");
    assert!(source.contains("pub mod horn {"), "horn face module");
}

#[test]
fn the_emitter_writes_no_inner_attribute() {
    // An inner attribute inside an `include!`d file is a hard error, so the
    // emitter must never write one (design §7).
    assert!(
        !face().contains("#!["),
        "generated source has an inner attribute"
    );
}

#[test]
fn the_client_is_bound_by_every_port_its_interface_needs() {
    let d = dense(&module(&face(), "cabin"));

    // A signal needs SignalReader, an event needs EventSource, a command and
    // a query need Caller; a command or a query also needs Clock for the
    // call's deadline and Wakeable for the wait, and an event needs Wakeable
    // for the wait on the queue (the async face design, note F-10).
    assert!(
        d.contains(
            "pubstructClient<P:::ridl_rt::port::Encoded+::ridl_rt::port::SignalReader\
             +::ridl_rt::port::EventSource+::ridl_rt::port::Caller+::ridl_rt::port::Clock\
             +::ridl_rt::port::Wakeable,>"
        ),
        "Cabin client port bounds",
    );
    // The face reads the encoding of its bytes from its port, so every impl
    // of the client states the interface's size table and each payload type
    // in that encoding; the struct carries its port bounds alone.
    assert!(
        d.contains(&format!(
            "::ridl_rt::face::BindforClient<P>where{}{{typePort=P;",
            cabin_where("P", "super::")
        )),
        "the client's Bind impl carries the face's encoding predicates",
    );
    // ADR-0023 decision 5: the face holds its port by value and has no
    // lifetime parameter, so `Client::new(&mut port)` infers `P` as
    // `&mut Port` under the forwarding impls of ADR-0021 decision 11, and an
    // owned handle or a wrapper is accepted too.
    assert!(d.contains("port:P,"), "the client holds its port by value");
    assert!(
        !d.contains("Client<'a,"),
        "the client carries no lifetime parameter"
    );
}

#[test]
fn a_signal_only_interface_gets_a_client_bound_only_by_signal_reader() {
    // RA-19, in the direction design §6 gives: the signal-only interface's
    // client must not carry a `Caller` or an `EventSource` bound it does not
    // need. Task 5 turns this into a compiled proof by constructing this
    // client from a port that implements `Attached` and `SignalReader` alone.
    let horn = module(&face(), "horn");
    let d = dense(&horn);

    assert!(
        d.contains("pubstructClient<P:::ridl_rt::port::Encoded+::ridl_rt::port::SignalReader"),
        "Horn client is bound by SignalReader",
    );
    assert!(
        !d.contains("Caller"),
        "no Caller bound on a signal-only client"
    );
    assert!(
        !d.contains("EventSource"),
        "no EventSource bound on a signal-only client",
    );
    assert!(
        !d.contains("EventSink"),
        "no EventSink bound on a signal-only publisher",
    );
    // A signal read returns at once, so nothing on this client waits: no
    // deadline to read a clock for, and no interest to register.
    assert!(
        !d.contains("Clock"),
        "no Clock bound on a signal-only client"
    );
    assert!(
        !d.contains("Wakeable"),
        "no Wakeable bound on a signal-only client"
    );
    assert!(
        d.contains("pubstructPublisher<W:::ridl_rt::port::Encoded+::ridl_rt::port::SignalWriter>"),
        "a signal-only interface still gets a publisher, bound by SignalWriter alone",
    );
    assert!(
        !d.contains("Handler"),
        "a signal-only interface gets no dispatch and no serve",
    );
    assert!(
        !d.contains("pubtraitProvider"),
        "a signal-only interface gets no Provider trait",
    );
}

#[test]
fn an_event_only_interface_gets_a_client_bound_by_event_source_and_wakeable() {
    // The third bound set of note F-10: an event needs `Wakeable`, because
    // `next_event` returns a future that waits on the queue, and not `Clock`,
    // because an event has no response bound; a runtime applies its time to
    // live inside `EventSource::next`.
    let d = dense(&module(&face(), "siren"));

    assert!(
        d.contains(
            "pubstructClient<P:::ridl_rt::port::Encoded+::ridl_rt::port::EventSource\
             +::ridl_rt::port::Wakeable,>"
        ),
        "Siren client port bounds",
    );
    assert!(
        !d.contains("Clock"),
        "no Clock bound on an event-only client"
    );
    assert!(
        !d.contains("Caller"),
        "no Caller bound on an event-only client"
    );
    assert!(
        d.contains(
            "pubstructNextEvent<'a,P:::ridl_rt::port::Encoded+::ridl_rt::port::EventSource\
             +::ridl_rt::port::Wakeable,>"
        ),
        "the event future carries the same two bounds",
    );
}

#[test]
fn a_calls_only_interface_gets_a_client_bound_by_caller_clock_and_wakeable() {
    // The second bound set of note F-10 on its own: `Caller` for the send,
    // `Clock` for the deadline, `Wakeable` for the wait, and nothing for a
    // signal or an event the interface does not declare.
    let d = dense(&module(&face(), "valve"));

    assert!(
        d.contains(
            "pubstructClient<P:::ridl_rt::port::Encoded+::ridl_rt::port::Caller\
             +::ridl_rt::port::Clock+::ridl_rt::port::Wakeable"
        ),
        "Valve client port bounds",
    );
    assert!(
        !d.contains("SignalReader"),
        "no SignalReader bound on a calls-only client"
    );
    assert!(
        !d.contains("EventSource"),
        "no EventSource bound on a calls-only client"
    );
    assert!(!d.contains("NextEvent"), "no event future without an event");
}

#[test]
fn the_client_reads_a_signal_through_the_signal_reader_port() {
    let d = dense(&module(&face(), "cabin"));

    assert!(
        d.contains("pubfntemperature(&self,)->::core::result::Result<::ridl_rt::sample::Sample<super::Temperature>,"),
        "signal accessor returns a Sample of the declared payload",
    );
    assert!(
        d.contains("self.port.read(self.iface,::ridl_rt::contract::Ordinal(1u32),buf)"),
        "the accessor calls SignalReader::read"
    );
    assert!(
        d.contains("::ridl_rt::contract::Ordinal(1u32)"),
        "the signal's ordinal is read from the descriptor row",
    );
    // A payload that fails its check is reported as a detected invalid state,
    // not as a fabricated port error.
    assert!(
        d.contains("::ridl_rt::sample::Detection::InvalidValue(violation)"),
        "a constraint violation becomes Detection::InvalidValue",
    );
    assert!(
        d.contains("::ridl_rt::sample::Detection::Corrupt"),
        "malformed bytes become Detection::Corrupt",
    );
    // Before the first publication, or when the channel is invalidated with
    // no prior publication, there is no payload to check: the accessor
    // returns the init value under the port's own provenance directly,
    // without running `verify` (driftsys/ridl#517).
    assert!(
        d.contains(
            "matchraw.provenance{::ridl_rt::sample::Provenance::Init\
             |::ridl_rt::sample::Provenance::Invalid(_)\
             ifraw.len==0=>{(<super::CabinTemperatureas::ridl_rt::contract::Signal>::init(),"
        ),
        "Init and every zero-length Invalid sample return the init value \
         without verifying",
    );
    // `init()` appears twice: once for the never-published/never-set case
    // above, and once here, where a payload that fails its check substitutes
    // it. This assertion is anchored to the `Err` arm's own occurrence, not
    // to `init()` generally.
    assert!(
        d.contains(
            "Err(error)=>{(<super::CabinTemperatureas::ridl_rt::contract::Signal>::init(),\
             ::ridl_rt::sample::Provenance::Invalid("
        ),
        "the init value stands in for a payload that failed its check",
    );
}

#[test]
fn the_client_subscribes_and_polls_events_through_the_event_source_port() {
    let d = dense(&module(&face(), "cabin"));

    // `subscribe_<event>` is a method of the module's `Subscribe` trait, and
    // `next_event` of `ridl_rt::face::Events`, not inherent methods (ADR-0023
    // decision 7): a member named `subscribeWarning` or `nextEvent` compiles.
    assert!(
        d.contains("pubtraitSubscribe{")
            && d.contains(
                "fnsubscribe_warning(&mutself,)\
                 ->::core::result::Result<(),::ridl_rt::port::SubscribeError>;"
            ),
        "one subscribe method per event, declared by the per-interface trait",
    );
    // The implementation's method carries the event's doc, so the doc
    // comment sits between the impl header and the method.
    // The search stops at the blocking module, whose client has its own impl
    // of the same trait.
    let async_region = &d[..at(&d, "pubmodblocking{")];
    let implemented = async_region
        .split_once("SubscribeforClient<P>where")
        .map(|(_, rest)| rest)
        .unwrap_or_default();
    assert!(
        implemented.contains(
            "fnsubscribe_warning(&mutself,)\
             ->::core::result::Result<(),::ridl_rt::port::SubscribeError>{"
        ),
        "the async client implements Subscribe",
    );
    assert!(
        d.contains("self.port.subscribe(self.iface,&[::ridl_rt::contract::Ordinal(2u32)])"),
        "subscribe calls EventSource::subscribe"
    );
    // `next_event` returns a named future; the read itself is the internal
    // `poll_next_event`, which the future's `poll` calls after it registers
    // `Interest::Event` (the async face design, notes F-5 and F-10).
    assert!(
        d.contains(&format!(
            "::ridl_rt::face::EventsforClient<P>where{}{{typeNext<'a>=NextEvent<'a,P>whereSelf:'a;",
            cabin_where("P", "super::")
        )),
        "the async client's Events::Next is the named event future",
    );
    assert!(
        d.contains("fnnext_event(&mutself)->NextEvent<'_,P>"),
        "next_event returns the named event future",
    );
    assert!(
        d.contains(
            "pub(crate)fnpoll_next_event<P:::ridl_rt::port::Encoded\
             +::ridl_rt::port::EventSource,>(port:&mutP"
        ),
        "the event read is internal plumbing over a bare port",
    );
    assert!(d.contains("port.next("), "polling calls EventSource::next");
    let future = between(&d, "pubstructNextEvent<'a,", "pub(crate)fnsend_set_level");
    assert!(
        future.contains("typeOutput=::core::result::Result<Event,::ridl_rt::port::ReadError>;"),
        "the event future resolves to one occurrence, or the read's failure",
    );
    assert!(
        at(
            &future,
            "this.port.wake_on(::ridl_rt::port::Interest::Event("
        ) < at(&future, "poll_next_event(&mut*this.port,this.iface)"),
        "the event future registers its interest before it reads the port",
    );
    assert!(d.contains("pubenumEvent{"), "an occurrence enum");
    assert!(
        d.contains("Warning(::ridl_rt::sample::Occurrence<super::Warning>),"),
        "one variant per event, carrying the declared payload",
    );
    assert!(
        d.contains("::ridl_rt::contract::Ordinal(2u32)=>{Ok(Event::Warning("),
        "the event decoding routes the event's ordinal to its variant",
    );
    // The interface number is checked first: ordinals restart at 1 in each
    // interface, and a port is attached to a whole catalog, so an occurrence
    // of a sibling interface would otherwise be decoded as this interface's
    // payload.
    assert!(
        d.contains(
            "ifoccurrence.iface!=iface{\
             returnErr(::ridl_rt::port::ReadError::Contract(\
             ::ridl_rt::error::Contract::UnknownInteraction,),);}"
        ),
        "the poll checks the interface number before the ordinal",
    );
}

#[test]
fn the_client_sends_a_command_and_a_query_through_the_caller_port() {
    let d = dense(&module(&face(), "cabin"));

    // The public method sends when it is called and returns the call's named
    // future (the async face design, note F-4). The send, the acknowledgment
    // and the reply are internal plumbing over a bare port, so the future,
    // which holds `&mut P` and not the client, can call them (notes F-10 and
    // F-12).
    assert!(
        d.contains("pubfnset_level(&mutself,level:super::Level)->SetLevelCall<'_,P>"),
        "the command method returns its own future",
    );
    let set_level = between(&d, "pubfnset_level(&mutself", "pubfnaverage(&mutself");
    assert!(
        set_level.contains(
            "<super::CabinSetLevelas::ridl_rt::contract::Interaction>::MEMBER.call_deadline()"
        ),
        "the deadline is the member's call deadline",
    );
    assert!(
        set_level.contains("self.port.now().0.saturating_add(max.0)"),
        "the deadline is measured from the port's clock when the method is called",
    );
    assert!(
        set_level.contains("matchsend_set_level(&mutself.port,self.iface,&__arg){"),
        "the method sends through the internal send",
    );
    assert!(
        set_level.contains("Err(::ridl_rt::port::SendError::Busy)=>SetLevelPhase::Unsent(__arg),"),
        "a busy port keeps the argument for the retry",
    );
    assert!(
        set_level.contains("Err(error)=>SetLevelPhase::Failed(error),"),
        "any other send failure is a future ready with that error",
    );
    assert!(
        d.contains(
            "pub(crate)fnsend_set_level<P:::ridl_rt::port::Encoded+::ridl_rt::port::Caller>\
             (__port:&mutP,__iface:::ridl_rt::contract::InterfaceNo,level:&super::Level"
        ),
        "the command's send is internal and takes the argument by reference",
    );
    assert!(
        d.contains(&format!(
            "->::core::result::Result<SetLevelCorrelation,::ridl_rt::port::SendError>where{}{{",
            cabin_where("P", "super::")
        )),
        "the internal send returns the command's own correlation newtype",
    );
    assert!(
        d.contains("__port.command(__iface,::ridl_rt::contract::Ordinal(3u32),bytes,::core::option::Option::None,)"),
        "the command calls Caller::command"
    );
    // Scoped to the internal send's body: `dispatch` evaluates the same
    // clause, so an unscoped assertion would be satisfied by the provider
    // side and would not see a consumer that skipped it.
    let send_command = between(
        &d,
        "pub(crate)fnsend_set_level",
        "pub(crate)fnpoll_set_level_ack",
    );
    assert!(
        send_command
            .contains("<super::CabinSetLevelas::ridl_rt::contract::Command>::require(__arg)"),
        "the consumer evaluates the command's require, through the Command trait",
    );
    assert!(
        d.contains("pubfnaverage(&mutself,window:super::Window)->AverageCall<'_,P>"),
        "the query method returns its own future",
    );
    assert!(
        d.contains(
            "pub(crate)fnsend_average<P:::ridl_rt::port::Encoded+::ridl_rt::port::Caller>\
             (__port:&mutP,__iface:::ridl_rt::contract::InterfaceNo,window:&super::Window"
        ),
        "the query's send is internal and takes the argument by reference",
    );
    assert!(
        d.contains(&format!(
            "->::core::result::Result<AverageCorrelation,::ridl_rt::port::SendError>where{}{{",
            cabin_where("P", "super::")
        )),
        "the internal send returns the query's own correlation newtype",
    );
    assert!(
        d.contains("__port.query(__iface,::ridl_rt::contract::Ordinal(4u32),bytes,::core::option::Option::None,)"),
        "the query calls Caller::query"
    );
    assert!(
        d.contains(
            "pub(crate)fnpoll_average_reply<P:::ridl_rt::port::Encoded+::ridl_rt::port::Caller,>\
             (port:&mutP,correlation:AverageCorrelation"
        ),
        "the reply read is internal, typed by its query",
    );
    assert!(
        d.contains("port.reply("),
        "the reply read calls Caller::reply"
    );
    let send_query = between(
        &d,
        "pub(crate)fnsend_average",
        "pub(crate)fnpoll_average_reply",
    );
    assert!(
        send_query.contains("<super::CabinAverageas::ridl_rt::contract::Query>::require(__arg)"),
        "the consumer evaluates the query's require, through the Query trait",
    );

    // The reply's own check failures map to the two call errors, in the same
    // split the dispatch side uses.
    let reply = between(
        &d,
        "pub(crate)fnpoll_average_reply",
        "pub(crate)fnpoll_next_event",
    );
    assert!(
        reply.contains("::ridl_rt::error::Contract::InvalidValue(violation)"),
        "a reply that breaks a typl constraint is an InvalidValue contract error",
    );
    assert!(
        reply.contains("::ridl_rt::error::Transport::Corrupt"),
        "malformed reply bytes are a transport corruption",
    );
    assert!(
        d.contains(
            "pub(crate)fnpoll_set_level_ack<P:::ridl_rt::port::Encoded+::ridl_rt::port::Caller,>\
             (port:&mutP,correlation:SetLevelCorrelation"
        ),
        "the acknowledgment read is internal, per command, and takes that command's newtype",
    );
    assert!(
        d.contains("port.ack(correlation.0)"),
        "the acknowledgment read calls Caller::ack through the newtype"
    );
}

/// The state machine of note F-4, as the emitter writes it for a command and
/// for a query: the phases, the register-then-read order of every poll, the
/// two deadline paths (a call unsent at its deadline, and a sent call whose
/// deadline the future hands to the port), and the `forget` on drop.
#[test]
fn each_call_returns_a_named_future_that_forgets_its_call_on_drop() {
    let d = dense(&module(&face(), "cabin"));
    let bounds = "::ridl_rt::port::Encoded+::ridl_rt::port::Caller\
                  +::ridl_rt::port::Clock+::ridl_rt::port::Wakeable";
    let clause = cabin_where("P", "super::");

    assert!(
        d.contains(&format!(
            "pubstructSetLevelCall<'a,P:{bounds},>{{port:&'amutP,iface:::ridl_rt::contract::InterfaceNo,phase:SetLevelPhase,\
             deadline:::core::option::Option<::ridl_rt::sample::Timestamp>,}}"
        )),
        "the command future holds the port, the interface number, its phase and its deadline, and nothing else",
    );
    // The variants one by one, because each carries a doc comment that the
    // whitespace-stripped source keeps between them.
    let phases = between(&d, "enumSetLevelPhase{", "impl<");
    for variant in [
        "Unsent(super::Level),",
        "Waiting(SetLevelCorrelation),",
        "Failed(::ridl_rt::port::SendError),",
        "Done,}",
    ] {
        assert!(
            phases.contains(variant),
            "the phases are unsent with the argument, waiting with the correlation, \
             failed at the send, and done; `{variant}` is missing"
        );
    }
    let set_level = between(&d, "pubstructSetLevelCall<'a,", "pubstructAverageCall<'a,");
    assert!(
        set_level.contains(&format!(
            "impl<P:{bounds},>::core::future::FutureforSetLevelCall<'_,P>where{clause}{{\
             typeOutput=::core::result::Result<(),::ridl_rt::error::ClientError>;"
        )),
        "a command's future resolves to the delivery result under ClientError",
    );
    // Register, then read (note F-5): the slot interest before the retry of
    // the send, and the outcome interest before the acknowledgment is read.
    assert!(
        at(
            &set_level,
            "this.port.wake_on(::ridl_rt::port::Interest::Slot,cx.waker());"
        ) < at(
            &set_level,
            "send_set_level(&mut*this.port,this.iface,&__arg)"
        ),
        "the unsent phase registers Interest::Slot before it retries the send",
    );
    assert!(
        at(
            &set_level,
            "this.port.wake_on(::ridl_rt::port::Interest::Outcome(correlation.0),cx.waker(),);"
        ) < at(
            &set_level,
            "poll_set_level_ack(&mut*this.port,correlation,)"
        ),
        "the waiting phase registers Interest::Outcome before it reads the acknowledgment",
    );
    // The deadline outcomes: unsent is `Send(Busy)`; sent is whatever
    // the port returns, after the future handed the deadline to the port with
    // `expire_at`. The future never produces an expired variant itself; the
    // blocking client does, at its own timeout.
    assert!(
        set_level
            .contains("::ridl_rt::error::ClientError::Send(::ridl_rt::port::SendError::Busy,)"),
        "a call still unsent at its deadline resolves to Send(Busy)",
    );
    assert!(
        set_level.contains("this.port.expire_at(correlation.0,deadline);"),
        "a command sent on a retry hands its deadline to the port",
    );
    assert!(
        !set_level.contains("::ridl_rt::error::Transport::Undelivered")
            && !set_level.contains("::ridl_rt::error::Transport::Timeout"),
        "a sent command's future never produces an expired outcome itself",
    );
    assert!(
        d[at(&d, "pubmodblocking{")..].contains("::ridl_rt::error::Transport::Undelivered"),
        "the blocking command still answers Undelivered at its own timeout",
    );
    assert!(
        set_level.contains(&format!(
            "impl<P:{bounds},>::core::ops::DropforSetLevelCall<'_,P>{{fndrop(&mutself){{\
             ifletSetLevelPhase::Waiting(correlation)=&self.phase{{\
             self.port.forget(correlation.0);}}}}}}"
        )),
        "dropping the future while it waits forgets the call, and only then",
    );
    assert!(
        at(&set_level, "this.port.forget(correlation.0);")
            < at(&set_level, "::core::ops::DropforSetLevelCall"),
        "a future that leaves the waiting phase in poll forgets the call there, so drop has nothing to forget",
    );

    let average = between(&d, "pubstructAverageCall<'a,", "pubstructNextEvent<'a,");
    assert!(
        average.contains(
            "typeOutput=::core::result::Result<super::Average,::ridl_rt::error::ClientError"
        ),
        "a query's future resolves to the decoded reply under ClientError",
    );
    assert!(
        average.contains("this.port.expire_at(correlation.0,deadline);"),
        "a sent query hands its deadline to the port",
    );
    assert!(
        !average.contains("::ridl_rt::error::Transport::Timeout")
            && !average.contains("::ridl_rt::error::Transport::Undelivered"),
        "a sent query's future never produces an expired outcome itself",
    );
    assert!(
        d[at(&d, "pubmodblocking{")..].contains("::ridl_rt::error::Transport::Timeout"),
        "the blocking query still answers Timeout at its own timeout",
    );
    assert!(
        average.contains("Err(error)=>Err(::ridl_rt::error::ClientError::Read(error)),"),
        "a port failure while the reply is read is ClientError::Read",
    );
    assert!(
        !set_level.contains("ClientError::Read"),
        "an acknowledgment read cannot fail, so a command's future has no Read arm",
    );
    assert!(
        average.contains("::core::ops::DropforAverageCall<'_,P>"),
        "the query future forgets on drop too",
    );
}

/// `serve` of note F-7: the handler by value, the provider by `&mut`, the
/// served set registered when the function is called, the claim interest
/// registered before every pass, at most 32 claims taken in one poll, and the
/// handler's failure as the value the future resolves to.
#[test]
fn serve_returns_a_future_over_the_internal_dispatch_step() {
    let d = dense(&module(&face(), "cabin"));
    let bounds = "H:::ridl_rt::port::Encoded+::ridl_rt::port::Handler\
                  +::ridl_rt::port::Wakeable,P:Provider";
    let clause = cabin_where("H", "super::");

    assert!(
        d.contains(&format!(
            "pubfnserve<H,P>(muth:H,p:&mutP)->Serve<'_,H,P>where{bounds},{clause}{{"
        )),
        "serve's signature",
    );
    let serve = between(&d, "pubfnserve<H,P>", "pubstructServe<'a,");
    assert!(
        serve.contains("&[::ridl_rt::contract::Ordinal(3u32),::ridl_rt::contract::Ordinal(4u32)]"),
        "serve registers the interface's command and query ordinals, and nothing else",
    );
    assert!(
        serve.contains("Err(error)=>ServeState::Refused(error),"),
        "a refused Handler::serve is a future ready with the refusal",
    );
    assert!(
        d.contains(&format!(
            "pubstructServe<'a,{bounds},>\
             wheresuper::Cabin:::ridl_rt::contract::Sizes<H::Encoding>,\
             {{handler:H,provider:&'amutP,\
             buf:<super::Cabinas::ridl_rt::contract::Sizes<H::Encoding>>::ClaimBuffer,\
             state:ServeState,}}"
        )),
        "the serve future holds the handler by value, the provider by &mut, and the claim buffer inline",
    );
    assert!(
        d.contains(&format!(
            "impl<{bounds},>::core::marker::UnpinforServe<'_,H,P>where{clause}{{}}"
        )),
        "the serve future is Unpin whatever the handler type, because nothing in it is pinned",
    );
    let future = between(&d, "::core::future::FutureforServe<'_,H,P>", "fnpoll(");
    assert!(
        future.contains(
            "typeOutput=::core::result::Result<::core::convert::Infallible,::ridl_rt::error::ProviderError"
        ),
        "serve never resolves to Ok",
    );
    let poll = d[at(&d, "::core::future::FutureforServe<'_,H,P>")..].to_string();
    assert!(
        at(
            &poll,
            "this.handler.wake_on(::ridl_rt::port::Interest::Claim(\
             <super::Cabinas::ridl_rt::contract::Interface>::NUMBER,),cx.waker(),);"
        ) < at(
            &poll,
            "dispatch(&mutthis.handler,&mut*this.provider,\
             ::core::convert::AsMut::as_mut(&mutthis.buf),&mutbudget,)"
        ),
        "each poll registers Interest::Claim before it settles claims",
    );
    assert!(
        d.contains("constSERVE_BUDGET:usize=32;"),
        "one poll takes at most 32 claims (driftsys/ridl#568)",
    );
    assert!(
        poll.contains(
            "letmutbudget=SERVE_BUDGET;matchdispatch(&mutthis.handler,&mut*this.provider,\
             ::core::convert::AsMut::as_mut(&mutthis.buf),&mutbudget,)\
             {Ok(_)=>{ifbudget==0{cx.waker().wake_by_ref();}\
             ::core::task::Poll::Pending}"
        ),
        "a poll that spent its budget wakes itself and is Pending; one that found no \
         claim left is Pending without waking, whatever the count",
    );
    assert!(
        poll.contains("::ridl_rt::error::ProviderError::Claim(error)"),
        "the handler port's failure is the value the future resolves to",
    );
    assert!(
        poll.contains("::ridl_rt::error::ProviderError::Serve(error)"),
        "the refusal is the value the future resolves to",
    );
}

/// ADR-0023 decision 8: `Bind::new` of `Client` and of `Publisher`, and
/// `serve`, compare the port's catalog with the interface's `CATALOG` through
/// the module's `check_catalog` before they store or use the port, and the
/// blocking client and `blocking::serve` reach that comparison through the
/// async face rather than repeating it. Each `new` and each `serve` states the
/// panic under `# Panics`.
#[test]
fn bind_new_and_serve_check_the_ports_catalog() {
    let source = module(&face(), "cabin");
    let d = dense(&source);

    assert!(
        d.contains(
            "fncheck_catalog(found:&::ridl_rt::contract::CatalogRef){letexpected=\
             <super::Cabinas::ridl_rt::contract::Interface>::CATALOG;if*found!=*expected{\
             ::core::panic!("
        ),
        "check_catalog compares the whole CatalogRef with the interface's CATALOG and panics",
    );
    let check = "check_catalog(::ridl_rt::port::Attached::catalog(&port));";

    let client = between(&d, "::ridl_rt::face::BindforClient<P>where", "Client{port,");
    assert!(
        client.contains(check),
        "the client's new checks the port before it stores it"
    );
    let publisher = between(
        &d,
        "::ridl_rt::face::BindforPublisher<W>where",
        "Publisher{port,",
    );
    assert!(
        publisher.contains(check),
        "the publisher's new checks the port before it stores it"
    );

    let serve = between(&d, "pubfnserve<H,P>", "pubstructServe<'a,");
    assert!(
        at(
            &serve,
            "check_catalog(::ridl_rt::port::Attached::catalog(&h));"
        ) < at(&serve, "h.serve("),
        "serve checks the handler port before it registers the members",
    );

    let blocking = d[at(&d, "pubmodblocking{")..].to_string();
    assert!(
        !blocking.contains("check_catalog"),
        "the blocking face reaches the check through the async face, once"
    );
    assert_eq!(
        d.matches("check_catalog(").count(),
        4,
        "one definition and three calls: Client::new, Publisher::new and serve"
    );

    // Five rustdocs state the panic: the three `new`s and the two `serve`s.
    assert_eq!(
        source.matches("# Panics").count(),
        5,
        "each new and each serve documents the panic:\n{source}"
    );
    assert!(
        source.contains("port.catalog() == <Cabin as ridl_rt::contract::Interface>::CATALOG"),
        "the rustdoc names the comparison a program can make first"
    );
}

/// The `blocking` module of the async face design's notes F-10 and F-11:
/// under the crate's `std` feature, for an interface that declares an event,
/// a command or a query; its `Client` repeats the async client's bounds; its
/// `serve` exists only with a command or a query.
#[test]
fn the_blocking_module_follows_the_interface() {
    let source = face();
    let bounds = "::ridl_rt::port::Encoded+::ridl_rt::port::SignalReader\
                  +::ridl_rt::port::EventSource+::ridl_rt::port::Caller\
                  +::ridl_rt::port::Clock+::ridl_rt::port::Wakeable";

    let cabin = dense(&module(&source, "cabin"));
    assert!(
        cabin.contains(r#"#[cfg(feature="std")]pubmodblocking{"#),
        "cabin's blocking module is under the std feature",
    );
    // The blocking module is the last item of the interface's module, so
    // the text from its header to the end of the module is its own.
    let blocking = &cabin[at(&cabin, "pubmodblocking{")..];
    assert!(
        blocking.contains(&format!(
            "pubstructClient<P:{bounds},>{{inner:super::Client<P>,\
             timeout:::core::option::Option<::std::time::Duration>,}}"
        )),
        "the blocking client repeats the async client's bounds and holds it with the timeout",
    );
    assert!(
        blocking.contains("pubfnserve<H,P>(h:H,p:&mutP,timeout:"),
        "cabin declares calls, so its blocking module has a serve",
    );

    let siren = dense(&module(&source, "siren"));
    let blocking = &siren[at(&siren, "pubmodblocking{")..];
    assert!(
        blocking.contains(
            "pubstructClient<P:::ridl_rt::port::Encoded+::ridl_rt::port::EventSource\
             +::ridl_rt::port::Wakeable,>{inner:super::Client<P>,"
        ),
        "an event-only interface's blocking client repeats its async client's two bounds",
    );
    assert!(
        blocking.contains(
            "::ridl_rt::face::EventsforClient<P>where\
             super::super::Siren:::ridl_rt::contract::Sizes<P::Encoding>,\
             super::super::Warning:::ridl_rt::payload::Payload<P::Encoding>,\
             {typeNext<'a>=::core::result::Result<\
             ::core::option::Option<super::Event>,::ridl_rt::port::ReadError,>whereSelf:'a;"
        ),
        "an event-only interface has a blocking client, whose Events::Next is the owned result",
    );
    assert!(
        !blocking.contains("pubfnserve"),
        "and no blocking serve, because it declares no call",
    );

    let horn = dense(&module(&source, "horn"));
    assert!(
        !horn.contains("pubmodblocking"),
        "a signal-only interface has no blocking module: nothing in its client waits",
    );
}

#[test]
fn the_publisher_writes_signals_and_raises_events() {
    let d = dense(&module(&face(), "cabin"));

    assert!(
        d.contains("pubstructPublisher<W:::ridl_rt::port::Encoded+::ridl_rt::port::SignalWriter+::ridl_rt::port::EventSink"),
        "Cabin publisher port bounds",
    );
    assert!(
        d.contains("port:W,"),
        "the publisher holds its port by value"
    );
    assert!(
        d.contains("pubfntemperature(&mutself,value:super::Temperature,)"),
        "one publish method per signal",
    );
    assert!(
        d.contains("self.port.set(self.iface,::ridl_rt::contract::Ordinal(1u32),bytes)"),
        "publishing calls SignalWriter::set"
    );
    // `invalidate_<signal>` is a method of the module's `Invalidate` trait,
    // and `commit` of `ridl_rt::face::Publish` (ADR-0023 decision 7).
    assert!(
        d.contains("pubtraitInvalidate{")
            && d.contains(
                "fninvalidate_temperature(&mutself,)\
                 ->::core::result::Result<(),::ridl_rt::port::WriteError>;"
            ),
        "one invalidate method per signal, declared by the per-interface trait",
    );
    assert!(
        d.contains(&format!(
            "InvalidateforPublisher<W>where{}{{fninvalidate_temperature(&mutself,)",
            cabin_where("W", "super::")
        )),
        "the publisher implements Invalidate",
    );
    assert!(
        d.contains("self.port.invalidate(self.iface,::ridl_rt::contract::Ordinal(1u32))"),
        "invalidate calls SignalWriter::invalidate"
    );
    assert!(
        d.contains("pubfnwarning(&mutself,value:super::Warning,)"),
        "one raise method per event",
    );
    assert!(
        d.contains("self.port.raise(self.iface,::ridl_rt::contract::Ordinal(2u32),bytes,::core::option::Option::None,)"),
        "raising calls EventSink::raise"
    );
    assert!(
        d.contains(&format!(
            "::ridl_rt::face::PublishforPublisher<W>where{}{{",
            cabin_where("W", "super::")
        )) && d.contains("fncommit(&mutself){ifself.iface==<super::Cabinas::ridl_rt::contract::Interface>::NUMBER{self.port.commit()}else{self.port.commit_interface(self.iface)}}"),
        "the publisher commits through Publish, and commit calls SignalWriter::commit"
    );
}

/// ADR-0023 decision 7 (driftsys/ridl#580): the face's fixed methods are
/// trait methods and only the member methods are inherent, so a member may
/// carry a fixed name; the emitter's own calls go through the traits' paths;
/// and each interface module carries a `prelude` that re-exports exactly the
/// traits its types implement.
#[test]
fn the_fixed_methods_are_trait_methods_and_the_prelude_follows_the_interface() {
    let source = face();

    let cabin = dense(&module(&source, "cabin"));
    assert!(
        !cabin.contains("pubfnnew(")
            && !cabin.contains("pubfnnext_event(")
            && !cabin.contains("pubfncommit(")
            && !cabin.contains("pubfnwith_timeout(")
            && !cabin.contains("pubfnset_timeout(")
            && !cabin.contains("pubfnsubscribe_")
            && !cabin.contains("pubfninvalidate_"),
        "no fixed or derived method of the face is inherent",
    );
    assert!(
        cabin.contains(&format!(
            "::ridl_rt::face::BindforClient<P>where{}{{typePort=P;",
            cabin_where("P", "super::")
        )) && cabin.contains(&format!(
            "::ridl_rt::face::BindforPublisher<W>where{}{{typePort=W;",
            cabin_where("W", "super::")
        )),
        "both faces bind through Bind",
    );
    let blocking = &cabin[at(&cabin, "pubmodblocking{")..];
    assert!(
        blocking.contains(&format!(
            "::ridl_rt::face::BindforClient<P>where{}{{typePort=P;",
            cabin_where("P", "super::super::")
        )) && blocking.contains("inner:<super::Client<P>as::ridl_rt::face::Bind>::new(port),"),
        "the blocking client binds through Bind, and builds the async one through Bind's path",
    );
    assert!(
        blocking.contains(&format!(
            "::ridl_rt::face::TimeoutforClient<P>where{}{{",
            cabin_where("P", "super::super::")
        )) && blocking.contains("fnwith_timeout(mutself,timeout:::std::time::Duration)->Self")
            && blocking.contains(
                "fnset_timeout(&mutself,timeout:::core::option::Option<::std::time::Duration>,)"
            ),
        "the blocking client's timeout methods are Timeout's",
    );
    assert!(
        blocking.contains(&format!(
            "super::SubscribeforClient<P>where{}{{",
            cabin_where("P", "super::super::")
        )) && blocking.contains("super::Subscribe::subscribe_warning(&mutself.inner)")
            && blocking.contains("::ridl_rt::face::Events::next_event(&mutself.inner)"),
        "the blocking client delegates to the async one through the traits' paths",
    );
    assert!(
        cabin.contains(
            r#"pubmodprelude{pubuse::ridl_rt::face::Bind;pubuse::ridl_rt::face::Events;pubusesuper::Subscribeas_;pubuse::ridl_rt::face::Publish;pubusesuper::Invalidateas_;#[cfg(feature="std")]pubuse::ridl_rt::face::Timeout;}"#
        ),
        "cabin's prelude re-exports every face trait: it has a signal, an event and a blocking module",
    );
    assert!(
        at(&cabin, "pubmodprelude{") < at(&cabin, "pubmodblocking{"),
        "the prelude precedes the blocking module, which stays the module's last item",
    );

    let horn = dense(&module(&source, "horn"));
    assert!(
        horn.contains(
            "pubmodprelude{pubuse::ridl_rt::face::Bind;pubuse::ridl_rt::face::Publish;pubusesuper::Invalidateas_;}"
        ),
        "a signal-only interface's prelude has no Events, no Subscribe and no Timeout",
    );

    let siren = dense(&module(&source, "siren"));
    assert!(
        siren.contains(
            r#"pubmodprelude{pubuse::ridl_rt::face::Bind;pubuse::ridl_rt::face::Events;pubusesuper::Subscribeas_;#[cfg(feature="std")]pubuse::ridl_rt::face::Timeout;}"#
        ),
        "an event-only interface's prelude has no Publish and no Invalidate",
    );

    let valve = dense(&module(&source, "valve"));
    assert!(
        valve.contains(
            r#"pubmodprelude{pubuse::ridl_rt::face::Bind;#[cfg(feature="std")]pubuse::ridl_rt::face::Timeout;}"#
        ),
        "a calls-only interface's prelude has Bind and Timeout alone",
    );
}

/// The two generated traits follow the interface: `Subscribe` is emitted only
/// with an event, `Invalidate` only with a signal, and the rustdoc on a
/// `Client`, a `Publisher` and a `blocking::Client` names only the traits that
/// type implements (ADR-0023 decision 7).
#[test]
fn no_subscribe_without_an_event_and_no_invalidate_without_a_signal() {
    let source = face();

    // Horn declares a signal and no event: no `Subscribe`, no `Events`, and
    // the client's rustdoc names neither.
    let horn = dense(&module(&source, "horn"));
    assert!(
        !horn.contains("Subscribe") && !horn.contains("next_event"),
        "a signal-only interface emits no Subscribe and no next_event, in code or in rustdoc",
    );
    assert!(
        horn.contains("pubtraitInvalidate{"),
        "a signal-only interface emits Invalidate",
    );

    // Siren declares an event and no signal: no `Invalidate`, no `Publish`,
    // and the publisher's rustdoc names neither.
    let siren = dense(&module(&source, "siren"));
    assert!(
        !siren.contains("Invalidate") && !siren.contains("commit"),
        "an event-only interface emits no Invalidate and no commit, in code or in rustdoc",
    );
    assert!(
        siren.contains("pubtraitSubscribe{"),
        "an event-only interface emits Subscribe",
    );

    // Valve declares calls only: neither trait, and the two clients' rustdoc
    // names neither.
    let valve = dense(&module(&source, "valve"));
    assert!(
        !valve.contains("Subscribe")
            && !valve.contains("Invalidate")
            && !valve.contains("next_event")
            && !valve.contains("commit"),
        "a calls-only interface emits neither trait, in code or in rustdoc",
    );

    // The positive side: the prelude's rustdoc lists the methods of the
    // traits it re-exports, and the blocking client's rustdoc names the event
    // traits where the interface declares an event.
    let prelude_doc = |module: &str| {
        let start = at(module, "Thetraitsaconsumerofinterface");
        let end = start + at(&module[start..], "pubmodprelude{");
        module[start..end].to_string()
    };
    let cabin = dense(&module(&source, "cabin"));
    assert!(
        prelude_doc(&cabin).contains(
            "`new`,`next_event`,`subscribe_<event>`,`commit`,`invalidate_<signal>`,`with_timeout`,`set_timeout`"
        ),
        "cabin's prelude rustdoc lists the methods of every trait it re-exports",
    );
    assert!(
        prelude_doc(&horn).contains("`new`,`commit`,`invalidate_<signal>`—"),
        "horn's prelude rustdoc lists new, commit and invalidate_<signal> alone",
    );
    assert!(
        prelude_doc(&siren)
            .contains("`new`,`next_event`,`subscribe_<event>`,`with_timeout`,`set_timeout`"),
        "siren's prelude rustdoc lists the event methods and the timeout methods",
    );
    assert!(
        prelude_doc(&valve).contains("`new`,`with_timeout`,`set_timeout`"),
        "valve's prelude rustdoc lists new and the timeout methods alone",
    );
    let blocking = &cabin[at(&cabin, "pubmodblocking{")..];
    assert!(
        blocking.contains(
            "`with_timeout`and`set_timeout`are`ridl_rt::face::Timeout`'s,`next_event`is`ridl_rt::face::Events`'sand`subscribe_<event>`istheparentmodule's`Subscribe`'s,allinscope"
        ),
        "cabin's blocking client rustdoc names Timeout, Events and Subscribe",
    );
}

#[test]
fn the_provider_trait_carries_the_settled_method_signatures() {
    let d = dense(&module(&face(), "cabin"));

    // A command returns nothing (design §6: a command has no failure the
    // application reports), and a query returns its declared reply type.
    assert!(d.contains("pubtraitProvider{"), "the Provider trait");
    assert!(
        d.contains("fnset_level(&mutself,level:&super::Level);"),
        "the command provider method returns nothing",
    );
    assert!(
        d.contains("fnaverage(&mutself,window:&super::Window)->super::Average;"),
        "the query provider method returns its declared reply",
    );
    // The by-reference choice stands on `serve` reading the argument again;
    // the generated payload types do derive `Clone` (driftsys/ridl#486).
    assert!(
        !dense(&face()).contains("implementneither`Copy`nor`Clone`"),
        "the Provider doc does not claim the payload types have no Copy and no Clone",
    );
}

/// The face of `stream_face.ridl`: `Log` declares a query whose reply is a
/// stream of a named struct, beside a plain command; `Plain` declares a query
/// with a named reply and no stream.
fn stream_face() -> String {
    let package = ir::compile_fixture("stream_face.ridl");
    generate_face_with(&package, &[WireEncoding::FlatBuffers])
        .expect("generate_face_with")
        .rust_source
}

/// The face's encoding predicates for `Log`, whitespace-stripped, over the
/// port type parameter `P`: the interface's `Sizes` bound, then one `Payload`
/// bound per payload type the interface uses, the stream's element included.
fn log_where() -> String {
    let mut clause = "super::Log:::ridl_rt::contract::Sizes<P::Encoding>,".to_string();
    for payload in [
        "Level",
        "LogUploadParams",
        "Reading",
        "LogSummarizeParams",
        "Summary",
        "LogCheckedParams",
        "LogPipeParams",
    ] {
        clause.push_str(&format!(
            "super::{payload}:::ridl_rt::payload::Payload<P::Encoding>,"
        ));
    }
    clause
}

/// A query whose reply is a stream of named elements gets the caller side of
/// the face: the client method returning the call's future, and the stream
/// value that future resolves to, with the pull API and `async fn next`. The
/// `StreamCaller` bound is added to the `Client` of the interface that
/// declares the stream member, and to no other.
#[test]
fn a_streamed_reply_of_named_elements_gets_a_client_method_and_a_stream() {
    let source = stream_face();
    let log = dense(&module(&source, "log"));
    let plain = dense(&module(&source, "plain"));

    let stream_bounds = "::ridl_rt::port::Encoded+::ridl_rt::port::Caller\
                         +::ridl_rt::port::StreamCaller+::ridl_rt::port::Clock\
                         +::ridl_rt::port::Wakeable";
    assert!(
        log.contains(&format!("pubstructClient<P:{stream_bounds},>")),
        "the client of an interface with a stream member is bound on StreamCaller:\n{log}"
    );
    assert!(
        plain.contains(
            "pubstructClient<P:::ridl_rt::port::Encoded+::ridl_rt::port::Caller\
             +::ridl_rt::port::Clock+::ridl_rt::port::Wakeable,>"
        ),
        "the client of an interface without a stream member carries no stream bound:\n{plain}"
    );
    assert!(
        !plain.contains("StreamCaller"),
        "nothing in the face of an interface without a stream names StreamCaller:\n{plain}"
    );

    // The client method sends when it is called and returns the call's
    // future, as a plain query's does.
    assert!(
        log.contains("pubfnhistory(&mutself,limit:super::Level)->HistoryCall<'_,P>{"),
        "the client method returns the call's future:\n{log}"
    );

    // The future resolves to the stream, which holds the port, the
    // correlation and the element's buffer inline.
    let future = between(&log, "pubstructHistoryCall<", "pubstructHistoryStream<");
    assert!(
        future.contains(
            "typeOutput=::core::result::Result<HistoryStream<'a,P>,::ridl_rt::error::ClientError,>;"
        ),
        "the future resolves to the stream:\n{future}"
    );
    let stream = between(&log, "pubstructHistoryStream<", "pubtraitProvider{");
    assert!(
        stream.starts_with(&format!(
            "pubstructHistoryStream<'a,P:{stream_bounds},>where\
             super::Reading:::ridl_rt::payload::Payload<P::Encoding>,{{\
             port:&'amutP,correlation:HistoryCorrelation,\
             buffer:<super::Readingas::ridl_rt::payload::Payload<P::Encoding>>::Buffer,\
             state:StreamState,}}"
        )),
        "the stream holds the port, the correlation and the element buffer inline:\n{stream}"
    );
    assert!(
        stream.contains(
            "pubfnpoll_next(&mutself,cx:&mut::core::task::Context<'_>,)\
             ->::core::task::Poll<::core::option::Option<::core::result::Result<\
             super::Reading,::ridl_rt::error::ClientError>,>,>{"
        ),
        "the stream has the pull API:\n{stream}"
    );
    assert!(
        stream.contains(
            "pubasyncfnnext(&mutself,)->::core::option::Option<\
             ::core::result::Result<super::Reading,::ridl_rt::error::ClientError>,>{"
        ),
        "the stream has `async fn next`, outside any cfg:\n{stream}"
    );
    // Every impl of the stream carries the face's encoding predicates, as
    // every impl of the client does.
    assert!(
        stream.contains(&format!("HistoryStream<'_,P>where{}{{", log_where())),
        "the stream's impls carry the face's encoding predicates:\n{stream}"
    );
    // Dropping the stream before its end forgets the call, which interrupts
    // the stream; the `Drop` impl repeats the struct's bounds exactly.
    assert!(
        stream.contains(&format!(
            "impl<P:{stream_bounds},>::core::ops::DropforHistoryStream<'_,P>where\
             super::Reading:::ridl_rt::payload::Payload<P::Encoding>,{{\
             fndrop(&mutself){{ifself.state!=StreamState::Done{{\
             self.port.forget(self.correlation.0);}}}}}}"
        )),
        "dropping the stream forgets the call unless it is done:\n{stream}"
    );

    // The blocking client carries nothing for the stream query.
    let blocking = between(&log, "pubmodblocking{", "pubfnserve<");
    assert!(
        !blocking.contains("history"),
        "the blocking module carries nothing for the stream query:\n{blocking}"
    );
}

/// The provider side of a query whose reply is a stream of named elements:
/// `Provider` names the source the method returns as an associated type, the
/// method returns it, and `serve` registers the member and is bound on
/// `StreamHandler`. The bound is added to the `serve` of the interface that
/// declares the stream member, and to no other.
#[test]
fn a_streamed_reply_of_named_elements_gets_a_provider_source_and_a_serve_arm() {
    let source = stream_face();
    let log = dense(&module(&source, "log"));
    let plain = dense(&module(&source, "plain"));

    let provider = between(&log, "pubtraitProvider{", "pub(crate)fndispatch<");
    assert!(
        provider.contains("typeHistory:::ridl_rt::face::Source<Item=super::Reading>;"),
        "the provider names the source of the stream as an associated type:\n{provider}"
    );
    assert!(
        provider.contains("fnhistory(&mutself,limit:&super::Level)->Self::History;"),
        "the provider method returns the source:\n{provider}"
    );
    assert!(
        provider.contains("fnclear(&mutself,level:&super::Level);"),
        "the command keeps its method:\n{provider}"
    );

    let handler_bounds = "H:::ridl_rt::port::Encoded+::ridl_rt::port::Handler\
                          +::ridl_rt::port::Wakeable+::ridl_rt::port::StreamHandler,P:Provider";
    assert!(
        log.contains(&format!(
            "pubfnserve<H,P>(muth:H,p:&mutP)->Serve<'_,H,P>where{handler_bounds}"
        )),
        "the serve of an interface with a stream member is bound on StreamHandler:\n{log}"
    );
    assert!(
        log.contains(
            "h.serve(<super::Logas::ridl_rt::contract::Interface>::NUMBER,\
                      &[::ridl_rt::contract::Ordinal(2u32),::ridl_rt::contract::Ordinal(3u32),::ridl_rt::contract::Ordinal(4u32),::ridl_rt::contract::Ordinal(6u32),::ridl_rt::contract::Ordinal(1u32),::ridl_rt::contract::Ordinal(5u32),],)"
        ),
        "serve registers the stream query beside the command:\n{log}"
    );
    let blocking_serve = between(&log, "pubmodblocking{", "letmut__serve=super::serve(h,p);");
    assert!(
        blocking_serve.contains(
            "H:::ridl_rt::port::Encoded+::ridl_rt::port::Handler+::ridl_rt::port::Wakeable\
             +::ridl_rt::port::StreamHandler,P:super::Provider,"
        ),
        "the blocking serve repeats the stream bound:\n{blocking_serve}"
    );
    assert!(
        !plain.contains("StreamHandler") && !plain.contains("Source"),
        "nothing in the face of an interface without a stream names StreamHandler or Source:\n{plain}"
    );
}

/// Every slot of a stream or an upload is boxed, so an idle slot is one
/// pointer in the server object whatever the limit of its member. The five
/// forms of slot and the slot of a duplex reply are named here; a slot held
/// inline fails its line.
#[test]
fn every_slot_of_a_stream_or_an_upload_is_boxed() {
    let source = stream_face();
    let log = dense(&module(&source, "log"));
    let docs = dense(&module(&source, "docs"));
    let boxed = |field: &str, slot: &str| format!("{field}:__RidlSlot<{slot}<");
    for face in [&log, &docs] {
        assert!(
            face.contains("type__RidlSlot<S>=::core::option::Option<::std::boxed::Box<S>>;"),
            "a slot is boxed:\n{face}"
        );
    }
    for (face, field, slot) in [
        (&log, "history", "StreamSlot"),
        (&log, "upload", "InputSlot"),
        (&log, "summarize", "__RidlSummarizeUpload"),
        (&log, "pipe", "__RidlPipeUpload"),
        (&log, "reply", "__RidlPipeReply"),
        (&docs, "fetch", "ByteStreamSlot"),
        (&docs, "put", "ByteInputSlot"),
    ] {
        let line = boxed(field, slot);
        assert!(face.contains(&line), "`{line}` is in the face:\n{face}");
    }
}

/// A member with a limit above the default ceiling of a call has a boxed slot
/// as any other member does, for a byte stream and for a stream of named
/// elements, so its limit adds nothing to an idle server object.
#[test]
fn a_slot_of_a_member_with_a_raised_limit_is_boxed() {
    let mut package = ir::compile_fixture("stream_face.ridl");
    for (interface, member) in [("Docs", "fetch"), ("Log", "history")] {
        package
            .interfaces
            .iter_mut()
            .find(|i| i.name == interface)
            .and_then(|i| i.interactions.iter_mut().find(|m| m.name == member))
            .expect("the member of the fixture")
            .limit = Some(40_000);
    }
    let source = generate_face_with(&package, &[WireEncoding::FlatBuffers])
        .expect("generate_face_with")
        .rust_source;
    let docs = dense(&module(&source, "docs"));
    let log = dense(&module(&source, "log"));
    for (face, line) in [
        (&docs, "fetch:__RidlSlot<ByteStreamSlot<P::Fetch,40000>>"),
        (&docs, "streams.fetch=Some(__ridl_boxed(||ByteStreamSlot{"),
        (&log, "history:__RidlSlot<StreamSlot<"),
        (&log, "streams.history=Some(__ridl_boxed(||StreamSlot{"),
    ] {
        assert!(face.contains(line), "`{line}` is in the face:\n{face}");
    }
}

/// A slot holds its buffer inline, so the expression that builds one needs a
/// stack frame of about that buffer. Every slot is built by one helper that is
/// never inlined, so that only the start of a stream or an upload has the frame.
#[test]
fn every_slot_is_built_by_a_helper_that_is_never_inlined() {
    let source = stream_face();
    for (name, starts) in [("log", 6), ("docs", 4)] {
        let face = dense(&module(&source, name));
        let helper = "#[inline(never)]fn__ridl_boxed<S>(make:impl::core::ops::FnOnce()->S)\
                      ->::std::boxed::Box<S>{::std::boxed::Box::new(make())}";
        assert!(face.contains(helper), "the helper of `{name}`:\n{face}");
        assert_eq!(
            face.matches("__ridl_boxed(||").count(),
            starts,
            "each slot of `{name}` is built by the helper:\n{face}"
        );
        assert_eq!(
            face.matches("::std::boxed::Box::new(").count(),
            1,
            "only the helper of `{name}` calls `Box::new`:\n{face}"
        );
        // The buffer is built inside the closure. One that is built before the
        // call, and moved into the closure, is in the frame of the caller.
        for slot in face.split("__ridl_boxed(||").skip(1) {
            let literal = slot.split_once("held:None").map(|(literal, _)| literal);
            assert!(
                literal.is_some_and(|l| l.contains("buffer:<") || l.contains("buffer:[0u8;")),
                "a slot of `{name}` builds its buffer in the closure:\n{slot:.300}"
            );
        }
    }
}

#[test]
fn the_pipeline_generate_emits_no_face_module() {
    let package = ir::compile_fixture("interaction_face.ridl");
    let plain = generate(&package).expect("generate").rust_source;

    assert!(
        !plain.contains("pub mod cabin"),
        "the pipeline emits no face module"
    );
    assert!(
        !plain.contains("Publisher"),
        "the pipeline emits no publisher"
    );
}

/// The face of `event_derives.ridl`, whose four interfaces carry one event
/// each, over a payload that is `Copy` and `Eq`, one that is `Eq` alone, one
/// that is `Copy` alone, and one that is neither.
fn events_face() -> String {
    let package = ir::compile_fixture("event_derives.ridl");
    generate_face_with(&package, &[WireEncoding::FlatBuffers])
        .expect("generate_face_with")
        .rust_source
}

#[test]
fn the_event_enum_derives_the_full_set_when_every_payload_does() {
    let d = dense(&module(&events_face(), "plain"));

    assert!(
        d.contains("#[derive(Debug,Clone,Copy,PartialEq,Eq)]pubenumEvent{"),
        "an Event over a payload that derives all four takes all five",
    );
}

#[test]
fn the_event_enum_keeps_the_equality_pair_when_a_payload_is_not_copy() {
    let d = dense(&module(&events_face(), "noted"));

    // `Note` holds a string-backed named scalar, so it is `Eq` and not
    // `Copy`. The traits are independent, so only `Copy` is lost.
    assert!(
        d.contains("#[derive(Debug,Clone,PartialEq,Eq)]pubenumEvent{"),
        "an Event over a payload that is not Copy keeps Clone, PartialEq and Eq",
    );
}

#[test]
fn the_event_enum_keeps_copy_when_a_payload_is_not_eq() {
    let d = dense(&module(&events_face(), "drifted"));

    // `Drift` holds a float-backed named scalar, so it is `Copy` and not
    // `Eq`. Only `Eq` is lost.
    assert!(
        d.contains("#[derive(Debug,Clone,Copy,PartialEq)]pubenumEvent{"),
        "an Event over a payload that is not Eq keeps Clone, Copy and PartialEq",
    );
}

#[test]
fn the_event_enum_keeps_the_unconditional_three_when_a_payload_has_neither() {
    let d = dense(&module(&events_face(), "blended"));

    // `Mixed` holds both a string-backed and a float-backed named scalar, so
    // it is neither `Copy` nor `Eq`. The three unconditional traits remain.
    assert!(
        d.contains("#[derive(Debug,Clone,PartialEq)]pubenumEvent{"),
        "an Event over a payload that is neither Copy nor Eq keeps Debug, Clone and PartialEq",
    );
}

#[test]
fn the_event_enum_is_not_non_exhaustive() {
    // The generated crate is regenerated with its consumer, so a new event
    // arrives with a recompile and an exhaustive match failing is the signal
    // that there is one to handle (driftsys/ridl#486).
    assert!(
        !dense(&events_face()).contains("#[non_exhaustive]pubenumEvent"),
        "the Event enum is not non_exhaustive",
    );
}

#[test]
fn byte_and_text_reply_streams_get_their_consumer_and_provider_faces() {
    let source = stream_face();
    assert!(
        source.contains("pub mod docs"),
        "byte and text queries get a face"
    );
    let docs = dense(&module(&source, "docs"));
    for item in [
        "pubstructFetchStream",
        "pubfnpoll_read(",
        "pubasyncfnread(",
        "pubstructTextStream",
        "pubfnpoll_next(",
        "pubasyncfnnext(",
        "typeFetch:::ridl_rt::face::ByteSource;",
        "typeText:::ridl_rt::face::ByteSource;",
    ] {
        assert!(docs.contains(item), "missing {item}");
    }
    assert!(
        docs.contains("Result<&str,::ridl_rt::error::ClientError>"),
        "text is borrowed from its staging buffer"
    );
}

#[test]
fn byte_stream_limit_literal_matches_the_runtime_default() {
    let source = stream_face();
    let limit = ridl_rt::contract::default_ceiling(ridl_rt::contract::Kind::Query);
    for stream in ["FetchStream", "TextStream"] {
        assert_eq!(stream_limit_and_capacity(&source, stream), (limit, limit));
    }
    let command_limit = ridl_rt::contract::default_ceiling(ridl_rt::contract::Kind::Command);
    let file = syn::parse_file(&module(&source, "docs")).unwrap();
    let syn::Item::Mod(docs) = &file.items[0] else {
        panic!("module");
    };
    for sink in ["PutSink", "NoteSink"] {
        let limit = docs
            .content
            .as_ref()
            .unwrap()
            .1
            .iter()
            .find_map(|item| {
                let syn::Item::Impl(item) = item else {
                    return None;
                };
                let syn::Type::Path(path) = item.self_ty.as_ref() else {
                    return None;
                };
                if path.path.segments.last()?.ident != sink {
                    return None;
                }
                item.items.iter().find_map(|item| match item {
                    syn::ImplItem::Const(c) if c.ident == "LIMIT" => Some(c.expr.clone()),
                    _ => None,
                })
            })
            .expect("sink's own limit");
        let syn::Expr::Lit(literal) = limit else {
            panic!("literal");
        };
        let syn::Lit::Int(value) = literal.lit else {
            panic!("integer");
        };
        assert_eq!(value.base10_parse::<usize>().unwrap(), command_limit);
    }
}

#[test]
fn byte_and_text_streams_reject_limits_below_four_and_keep_explicit_limits() {
    for member in ["fetch", "text"] {
        for limit in [0, 1, 2, 3, 4, 64] {
            let mut package = ir::compile_fixture("stream_face.ridl");
            let docs = package
                .interfaces
                .iter_mut()
                .find(|i| i.name == "Docs")
                .unwrap();
            docs.interactions
                .iter_mut()
                .find(|i| i.name == member)
                .unwrap()
                .limit = Some(limit);
            let result = generate_face_with(&package, &[WireEncoding::FlatBuffers]);
            if limit < 4 {
                let error = result.expect_err("a byte or text stream needs at least four bytes");
                assert!(error.message.contains(member));
            } else {
                let source = result.unwrap().rust_source;
                let stream = if member == "fetch" {
                    "FetchStream"
                } else {
                    "TextStream"
                };
                assert_eq!(
                    stream_limit_and_capacity(&source, stream),
                    (limit as usize, limit as usize)
                );
            }
        }
    }
}

/// Reads the constant and array from the named stream's own items, so the
/// other member's constant cannot satisfy a check for this stream.
fn stream_limit_and_capacity(source: &str, stream: &str) -> (usize, usize) {
    fn literal(expr: &syn::Expr) -> usize {
        let syn::Expr::Lit(expr) = expr else {
            panic!("expected a literal limit");
        };
        let syn::Lit::Int(value) = &expr.lit else {
            panic!("expected an integer limit");
        };
        value.base10_parse().unwrap()
    }
    let syntax = syn::parse_file(source).unwrap();
    let docs = syntax
        .items
        .iter()
        .find_map(|item| match item {
            syn::Item::Mod(module) if module.ident == "docs" => {
                module.content.as_ref().map(|(_, items)| items)
            }
            _ => None,
        })
        .expect("Docs module");
    let limit = docs
        .iter()
        .find_map(|item| {
            let syn::Item::Impl(item) = item else {
                return None;
            };
            let syn::Type::Path(path) = item.self_ty.as_ref() else {
                return None;
            };
            if path.path.segments.last().unwrap().ident != stream {
                return None;
            }
            item.items.iter().find_map(|item| match item {
                syn::ImplItem::Const(value) if value.ident == "LIMIT" => Some(literal(&value.expr)),
                _ => None,
            })
        })
        .expect("the stream's own LIMIT");
    let capacity = docs
        .iter()
        .find_map(|item| {
            let syn::Item::Struct(item) = item else {
                return None;
            };
            if item.ident != stream {
                return None;
            }
            item.fields.iter().find_map(|field| {
                if field.ident.as_ref().is_none_or(|name| name != "buffer") {
                    return None;
                }
                let syn::Type::Array(array) = &field.ty else {
                    panic!("inline byte array");
                };
                Some(literal(&array.len))
            })
        })
        .expect("the stream's own buffer");
    (limit, capacity)
}

#[test]
fn distinct_byte_and_text_limits_belong_to_their_own_streams() {
    for (fetch, text) in [(32, 64), (64, 32)] {
        let mut package = ir::compile_fixture("stream_face.ridl");
        let docs = package
            .interfaces
            .iter_mut()
            .find(|i| i.name == "Docs")
            .unwrap();
        for interaction in &mut docs.interactions {
            interaction.limit = Some(if interaction.name == "fetch" {
                fetch
            } else {
                text
            });
        }
        let source = generate_face_with(&package, &[WireEncoding::FlatBuffers])
            .unwrap()
            .rust_source;
        assert_eq!(
            stream_limit_and_capacity(&source, "FetchStream"),
            (fetch as usize, fetch as usize)
        );
        assert_eq!(
            stream_limit_and_capacity(&source, "TextStream"),
            (text as usize, text as usize)
        );
    }
}

#[test]
fn parameter_commands_expose_paired_calls_sinks_and_consumer_types() {
    let package = ir::compile_fixture("stream_face.ridl");
    let source = generate_face_with(&package, &[WireEncoding::FlatBuffers])
        .unwrap()
        .rust_source;
    let docs = dense(&module(&source, "docs"));
    let log = dense(&module(&source, "log"));
    assert!(
        docs.contains("->(PutCall<'_,P>,PutSink<'_,P>)"),
        "put pair missing"
    );
    assert!(docs.contains("typePut:::ridl_rt::face::ByteConsumer;"));
    assert!(docs.contains("typeNote:::ridl_rt::face::ByteConsumer;"));
    assert!(log.contains("typeUpload:::ridl_rt::face::Consumer<Item=super::Reading>;"));
    assert!(
        docs.contains("impl::ridl_rt::contract::Commandforsuper::DocsPut")
            || source.contains("Command for DocsPut")
    );
}

#[test]
fn each_upload_sink_uses_its_members_limit_without_byte_staging() {
    for (put, note) in [(32, 64), (64, 32)] {
        let mut package = ir::compile_fixture("stream_face.ridl");
        let docs = package
            .interfaces
            .iter_mut()
            .find(|i| i.name == "Docs")
            .unwrap();
        for member in &mut docs.interactions {
            if member.name == "put" {
                member.limit = Some(put);
            }
            if member.name == "note" {
                member.limit = Some(note);
            }
        }
        let source = generate_face_with(&package, &[WireEncoding::FlatBuffers])
            .unwrap()
            .rust_source;
        let file = syn::parse_file(&module(&source, "docs")).unwrap();
        let syn::Item::Mod(module) = &file.items[0] else {
            panic!("module")
        };
        let items = &module.content.as_ref().unwrap().1;
        for (name, expected) in [("PutSink", put), ("NoteSink", note)] {
            let structure = items
                .iter()
                .find_map(|item| match item {
                    syn::Item::Struct(s) if s.ident == name => Some(s),
                    _ => None,
                })
                .unwrap();
            assert!(
                structure
                    .fields
                    .iter()
                    .all(|field| field.ident.as_ref().is_none_or(|id| id != "buffer")),
                "raw sinks have no staging buffer"
            );
            let value = items
                .iter()
                .find_map(|item| {
                    let syn::Item::Impl(item) = item else {
                        return None;
                    };
                    let syn::Type::Path(path) = item.self_ty.as_ref() else {
                        return None;
                    };
                    if path.path.segments.last()?.ident != name {
                        return None;
                    }
                    item.items.iter().find_map(|item| match item {
                        syn::ImplItem::Const(c) if c.ident == "LIMIT" => Some(c.expr.clone()),
                        _ => None,
                    })
                })
                .unwrap();
            let syn::Expr::Lit(value) = value else {
                panic!("literal")
            };
            let syn::Lit::Int(value) = value.lit else {
                panic!("integer")
            };
            assert_eq!(
                value.base10_parse::<u32>().unwrap(),
                expected,
                "{name}'s own limit"
            );
            let member = if name == "PutSink" { "put" } else { "note" };
            let consumer = if name == "PutSink" { "Put" } else { "Note" };
            let generated = dense(&source);
            assert!(
                generated.contains(&format!(
                    "{member}:__RidlSlot<ByteInputSlot<P::{consumer},[u8;{expected}]>>,"
                )),
                "{member}'s provider slot uses its own limit"
            );
            let initializer = between(
                &generated,
                &format!("streams.{member}=Some(__ridl_boxed(||ByteInputSlot{{"),
                "streams.__started=true;",
            );
            assert!(
                initializer.contains(&format!("buffer:[0u8;{expected}],")),
                "{member}'s provider buffer initializer uses its own limit"
            );
        }
    }
}

#[test]
fn a_stream_before_a_plain_argument_keeps_the_plain_argument_name() {
    let source = "package face.order\ntype Info : integer [0..100]\ninterface Store { command put(data: <bytes>, info: Info) @[..1s] }\n";
    let output = ridlc::compile("order.ridl", source);
    assert!(
        !output
            .diagnostics
            .iter()
            .any(|d| d.severity == ridl_core::diag::Severity::Error)
    );
    let source = generate_face_with(&output.package, &[WireEncoding::FlatBuffers])
        .unwrap()
        .rust_source;
    let d = dense(&module(&source, "store"));
    assert!(
        d.contains("pubfnput(&mutself,info:super::Info)"),
        "the plain parameter keeps its name"
    );
}

#[test]
fn byte_and_text_uploads_reject_limits_below_four_and_accept_four() {
    for member in ["put", "note"] {
        for limit in 0..=4 {
            let mut package = ir::compile_fixture("stream_face.ridl");
            let docs = package
                .interfaces
                .iter_mut()
                .find(|i| i.name == "Docs")
                .unwrap();
            docs.interactions
                .iter_mut()
                .find(|i| i.name == member)
                .unwrap()
                .limit = Some(limit);
            let result = generate_face_with(&package, &[WireEncoding::FlatBuffers]);
            if limit < 4 {
                let error = result.expect_err("an upload chunk must hold at least four bytes");
                assert!(
                    error.message.contains(&format!("`{member}`")),
                    "the error must name {member}: {}",
                    error.message
                );
            } else {
                assert!(
                    result.is_ok(),
                    "limit four is valid for {member}: {result:?}"
                );
            }
        }
    }
}

#[test]
fn upload_queries_expose_plain_and_streamed_replies() {
    let package = ir::compile_fixture("stream_face.ridl");
    let source = generate_face_with(&package, &[WireEncoding::FlatBuffers])
        .unwrap()
        .rust_source;
    let log = dense(&module(&source, "log"));
    assert!(
        log.contains("->(SummarizeCall<'_,P>,SummarizeSink<'_,P>)"),
        "summarize pair missing"
    );
    assert!(
        log.contains("->(PipeCall<'_,P>,PipeSink<'_,P>)"),
        "pipe pair missing"
    );
    assert!(log.contains("typeSummarize:::ridl_rt::face::Consumer<Item=super::Reading>;"));
    assert!(log.contains("fnsummarize_reply(&mutself,upload:Self::Summarize)->super::Summary;"));
    assert!(log.contains("typePipe:::ridl_rt::face::Consumer<Item=super::Reading>+::ridl_rt::face::Source<Item=super::Reading>;"));
    assert!(log.contains("pubstructPipeStream<"));
    let d = dense(&source);
    assert!(d.contains("impl::ridl_rt::contract::QueryforLogSummarize{typeArgs=LogSummarizeParams;typeReply=Summary;"));
    assert!(
        d.contains("impl::ridl_rt::contract::QueryforLogPipe{typeArgs=LogPipeParams;typeReply=();")
    );
}

#[test]
fn an_upload_reply_provider_method_collision_is_refused() {
    let source = "package face.collision\ntype Value : integer [0..100]\ninterface Api { query aggregate(samples: <Value>): Value @[..1s]\n command aggregateReply(value: Value) @[..1s] }\n";
    let output = ridlc::compile("collision.ridl", source);
    assert!(
        !output
            .diagnostics
            .iter()
            .any(|d| d.severity == ridl_core::diag::Severity::Error)
    );
    match generate_face_with(&output.package, &[WireEncoding::FlatBuffers]) {
        Err(e) => assert!(e.message.contains("aggregate_reply")),
        Ok(_) => panic!("derived provider reply method must not collide with a declared member"),
    }
}

#[test]
fn a_query_with_two_parameter_streams_has_no_face_method() {
    let output = ridlc::compile(
        "multiple.ridl",
        "package face.multiple\ntype Level : integer [0..100]\ninterface Multiple {\n query combine(left: <Level>, right: <Level>): Level @[..1s]\n}\n",
    );
    assert!(
        !output
            .diagnostics
            .iter()
            .any(|d| matches!(d.severity, ridl_core::diag::Severity::Error)),
        "{:?}",
        output.diagnostics
    );
    let source = generate_face_with(&output.package, &[WireEncoding::FlatBuffers])
        .unwrap()
        .rust_source;
    assert!(
        !source.contains("fn combine("),
        "two parameter streams must have no face method"
    );
    assert!(!source.contains("impl ::ridl_rt::contract::Query for MultipleCombine"));
    assert!(
        source.contains("struct MultipleCombine"),
        "the descriptor row remains"
    );
}

#[test]
fn every_face_names_its_interface() {
    let source = face();
    let dense = dense(&source);
    let binds = dense.matches("::ridl_rt::face::BindforClient<").count()
        + dense.matches("::ridl_rt::face::BindforPublisher<").count();
    assert!(binds > 0, "the fixture has faces with a Bind impl");
    assert_eq!(
        dense.matches("::ridl_rt::face::Facefor").count(),
        binds,
        "one Face impl per Bind impl"
    );
    let cabin = self::dense(&module(&source, "cabin"));
    assert!(
        cabin.contains("::ridl_rt::face::FaceforClient<P>where")
            && cabin.contains("::ridl_rt::face::FaceforPublisher<W>where"),
        "{cabin}"
    );
    assert!(
        cabin.contains("::ridl_rt::face::ConsumerFaceforClient<P>where")
            && cabin.contains("::ridl_rt::face::ProviderFaceforPublisher<W>where"),
        "{cabin}"
    );
    assert_eq!(
        dense.matches("::ridl_rt::face::ConsumerFacefor").count(),
        dense.matches("::ridl_rt::face::BindforClient<").count(),
        "one ConsumerFace impl per Client, and none for a Publisher"
    );
    assert_eq!(
        dense.matches("::ridl_rt::face::ProviderFacefor").count(),
        dense.matches("::ridl_rt::face::BindforPublisher<").count(),
        "one ProviderFace impl per Publisher, and none for a Client"
    );
    assert_eq!(
        cabin.matches("typeInterface=super::Cabin;").count(),
        2,
        "{cabin}"
    );
    assert_eq!(
        cabin.matches("typeInterface=super::super::Cabin;").count(),
        1,
        "{cabin}"
    );
}

/// Every face module declares `__RidlFace` and implements it for its
/// interface, also when the module has none of the trait's routines: `Screen`
/// of the nested-stream fixture has no signal, event, command, query or stream
/// of its own, only nested members, so its trait is empty, and a face of
/// another interface can still name
/// `Screen: screen::__ridl_face::__RidlFace<P::Encoding>`.
#[test]
fn a_face_module_with_no_routine_still_declares_its_private_trait() {
    let package = ir::compile_fixture("nested_streams.ridl");
    let source = generate_face_with(&package, &[WireEncoding::FlatBuffers])
        .expect("generate_face_with")
        .rust_source;
    let d = dense(&module(&source, "screen"));
    assert!(
        d.contains(
            "pub(crate)mod__ridl_face{pubtrait__RidlFace<E:::ridl_rt::encoding::Encoding>{}"
        ),
        "the trait is declared with no routine",
    );
    assert!(
        d.contains(
            "impl<E:::ridl_rt::encoding::Encoding>__ridl_face::__RidlFace<E>forsuper::Screenwhere"
        ),
        "the trait is implemented for the interface's descriptor type",
    );
}

/// An interface with a stream member or an upload and no nested member whose
/// interface has one declares the associated type `Streams` and the five
/// routines an outer face calls for each instance of a nested member, and
/// implements them with the methods of its own `Streams`.
#[test]
fn a_streaming_face_module_declares_its_streams_in_its_private_trait() {
    let source = stream_face();
    let log = module(&source, "log");
    let declared = dense(&between(&log, "pub(crate) mod __ridl_face", "impl<E:"));
    let implemented = dense(&log[log.find("impl<E: ::ridl_rt::encoding::Encoding>").unwrap()..]);
    assert!(declared.contains("typeStreams<H,P>where"), "{declared}");
    for routine in [
        "streams_new",
        "streams_claim",
        "streams_drive",
        "streams_take_started",
        "streams_stop",
    ] {
        assert!(
            declared.contains(&format!("fn{routine}<H,P>(")),
            "{routine} is declared:\n{declared}"
        );
        assert!(
            implemented.contains(&format!("fn{routine}<H,P>(")),
            "{routine} is implemented"
        );
    }
    for call in [
        "Streams::new()",
        "streams.claim(h,p,claim,buf)",
        "streams.drive(h,p,cx,budget)",
        "streams.take_started()",
        "streams.stop(h)",
    ] {
        assert!(
            implemented.contains(call),
            "{call} forwards:\n{implemented}"
        );
    }
    let plain = dense(&module(&source, "plain"));
    assert!(
        !plain.contains("streams_new"),
        "an interface with no stream has none of the routines"
    );
}

/// [`dense`], with the trailing comma prettyplease writes before a closing
/// `>` of a wrapped generic list removed, so a path reads the same whether
/// or not its line was wrapped.
fn squash(source: &str) -> String {
    dense(source).replace(",>", ">")
}

/// The generated source of the nested-member fixture, in both encodings.
fn nested_face_source() -> String {
    let package = ir::compile_fixture("nested_face.ridl");
    generate_face_with(&package, &[WireEncoding::FlatBuffers, WireEncoding::Proto3])
        .expect("generate_face_with")
        .rust_source
}

/// The (number, name) of each `NestedInstance::new` in `Screen`'s `NESTED`,
/// in the order the source lists them.
fn nested_instances(source: &str) -> Vec<(u32, String)> {
    let nested = between(&dense(source), "constNESTED:", "];");
    nested
        .split("::ridl_rt::contract::NestedInstance::new(")
        .skip(1)
        .map(|entry| {
            let number = between(entry, "InterfaceNo(", ")")["InterfaceNo(".len()..]
                .parse()
                .expect("a number");
            let name = between(entry, "\"", "\",")[1..].to_string();
            (number, name)
        })
        .collect()
}

#[test]
fn a_nested_member_gets_an_accessor_on_the_client() {
    let src = nested_face_source();
    let screen = module(&src, "screen");
    assert!(screen.contains("pub const SLOTS: ::core::primitive::usize = 5"));
    assert!(dense(&screen).contains("pubfnslots(&self,index:::core::primitive::usize,)"));
    assert!(screen.contains("pub fn slot0(&self)"));
    // A view is the nested client over a borrowed port.
    assert!(dense(&screen).contains(
        "::core::option::Option<super::widget::Client<::ridl_rt::port::Borrowed<'_,P>>,>"
    ));
    // The index is checked against the count before the rows are read.
    let slots = dense(&between(&screen, "pub fn slots(", "pub fn slot0("));
    assert!(at(&slots, "ifindex>=Self::SLOTS") < at(&slots, "ROWS[index]"));
    // The blocking client hands out the nested blocking client.
    assert!(dense(&screen).contains(
        "::core::option::Option<super::super::widget::blocking::Client<::ridl_rt::port::Borrowed<'_,P>>,>"
    ));
    // The outer event enum holds one variant per nested member.
    assert!(dense(&screen).contains("Slots(::core::primitive::usize,super::widget::Event)"));
    assert!(dense(&screen).contains("Slot0(super::widget::Event)"));
    // `Widget` has a signal, so `Bind::new` registers each instance's checks.
    assert_eq!(
        squash(&screen)
            .matches("<super::Widgetassuper::widget::__ridl_face::__RidlFace<P::Encoding>>::register_checks(")
            .count(),
        6
    );
}

#[test]
fn the_screen_descriptor_lists_its_instances() {
    let listed = nested_instances(&nested_face_source());
    let mut sorted = listed.clone();
    sorted.sort();
    assert_eq!(listed, sorted);
    let names: std::collections::BTreeSet<_> = listed.iter().map(|(_, n)| n.as_str()).collect();
    assert_eq!(
        names,
        std::collections::BTreeSet::from([
            "Screen.slots.0",
            "Screen.slots.1",
            "Screen.slots.2",
            "Screen.slots.3",
            "Screen.slots.4",
            "Screen.slot0",
        ])
    );
}

#[test]
fn outer_buffers_hold_the_largest_nested_payload() {
    let src = squash(&nested_face_source());
    for marker in ["FlatBuffers", "Proto3"] {
        let table = between(
            &src,
            &format!("impl::ridl_rt::contract::Sizes<::ridl_rt::encoding::{marker}>forScreen"),
            "constCLAIM_BUFFER",
        );
        let max = between(
            &table,
            "constMAX_BUFFER_SIZE",
            "constEVENT_SOURCE_BUFFER_SIZE",
        );
        assert!(
            max.contains(&format!(
                "<Widgetas::ridl_rt::contract::Sizes<::ridl_rt::encoding::{marker}>>::MAX_BUFFER_SIZE"
            )),
            "{marker} MAX_BUFFER_SIZE: {max}"
        );
        let event = between(&table, "constEVENT_SOURCE_BUFFER_SIZE", "typeClaimBuffer");
        assert!(
            event.contains(&format!(
                "<Widgetas::ridl_rt::contract::Sizes<::ridl_rt::encoding::{marker}>>::EVENT_SOURCE_BUFFER_SIZE"
            )),
            "{marker} EVENT_SOURCE_BUFFER_SIZE: {event}"
        );
    }
}

/// The face of `Screen`, which nests `slots : [Widget; 2]`, where the lock
/// gave index 0 the number 7 and index 1 the number 2. `NESTED` lists the
/// instances in number order, so index 1 is row 0 and index 0 is row 1.
fn reversed_instances_source() -> String {
    let source = "package face.reversed\n\n\
                  type Level : integer [0..100]\n\n\
                  interface Widget {\n  signal level : Level @10ms\n  \
                  event moved : Level @[100ms..1s]\n  \
                  command setLevel(level: Level) @[..50ms]\n}\n\n\
                  interface Screen {\n  slots : [Widget; 2]\n}\n";
    let output = ridlc::compile("reversed.ridl", source);
    assert!(
        output
            .diagnostics
            .iter()
            .all(|d| !matches!(d.severity, ridl_core::diag::Severity::Error)),
        "{:?}",
        output.diagnostics
    );
    let mut package = output.package;
    let screen = package
        .interfaces
        .iter_mut()
        .find(|interface| interface.name == "Screen")
        .expect("Screen");
    let Some(ridl_ir::v2::decl::Kind::NestedMember(slots)) = &mut screen.interactions[0].kind
    else {
        panic!("the first member of Screen is the nested member");
    };
    slots.instances[0].number = 7;
    slots.instances[1].number = 2;
    generate_face_with(&package, &[WireEncoding::FlatBuffers])
        .expect("generate_face_with")
        .rust_source
}

/// An instance's row in `NESTED` is its place in number order, not its index:
/// the accessor, the event read and the serve dispatch each map index `i` to
/// the row of instance `i`, so index 0 reaches number 7 and index 1 reaches
/// number 2.
#[test]
fn each_nested_index_maps_to_its_own_instance_when_the_numbers_do_not_rise_with_the_index() {
    let src = reversed_instances_source();
    let screen = dense(&module(&src, "screen"));
    let file = dense(&src);
    // Row 0 is index 1 (number 2), row 1 is index 0 (number 7).
    let nested = between(&file, "constNESTED:", "];");
    assert!(
        at(&nested, "InterfaceNo(2)") < at(&nested, "InterfaceNo(7)"),
        "{nested}"
    );
    assert!(
        at(&nested, "\"Screen.slots.1\"") < at(&nested, "\"Screen.slots.0\""),
        "{nested}"
    );
    // The marker type of the member lists the numbers in index order.
    let marker = between(&file, "NestedMemberforScreenSlots", "];");
    assert!(
        at(&marker, "InterfaceNo(7)") < at(&marker, "InterfaceNo(2)"),
        "{marker}"
    );
    // `slots(index)` reads `NESTED[ROWS[index]]`.
    assert!(
        screen.contains("constROWS:[::core::primitive::usize;2]=[1,0];"),
        "{screen}"
    );
    // The event read reports the occurrence of row `ROWS[index]` as
    // `Event::Slots(index, _)`.
    assert!(
        screen.contains(
            "for(index,row)in[1,0].into_iter().enumerate(){ifoccurrence.iface==\
             <super::Screenas::ridl_rt::contract::Interface>::NESTED[row].number"
        ),
        "{screen}"
    );
    // The serve dispatch hands the claim of row `ROWS[index]` to
    // `Provider::slots(index)`.
    assert!(
        screen.contains(
            "[1,0].iter().position(|&row|{<super::Screenas::ridl_rt::contract::Interface>\
             ::NESTED[row].number==claim.iface})"
        ),
        "{screen}"
    );
    assert!(!screen.contains("[0,1]"), "{screen}");
}

/// The rustdoc of a publisher view says what a commit through a view and a
/// commit through the outer publisher publish, and both `Screen` (a signal of
/// its own) and `Panel` (none, but a nested member with a signal) have a
/// `Publish` impl on their `Publisher`.
#[test]
fn a_publisher_views_doc_names_what_each_commit_publishes() {
    let src = nested_face_source();
    for (name, member, method) in [
        ("screen", "slot0", "pub fn slot0("),
        ("panel", "widget", "pub fn widget("),
    ] {
        let face = module(&src, name);
        let doc = between(
            &face,
            &format!(
                "Returns a view of nested member `{member}`. The view is the nested interface's publisher"
            ),
            method,
        );
        assert!(
            doc.contains(
                "A commit through a view publishes the values staged under that instance \
                 on a port that has a commit of its own for each interface \
                 (`SignalWriter::commit_interface`); a port that keeps the default of \
                 that method commits every staged value. The commit of this publisher \
                 commits every value staged through it and through each of its views."
            ),
            "{doc}"
        );
        assert!(!doc.contains("share its commit"), "{doc}");
        assert!(dense(&face).contains("::ridl_rt::face::PublishforPublisher<W>"));
    }
}

/// A nested view commits only the changes staged under its own interface
/// number: the body of `commit` narrows to `commit_interface` unless the
/// publisher is the one of its interface.
#[test]
fn a_publisher_commit_narrows_to_its_instance_unless_it_is_top_level() {
    let src = nested_face_source();
    let screen = dense(&module(&src, "screen"));
    assert!(
        screen.contains("fncommit(&mutself){ifself.iface==<super::Screenas::ridl_rt::contract::Interface>::NUMBER{self.port.get_mut().commit()}else{self.port.get_mut().commit_interface(self.iface)}}"),
        "{screen}"
    );
    let panel = dense(&module(&src, "panel"));
    assert!(panel.contains("self.port.get_mut().commit_interface(self.iface)"));
}

/// The generated face of `source`, a package that compiles with no error.
fn face_of(name: &str, source: &str) -> String {
    let output = ridlc::compile(&format!("{name}.ridl"), source);
    assert!(
        output
            .diagnostics
            .iter()
            .all(|d| !matches!(d.severity, ridl_core::diag::Severity::Error)),
        "{:?}",
        output.diagnostics
    );
    generate_face_with(&output.package, &[WireEncoding::FlatBuffers])
        .expect("generate_face_with")
        .rust_source
}

/// A nested member whose interface has a command alone gives an outer
/// interface with no member of its own a `blocking` module, with a blocking
/// `serve` that serves the instance's calls.
#[test]
fn a_command_only_nested_member_gives_the_outer_interface_a_blocking_serve() {
    let src = face_of(
        "nested_command_blocking",
        "package face.nested.cmd

type Level : integer [0..100]

interface Widget {
  command setLevel(level: Level) @[..50ms]
}

interface Screen {
  slot : Widget
}
",
    );
    let screen = module(&src, "screen");
    assert!(screen.contains("pub mod blocking"), "{screen}");
    let blocking = &screen[at(&screen, "pub mod blocking")..];
    assert!(blocking.contains("pub fn serve<"), "{blocking}");
    assert!(blocking.contains("pub fn slot("), "{blocking}");
}

/// A nested member whose interface has a signal alone adds no `blocking`
/// module and no `Event` enum to an outer interface whose own members are
/// signals.
#[test]
fn a_signal_only_nested_member_adds_no_blocking_module_and_no_event_enum() {
    let src = face_of(
        "nested_signal_no_blocking",
        "package face.nested.sig

type Level : integer [0..100]

interface Widget {
  signal level : Level @10ms
}

interface Screen {
  signal brightness : Level @10ms
  slots : [Widget; 2]
}
",
    );
    let screen = module(&src, "screen");
    assert!(screen.contains("pub fn slots("), "{screen}");
    assert!(!screen.contains("pub mod blocking"), "{screen}");
    assert!(!screen.contains("pub enum Event"), "{screen}");
}

//! The generated interaction face
//! (`docs/design/interaction-face.md`; the approved design is
//! `docs/archive/2026-09-16-interaction-face-v0-design.md` §6).
//!
//! For each interface shape, a declared interface or the inline shape of a
//! service, this module emits one `pub mod`, named after the interface or, for
//! an inline shape, after the service's declared name, holding what the design
//! note's §8 calls the face, as the async face reshaped it (`docs/archive/2026-09-25-async-face-design.md`, notes
//! F-2 to F-7, F-10 and F-11):
//!
//! - `Client<P>`, the consumer face, generic over exactly the ports the
//!   interface's own interactions need and no others (RA-19): `SignalReader`
//!   when it declares a signal, `EventSource` when it declares an event,
//!   `Caller` when it declares a command or a query, plus `Clock` for a call's
//!   deadline and `Wakeable` for a call's or an event's wait. The interface of
//!   a nested member adds the ports its own signals, events and calls need,
//!   `StreamCaller` included, because a view of an instance is that
//!   interface's client over the same port. A signal read
//!   returns its sample; a command, a query and `next_event` each return a
//!   named future;
//! - one future type per command and per query, `<Name>Call`, which sends
//!   when the method is called, waits for a slot while the port is busy,
//!   resolves on the outcome the port returns, and forgets its call
//!   when it leaves the waiting phase, on drop included; and `NextEvent`,
//!   the event future;
//! - for a query whose only stream is a reply of named elements, bytes or
//!   text, the same `<Name>Call`, which resolves to `<Name>Stream` once the
//!   first chunk or the end arrived,
//!   and `<Name>Stream`, the pull API over the `StreamCaller` port: `poll_next`
//!   verifies and decodes one named element per chunk. A byte stream has
//!   `poll_read` and `read`, serving short buffers from inline storage; a text
//!   stream has `poll_next` and `next`, yielding borrowed UTF-8 chunks. The
//!   `StreamCaller` bound joins the `Client`'s bounds for a member with a
//!   streamed reply or a parameter stream. Commands with one parameter stream
//!   return a call/sink pair and a Consumer or ByteConsumer on the provider side;
//!   queries with one parameter stream return a plain reply after upload end
//!   or drive a named-element reply stream concurrently. Multiple parameter
//!   streams remain outside the face (driftsys/ridl#1224). The
//!   blocking client carries no streamed member;
//! - `Publisher<W>`, the provider face for signals and events, over
//!   `SignalWriter` and `EventSink` on the same rule;
//! - the two per-interface traits, `Subscribe` (one `subscribe_<event>` per
//!   event) and `Invalidate` (one `invalidate_<signal>` per signal), and a
//!   `prelude` module that re-exports them as `_` beside the `ridl_rt::face`
//!   traits the module's types implement, except the marker traits `Face`,
//!   `ProviderFace` and `ConsumerFace`. The face's fixed methods — `new`,
//!   `next_event`, `commit`, and the blocking client's `with_timeout` and
//!   `set_timeout` — are those traits' methods, and only the member methods
//!   are inherent, so a member may carry any of those names (ADR-0023
//!   decision 7, driftsys/ridl#580). The emitter's own calls to a fixed or a
//!   derived method are written through the trait's path, so a member of
//!   that name cannot capture them;
//! - `Provider`, the trait the application implements, with one method per
//!   command and query, emitted when the interface declares a command, a
//!   query or a stream member, or has a nested member whose interface has a
//!   command or a query that the face carries; for a query whose reply is a stream of named
//!   elements, an associated type named after the member, bound on
//!   `ridl_rt::face::Source` of the element, which the method returns;
//!   bytes and text use `ridl_rt::face::ByteSource` instead;
//! - `check_catalog`, private, which panics unless a port's catalog is the
//!   interface's `CATALOG` (ADR-0023 decision 8). Every `Bind::new` of the
//!   face, and `serve` where the interface emits one, call it once, before
//!   they store or use the port; the blocking face reaches it through the
//!   async face;
//! - `serve`, emitted with `Provider`, which registers the interface's calls
//!   and the calls of each instance of a nested member with the handler and
//!   returns the future that settles every claim, and resolves only when the
//!   handler port fails. For a query whose reply is a stream it keeps the
//!   source the provider returned and drives it over the `StreamHandler`
//!   port, which joins the handler's bounds only when the interface declares
//!   such a member or has a nested member whose interface declares one that
//!   the face carries;
//! - `blocking`, under the emitted crate's `std` feature, when the interface
//!   declares an event, a command or a query, or has a nested member whose
//!   interface has an event or a call that the face carries: a `Client` that
//!   is the async
//!   one with a timeout per client, each waiting method `block_on` over the
//!   async method's future, and, when the interface declares a command or a
//!   query or has a nested member whose interface has a call that the face
//!   carries, a `serve` that is `block_on` over `serve` and returns `Ok(())`
//!   at its timeout;
//! - the internal poll face those futures are built over, `pub(crate)`: one
//!   `Copy` correlation newtype per command and per query,
//!   `<Name>Correlation`; `send_<name>`, `poll_<name>_ack`,
//!   `poll_<name>_reply` and `poll_next_event` over a bare port; and
//!   `dispatch`, the one-pass step that routes a claim, checks the argument
//!   bytes, evaluates `require`, calls the provider, evaluates a query's
//!   `ensure`, and settles;
//! - the interface number by value: `Client`, `Publisher` and every future
//!   hold the number they send, read, subscribe, wait on and raise under,
//!   which `Bind::new` sets from the interface's `NUMBER`, and the internal
//!   send and event read take it as a parameter. `__ridl_view`, `pub(crate)`
//!   on `Client`, `Publisher` and the blocking `Client`, builds a face that
//!   holds another number, and checks no catalog;
//! - `__RidlFace`, a trait generic over the encoding and implemented for the
//!   interface's descriptor type, in every face module, declared `pub` in the
//!   module's `pub(crate)` module `__ridl_face` so that a public impl of
//!   another face can name it in its bounds,
//!   with the check registration, the event decoding and the per-claim step
//!   of `dispatch` the module has, and, for an interface with a stream member
//!   or an upload and no nested member whose interface has one that the face
//!   carries, the associated
//!   type `Streams` and the five routines that make, claim into, drive, read
//!   the start flag of and stop one, and with no routine when it has none of
//!   them ([`face_trait`]);
//! - for a nested member whose interface has a signal, an event or a call
//!   that the face carries, an accessor on `Client` and on the blocking `Client` that returns a view
//!   of one instance: the nested module's client over a
//!   `ridl_rt::port::Borrowed` of the outer client's port, which the outer
//!   client then holds in a `RefCell`, under the instance's number. An
//!   indexed member's count is an associated constant of `Client`. A view
//!   takes no event: the outer `Event` has one variant per nested member
//!   whose interface has an event, and the outer event read routes each
//!   occurrence by its interface number and waits on every instance's
//!   number. The outer `Bind::new` registers each instance's signal checks.
//!   The same accessors on `Publisher`, for a nested member whose interface
//!   has a signal or an event, return the nested module's publisher over a
//!   `Borrowed` of the outer publisher's port. For a nested member whose
//!   interface has a call that the face carries, `Provider` has an associated
//!   type bound on the
//!   nested module's `Provider` and an accessor that returns it for one
//!   instance; `serve` registers and waits on each instance's number with
//!   the nested interface's call ordinals, and `dispatch` routes a claim by
//!   its interface number to the instance's provider through the nested
//!   module's `__RidlFace::dispatch_claim`. A nested member whose interface
//!   has a stream member or an upload that the face carries keeps one
//!   `Streams` of the nested
//!   interface for each instance in the outer `Streams`, which it names
//!   through `__RidlFace::Streams`, because the payload types of an interface
//!   of another package are not known to the outer face; `dispatch` routes a
//!   claim under the instance's number to that `Streams`, and `serve` drives,
//!   starts and stops each one ([`nested_refusal`] refuses a model whose
//!   instances do not match the member's count only);
//!
//! An item for which neither the interface nor the interface of one of its
//! nested members declares anything is not emitted: a signal-only interface
//! whose nested members' interfaces have no call that the face carries gets a
//! `Client` and a
//! `Publisher` and no `Provider`, `dispatch` or `serve`, because no call can
//! reach it. The outer `Event` enum is emitted when the interface declares an
//! event or has a nested member whose interface has an event.
//!
//! **The face names no encoding.** It takes the encoding of the bytes it
//! writes and checks from its port type: every port parameter is bound on
//! `ridl_rt::port::Encoded`, and every `Payload` and `Sizes` path the face
//! writes projects through that parameter — `P::Encoding` on the client and
//! its futures, `W::Encoding` on the publisher, `H::Encoding` on `serve`,
//! `Serve` and `dispatch`. An item with no port parameter is unchanged:
//! `check_catalog`, the blocking deadline helper, `Provider`, `Subscribe`,
//! `Invalidate`, the descriptors and the prelude. The face gains no type
//! parameter of its own, so a consumer that binds it to a runtime it did not
//! write names no encoding; a program that writes its own port names one in
//! that port's `Encoded` implementation.
//!
//! A trait's `where` clause is not assumed by its users on stable Rust, so the
//! predicates generic code needs are written out: each impl and each free
//! function that encodes, decodes or projects through `Sizes` carries a
//! generated `where` clause naming the
//! interface's `Sizes` in the port's encoding and one `Payload` per payload
//! type the interface uses ([`encoding_bounds`]). A struct carries its port
//! bounds alone, except `Serve`, whose claim-buffer field projects through
//! `Sizes`, and the `Drop` impl of a call future, which Rust requires to
//! repeat its type's bounds exactly. A consumer over a concrete port writes
//! none of this; one that is itself generic over the port restates it.
//!
//! RA-20, as note F-15 restates it: generated code contains no thread, socket
//! or timer, and no port waits; a face may return a future, and that future
//! never blocks. Each future's `poll` registers its interest with the port,
//! then reads the port — a call or event future once, `Serve` until the
//! handler has no claim waiting, it has taken `SERVE_BUDGET` claims in
//! that poll, or it refused the settlement of an oversized claim
//! (driftsys/ridl#569) — and returns; what waits is the executor or
//! the frame loop that polls it, or `ridl_rt::task::block_on` under the
//! `blocking` module, which is the library's and not generated. No method is
//! bounded on `CoherentSignals`.
//!
//! The face is reached from [`crate::generate_pipeline`], which
//! is what `ridl build --emit rust` calls, as well as from
//! [`crate::generate_face_with`]. It is not reached from [`crate::generate`],
//! which still emits no face.
//!
//! The emitter is split by section. This file holds the per-interface walk,
//! the consumer face (`Client` and the `Event` enum), the provider face
//! (`Publisher` and `Provider`) and the pieces the sections share. The
//! submodules hold the rest: `futures` the named futures, `poll` the internal
//! poll face, `dispatch` the one-pass step, `serve` the `serve` function and
//! its future, and `blocking` the `blocking` module.

use crate::descriptors::{
    descriptor_ident, face_carries, face_carries_nested, interactions, nested_member_rows,
    nested_slots, query_param_type, query_reply_type, shape_name, single_param_type,
    supported_stream_query,
};
use crate::docs::{self, DocLines, DocParts, Links};
use crate::{
    Ctx, GenerateError, camel_of, declared, deprecated_attr, derives, ident, snake_of, type_path,
};
use proc_macro2::{Ident, Literal, TokenStream};
use quote::{format_ident, quote};
use ridl_ir::codegen::v1;

// Kept equal to the command and query runtime ceilings by backend tests.
const CALL_STREAM_LIMIT: u32 = 16_128;

mod blocking;
mod dispatch;
mod futures;
mod poll;
mod serve;
mod upload;
mod upload_query;

use self::blocking::blocking;
use self::dispatch::{dispatch, dispatch_claim, splits_claims};
use self::futures::futures;
use self::poll::{decode_event, plumbing};
use self::serve::serve;

/// The face module for every interface shape of the lowered model, in source
/// order, with doc links resolved by `links`.
///
/// The model's `interfaces` list is `Package::shapes()` order, and a service's
/// inline shape is walked like a named interface, as the descriptor layer
/// does.
pub(crate) fn interface_items(
    ctx: &Ctx,
    model: &v1::Model,
    links: &Links<'_>,
) -> Result<Vec<TokenStream>, GenerateError> {
    let mut items = Vec::new();
    for interface in &model.interfaces {
        if let Some(module) = one_interface(ctx, interface, links)? {
            items.push(module);
        }
    }
    Ok(items)
}

/// One interaction of the four kinds the face covers, with the ordinal, the
/// method name and the descriptor type the emitter needs for it.
struct Member<'a> {
    /// The interaction's ordinal, as a `u32` literal.
    ordinal: TokenStream,
    /// The Rust method name: the snake case of the declared name.
    method: Ident,
    /// The interaction's descriptor type, `<Interface><Member>`.
    descriptor: TokenStream,
    /// The declared name, for a generated doc comment.
    declared: &'a str,
    /// The pinned CamelCase of the declared name, which the correlation
    /// newtype and the event enum's variant are spelled with.
    camel: &'a str,
    /// The interaction's own doc comment, which [`member_doc`] renders
    /// around the face's generated sentence.
    doc: DocLines,
    /// The interaction's `@deprecated` reason, `Some("")` for one with no
    /// reason, and `None` when it is not deprecated.
    deprecated: Option<&'a str>,
}

/// One command or query, with the declared argument name and type the face
/// names directly, and a query's reply type.
struct Call<'a> {
    member: Member<'a>,
    /// The declared parameter's name, in snake case. It is the name the client
    /// method and the `Provider` method take, so a reader of the generated
    /// code sees the name the ridl source used.
    arg: Ident,
    arg_type: &'a str,
    /// The reply type, present on a query and absent on a command.
    reply_type: Option<&'a str>,
    /// The bullets of the `# Parameters` section of the call's methods, as
    /// `docs::parameter_lines` gives them.
    params: Vec<String>,
    /// The reply or parameter stream's form; absent for a plain call.
    stream_form: Option<v1::StreamForm>,
    /// The byte or text stream's chunk bound, emitted as a literal.
    limit: usize,
    /// A parameter stream's named element, or an empty string for bytes/text.
    input: Option<&'a str>,
    reply_stream: bool,
}

impl Call<'_> {
    fn upload(&self) -> bool {
        self.input.is_some()
    }

    fn query_upload(&self) -> bool {
        self.upload() && self.reply_type.is_some()
    }

    fn duplex(&self) -> bool {
        self.upload() && self.reply_stream
    }

    fn raw_stream(&self) -> bool {
        matches!(
            self.stream_form,
            Some(v1::StreamForm::Bytes | v1::StreamForm::Text)
        )
    }
}

/// One nested interface member whose interface has a signal, an event or a
/// call that the face carries, so the client hands out a view of each of its instances.
struct Nested<'a> {
    /// The accessor's name: the snake case of the member's declared name.
    method: Ident,
    /// The pinned CamelCase of the member's name: its `Event` variant.
    camel: &'a str,
    /// The declared name, for a generated doc comment.
    declared: &'a str,
    /// The count of the indexed form; `None` for the named form.
    count: Option<usize>,
    /// The rows of the member's instances in `Interface::NESTED`, in index
    /// order.
    rows: Vec<usize>,
    /// The member's own doc comment.
    doc: DocLines,
    /// The face module of the nested interface.
    module: Ident,
    /// The descriptor type of the nested interface.
    name: Ident,
    /// The package that declares the nested interface, or `None` when it is
    /// the package of the outer interface.
    package: Option<&'a str>,
    /// Whether the nested interface has a signal, an event and a call that the
    /// face carries.
    signal: bool,
    event: bool,
    call: bool,
    /// Whether the nested interface has a command or a query that is not a
    /// stream member and has no upload, which its blocking client waits on.
    wait_call: bool,
    /// Whether the nested interface has a stream member or an upload that the
    /// face carries, so each instance keeps its running streams in a `Streams` of the nested
    /// interface that the outer `Streams` holds.
    stream: bool,
    /// The ordinals of the nested interface's commands and queries that the
    /// face carries, streamed ones included, which `serve` registers under each
    /// instance's number.
    call_ordinals: Vec<u32>,
}

impl Nested<'_> {
    /// The path to the nested interface's face module from a module `depth`
    /// levels below the package's own scope: the face module is at depth 1,
    /// its `blocking` module at depth 2. A face module of another package is
    /// named by its `crate::`-anchored path.
    fn module_path(&self, depth: usize) -> TokenStream {
        let module = &self.module;
        match self.package {
            Some(package) => {
                let prefix = crate::package_prefix(package, module);
                quote! { #prefix #module }
            }
            None => {
                let supers = std::iter::repeat_n(quote! { super:: }, depth);
                quote! { #(#supers)* #module }
            }
        }
    }

    /// The path to the nested interface's descriptor type, on the same rule
    /// as [`Nested::module_path`].
    fn type_path(&self, depth: usize) -> TokenStream {
        let name = &self.name;
        match self.package {
            Some(package) => {
                let prefix = crate::package_prefix(package, name);
                quote! { #prefix #name }
            }
            None => {
                let supers = std::iter::repeat_n(quote! { super:: }, depth);
                quote! { #(#supers)* #name }
            }
        }
    }

    /// The associated constant that holds the count of the indexed form.
    fn count_const(&self) -> Ident {
        ident(
            &self
                .method
                .to_string()
                .trim_start_matches("r#")
                .to_uppercase(),
        )
    }

    /// The literal of the member's rows in `Interface::NESTED`.
    fn rows_literal(&self) -> TokenStream {
        let rows = self.rows.iter().map(|row| Literal::usize_unsuffixed(*row));
        quote! { [#(#rows),*] }
    }
}

/// Which of the kinds a view carries the interface of a nested member has.
pub(crate) struct NestedKinds {
    pub signal: bool,
    pub event: bool,
    pub call: bool,
}

/// The members of `target` that its own face carries ([`face_carries_nested`]).
/// A view of an instance, and the outer `Provider`, `Streams` and `serve`,
/// hold items for these members only.
fn carried(target: &v1::NestedTarget) -> impl Iterator<Item = &v1::NestedTargetMember> {
    target
        .members
        .iter()
        .filter(|member| face_carries_nested(member))
}

/// The kinds of the members of `target` its face carries: a signal, an event,
/// and a call, which is a command or a query.
pub(crate) fn nested_kinds(target: &v1::NestedTarget) -> NestedKinds {
    let kind = |wanted: v1::Kind| carried(target).any(|member| member.kind == wanted as i32);
    NestedKinds {
        signal: kind(v1::Kind::Signal),
        event: kind(v1::Kind::Event),
        call: kind(v1::Kind::Command) || kind(v1::Kind::Query),
    }
}

/// Whether the client hands out a view of the instances of `slot`: the face
/// of its interface carries a signal, an event or a call.
pub(crate) fn has_accessor(slot: &v1::NestedSlot) -> bool {
    slot.target.as_ref().is_some_and(|target| {
        let kinds = nested_kinds(target);
        kinds.signal || kinds.event || kinds.call
    })
}

/// The nested members of `interface` that the client hands out views of.
fn nested_members<'a>(
    ctx: &Ctx,
    interface: &'a v1::Interface,
    links: &Links<'_>,
) -> Vec<Nested<'a>> {
    let mut members = Vec::new();
    for slot in nested_slots(interface) {
        let Some(target) = slot.target.as_ref() else {
            continue;
        };
        let NestedKinds {
            signal,
            event,
            call,
        } = nested_kinds(target);
        if !signal && !event && !call {
            continue;
        }
        let spellings = target.name.as_ref();
        members.push(Nested {
            method: ident(snake_of(slot.name.as_ref())),
            camel: camel_of(slot.name.as_ref()),
            declared: declared(slot.name.as_ref()),
            count: slot.count.map(|count| count as usize),
            rows: nested_member_rows(interface, slot),
            doc: DocLines::new(&DocParts::nested(slot), links),
            module: ident(spellings.map_or("", |name| name.snake.as_str())),
            name: ident(spellings.map_or("", |name| name.declared.as_str())),
            package: (target.package != ctx.package_name()).then_some(target.package.as_str()),
            signal,
            event,
            call,
            wait_call: carried(target).any(|member| {
                !member.streamed
                    && (member.kind == v1::Kind::Command as i32
                        || member.kind == v1::Kind::Query as i32)
            }),
            stream: carried(target).any(|member| member.streamed),
            call_ordinals: carried(target)
                .filter(|member| {
                    member.kind == v1::Kind::Command as i32 || member.kind == v1::Kind::Query as i32
                })
                .map(|member| member.ordinal)
                .collect(),
        });
    }
    members
}

/// Refuses `interface` when one of its nested members lists instances in the
/// model that are not as many as its count (one for the named form): the
/// accessors, `serve` and `dispatch` address an instance by its row, so a model
/// handed to the backend contract with a missing or an extra instance has no
/// face.
pub(crate) fn nested_refusal(
    model: &v1::Model,
    interface: &v1::Interface,
) -> Result<(), GenerateError> {
    for slot in nested_slots(interface) {
        let expected = slot.count.map_or(1, |count| count as usize);
        if slot.instances.len() != expected {
            let outer = shape_name(model, interface)?;
            return Err(GenerateError {
                message: format!(
                    "nested member `{}.{}` lists {} instance(s) in the model, and its \
                     count is {expected}, so the model was not lowered from a checked \
                     package and the face of `{}` cannot address each instance",
                    outer.declared(),
                    declared(slot.name.as_ref()),
                    slot.instances.len(),
                    outer.declared(),
                ),
            });
        }
    }
    Ok(())
}

/// Whether one of `nested` has an event, so the outer `Event` enum has a
/// variant for it and the outer client reads the events of its instances.
fn nested_events(nested: &[Nested]) -> bool {
    nested.iter().any(|member| member.event)
}

/// One predicate per nested interface,
/// `<Nested>: <module>::__ridl_face::__RidlFace<enc>`,
/// each followed by a comma: what a generic item that calls a routine of a
/// nested face module states, at module depth `depth`.
fn nested_bounds<'a, 'b: 'a>(
    nested: impl IntoIterator<Item = &'a Nested<'b>>,
    encoding: &TokenStream,
    depth: usize,
) -> TokenStream {
    let mut seen: Vec<String> = Vec::new();
    let mut bounds = TokenStream::new();
    for member in nested {
        let ty = member.type_path(depth);
        let key = ty.to_string();
        if seen.contains(&key) {
            continue;
        }
        seen.push(key);
        let module = member.module_path(depth);
        bounds.extend(quote! { #ty: #module::__ridl_face::__RidlFace<#encoding>, });
    }
    bounds
}

/// The doc of a method a user calls or implements for `member`: the
/// interaction's own doc text, then `sentence`, the face's generated text, as
/// its own paragraph, then the interaction's sections (`# Rules`,
/// `# See also`, `Available since`).
fn member_doc(member: &Member, sentence: &str) -> TokenStream {
    member.doc.render(Some(sentence), &[])
}

/// [`member_doc`] for a call's method, with the call's `# Parameters`
/// section after `# Rules`.
fn call_doc(call: &Call, sentence: &str) -> TokenStream {
    call.member.doc.render(Some(sentence), &call.params)
}

/// `#[allow(deprecated)]` for a generated item that calls a method of one of
/// `members`, when one of them is deprecated, so that the generated code
/// draws no `deprecated` warning of its own; nothing otherwise.
fn allow_deprecated<'a>(mut members: impl Iterator<Item = &'a Member<'a>>) -> TokenStream {
    if members.any(|member| member.deprecated.is_some()) {
        quote! { #[allow(deprecated)] }
    } else {
        TokenStream::new()
    }
}

/// The face module of one interface, or `None` when the interface is `internal`
/// or declares nothing the face carries. Reachable from the crate for the pipeline's
/// per-interface walk (interaction-face design rule 2).
///
/// The module is named by the interface's `snake_case`, so an interface
/// `Climate` of package `veh` beside a package `veh.climate` gives a face
/// module `climate` that the child package's module hides in the crate tree
/// `ridlc` writes (driftsys/ridl#416): `veh::climate` names the child package.
/// Generated code never names a face module by a path from another module,
/// so the crate compiles, and a consumer reaches the face as
/// `veh::__ridl_package::climate`.
pub(crate) fn one_interface(
    ctx: &Ctx,
    interface: &v1::Interface,
    links: &Links<'_>,
) -> Result<Option<TokenStream>, GenerateError> {
    if is_internal(interface) {
        return Ok(None);
    }
    nested_refusal(ctx.model, interface)?;
    let shape = shape_name(ctx.model, interface)?;
    let iface = ident(shape.declared());
    let subject = shape.subject();
    let module = module_ident(ctx.model, interface)?;
    let prefix = crate::package_prefix(ctx.package_name(), &module);
    let member_links = links.in_module(quote! { #prefix #module });

    // Payload type names are kept beside each member, because the face names
    // the payload type directly: the declared type, or the struct the
    // lowering induced for a call's parameter list or tuple reply.
    let mut signals: Vec<(Member, &str)> = Vec::new();
    let mut events: Vec<(Member, &str)> = Vec::new();
    // The payload references of the events, kept beside their names because
    // the `Event` enum's derive set follows what each payload type derives
    // (driftsys/ridl#486), which is read from the declaration a reference
    // resolves to.
    let mut event_payloads: Vec<&v1::TypeRef> = Vec::new();
    let mut commands: Vec<Call> = Vec::new();
    let mut queries: Vec<Call> = Vec::new();

    // Queries whose reply travels as stream chunks, kept apart from queries
    // whose settlement carries a plain reply.
    let mut streams: Vec<Call> = Vec::new();

    for (ordinal, interaction) in interactions(interface) {
        // The face carries reply streams and supported single-parameter
        // uploads; every form retains its descriptor row.
        if !face_carries(interaction) {
            continue;
        }
        let name = declared(interaction.name.as_ref());
        let member = Member {
            ordinal: {
                let value = Literal::u32_suffixed(ordinal);
                quote! { ::ridl_rt::contract::Ordinal(#value) }
            },
            method: ident(snake_of(interaction.name.as_ref())),
            descriptor: {
                let ident = descriptor_ident(&iface, interaction);
                quote! { super::#ident }
            },
            declared: name,
            camel: camel_of(interaction.name.as_ref()),
            doc: DocLines::new(&DocParts::interaction(interaction), &member_links),
            deprecated: interaction.deprecated.as_deref(),
        };
        match interaction.shape.as_ref() {
            Some(v1::interaction::Shape::Signal(signal)) => {
                signals.push((member, payload_reference(signal.payload.as_ref())));
            }
            Some(v1::interaction::Shape::Event(event)) => {
                events.push((member, payload_reference(event.payload.as_ref())));
                if let Some(reference) = event
                    .payload
                    .as_ref()
                    .and_then(|payload| payload.r#type.as_ref())
                {
                    event_payloads.push(reference);
                }
            }
            Some(v1::interaction::Shape::Command(command)) => {
                commands.push(Call {
                    arg_type: single_param_type(ctx, command, name)?,
                    arg: call_arg_name(&command.params, command.request.is_some()),
                    member,
                    reply_type: None,
                    reply_stream: false,
                    stream_form: interaction
                        .streams
                        .first()
                        .and_then(|s| v1::StreamForm::try_from(s.form).ok()),
                    input: interaction
                        .streams
                        .first()
                        .map(|s| s.element.as_ref().map_or("", |t| t.reference.as_str())),
                    limit: interaction.limit.unwrap_or(CALL_STREAM_LIMIT) as usize,
                    params: docs::parameter_lines(&command.params, &member_links),
                });
            }
            Some(v1::interaction::Shape::Query(query)) => {
                let stream_form = interaction
                    .streams
                    .iter()
                    .find(|stream| stream.no == 1)
                    .or_else(|| interaction.streams.iter().find(|s| s.no == 0))
                    .and_then(|stream| v1::StreamForm::try_from(stream.form).ok());
                let raw = matches!(
                    stream_form,
                    Some(v1::StreamForm::Bytes | v1::StreamForm::Text)
                );
                let limit = interaction.limit.unwrap_or(CALL_STREAM_LIMIT) as usize;
                if raw && limit < 4 {
                    return Err(GenerateError {
                        message: format!(
                            "byte or text stream member `{name}` has limit {limit}, below 4"
                        ),
                    });
                }
                let call = Call {
                    input: interaction
                        .streams
                        .iter()
                        .find(|s| s.no == 1)
                        .map(|s| s.element.as_ref().map_or("", |t| t.reference.as_str())),
                    reply_stream: crate::descriptors::has_stream_reply(interaction),
                    stream_form,
                    limit,
                    arg_type: query_param_type(ctx, query, name)?,
                    arg: call_arg_name(&query.params, query.request.is_some()),
                    member,
                    // For a streamed reply, the element type: what the stream
                    // value decodes, and what the face's bounds name.
                    reply_type: if raw && !supported_stream_query(interaction) {
                        None
                    } else {
                        Some(query_reply_type(ctx, query, name)?)
                    },
                    params: docs::parameter_lines(&query.params, &member_links),
                };
                if crate::descriptors::has_stream_reply(interaction) {
                    streams.push(call);
                } else {
                    queries.push(call);
                }
            }
            // A `fixed` is provisioned, not interacted with, so the MVP's face
            // carries no method for it; its descriptor is emitted all the
            // same.
            _ => {}
        }
    }

    for call in commands
        .iter()
        .filter(|call| call.upload() && call.raw_stream())
    {
        if call.limit < 4 {
            return Err(GenerateError {
                message: format!(
                    "byte or text stream member `{}` has limit {}, below 4",
                    call.member.declared, call.limit
                ),
            });
        }
    }
    let mut body: Vec<TokenStream> = Vec::new();
    // The payload types the face encodes or decodes, collected once: every
    // item of the face is bounded on the `Payload` of each in the encoding its
    // port carries.
    let payloads = payload_types(&signals, &events, &commands, &queries, &streams);
    // The nested members whose interface has a signal, an event or a call that
    // the face carries: the client hands out a view of each of their instances.
    let nested = nested_members(ctx, interface, &member_links);
    body.extend(correlations(&commands, &queries, &streams));
    if !signals.is_empty()
        || !events.is_empty()
        || !commands.is_empty()
        || !queries.is_empty()
        || !streams.is_empty()
        || !nested.is_empty()
    {
        // Every interface that gets a `Client` gets `check_catalog`: the
        // client's `Bind::new` calls it, as do `Publisher`'s and `serve`.
        body.push(check_catalog(&iface, &subject));
        if !events.is_empty() {
            body.push(subscribe_trait(&subject, &events));
        }
        body.push(client(
            &iface, &subject, &payloads, &signals, &events, &commands, &queries, &streams, &nested,
        ));
    }
    if !events.is_empty() || nested_events(&nested) {
        body.push(event_enum(ctx, &subject, &events, &event_payloads, &nested));
    }
    body.extend(futures(
        &iface, &subject, &payloads, &events, &commands, &queries, &streams, &nested,
    ));
    body.extend(plumbing(
        &iface, &payloads, &events, &commands, &queries, &streams, &nested,
    ));
    if !signals.is_empty()
        || !events.is_empty()
        || nested.iter().any(|member| member.signal || member.event)
    {
        if !signals.is_empty() {
            body.push(invalidate_trait(&subject, &signals));
        }
        body.push(publisher(
            &iface, &subject, &payloads, &signals, &events, &nested,
        ));
    }
    if !commands.is_empty()
        || !queries.is_empty()
        || !streams.is_empty()
        || nested.iter().any(|member| member.call)
    {
        body.push(provider(&subject, &commands, &queries, &streams, &nested));
        body.push(dispatch(
            &iface, &payloads, &commands, &queries, &streams, &nested,
        ));
        body.push(serve(
            &iface,
            shape.declared(),
            &subject,
            &payloads,
            &commands,
            &queries,
            &streams,
            &nested,
        ));
    }

    if body.is_empty() {
        return Ok(None);
    }
    body.push(face_trait(
        &iface, &payloads, &signals, &events, &commands, &queries, &streams, &nested,
    ));

    // The prelude follows every trait it re-exports, and the blocking module
    // stays the module's last item. Upload commands and upload queries with
    // plain replies add blocking serve; streamed replies add no blocking form.
    let blocking = blocking(
        &iface, &subject, &payloads, &signals, &events, &commands, &queries, &streams, &nested,
    );
    body.push(prelude(
        &subject,
        &signals,
        &events,
        nested_events(&nested),
        nested.iter().any(|member| member.signal),
        blocking.is_some()
            && (!signals.is_empty()
                || !events.is_empty()
                || !nested.is_empty()
                || queries.iter().any(|call| !call.upload())
                || commands.iter().any(|call| !call.upload())),
    ));
    body.extend(blocking);

    let module_doc = format!("The generated interaction face of {subject}.");
    let module_doc = DocLines::new(&docs::shape_doc_parts(ctx.model, interface), links)
        .render(Some(&module_doc), &[]);
    // The module is named after the interface, and a package named after the
    // same word (`veh.cabin` and `Cabin`) gives `veh::cabin::cabin`, which
    // clippy reads as `module_inception`.
    Ok(Some(quote! {
        #module_doc
        #[allow(clippy::module_inception)]
        pub mod #module {
            #(#body)*
        }
    }))
}

// ---------------------------------------------------------------------------
// The consumer face.
// ---------------------------------------------------------------------------

/// The name of one call's correlation newtype, `<Name>Correlation`.
fn correlation_type(call: &Call) -> Ident {
    call_type_ident(call.member.camel, CALL_SUFFIXES[2])
}

/// One `Copy` correlation newtype per command and per query, `pub(crate)`
/// since the public surface became the futures (the async face design, note
/// F-12).
///
/// The newtype is the face's, not the port's: `ridl_rt::port::Correlation`
/// stays untyped, because which interaction a correlation belongs to is a
/// payload-shaped fact and a port never carries one (ADR-0023 decision 4's
/// 2026-09-20 amendment). What the newtype buys is that a query's correlation
/// cannot be passed to `poll_<name>_ack` and a command's cannot be passed to
/// `poll_<name>_reply`.
fn correlations(commands: &[Call], queries: &[Call], streams: &[Call]) -> Vec<TokenStream> {
    let mut items = Vec::new();
    for call in commands.iter().chain(queries).chain(streams) {
        let name = correlation_type(call);
        // The correlation identifies one sent call to its caller. It is
        // returned by the internal send and accepted by that call's own
        // outcome read, and by no other. It is an internal: no doc.
        items.push(quote! {
            #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
            pub(crate) struct #name(pub ::ridl_rt::port::Correlation);
        });
    }
    items
}

/// The port bounds of `Client<P>`: exactly the traits the interface's
/// interactions need (RA-19), over `Encoded`, which every port of a face
/// carries because the face reads the encoding of its bytes from it. The
/// blocking client repeats them, because it is the async client and its
/// timeout and nothing more. `StreamCaller` is the extension a runtime may
/// lack, so it joins the bounds only when the interface declares a member
/// with a streamed reply or a parameter stream. A view of a nested member is
/// that interface's client over the same port, so the bounds are the union
/// of the interface's own and those of each interface in `nested`.
fn client_bounds(
    signals: &[(Member, &str)],
    events: &[(Member, &str)],
    commands: &[Call],
    queries: &[Call],
    streams: &[Call],
    nested: &[Nested],
) -> Vec<TokenStream> {
    let has_calls = !commands.is_empty()
        || !queries.is_empty()
        || !streams.is_empty()
        || nested.iter().any(|member| member.call);
    let has_events = !events.is_empty() || nested_events(nested);
    let mut bounds: Vec<TokenStream> = vec![quote! { ::ridl_rt::port::Encoded }];
    if !signals.is_empty() || nested.iter().any(|member| member.signal) {
        bounds.push(quote! { ::ridl_rt::port::SignalReader });
    }
    if has_events {
        bounds.push(quote! { ::ridl_rt::port::EventSource });
    }
    if has_calls {
        bounds.push(quote! { ::ridl_rt::port::Caller });
    }
    if !streams.is_empty()
        || commands
            .iter()
            .chain(queries)
            .chain(streams)
            .any(Call::upload)
        || nested.iter().any(|member| member.stream)
    {
        bounds.push(quote! { ::ridl_rt::port::StreamCaller });
    }
    if has_calls {
        // A call's future computes the member's bound from the port's clock
        // and checks it while the call is unsent (the async face design,
        // note F-2).
        bounds.push(quote! { ::ridl_rt::port::Clock });
    }
    if has_calls || has_events {
        // A call's future waits on a slot and on its outcome, and the event
        // future waits on the queue; an event has no response bound, so an
        // event-only client needs no `Clock` (note F-10).
        bounds.push(quote! { ::ridl_rt::port::Wakeable });
    }
    bounds
}

#[allow(clippy::too_many_arguments)]
fn client(
    iface: &Ident,
    subject: &str,
    payloads: &[&str],
    signals: &[(Member, &str)],
    events: &[(Member, &str)],
    commands: &[Call],
    queries: &[Call],
    streams: &[Call],
    nested: &[Nested],
) -> TokenStream {
    let number = interface_number(iface);
    let module_trait = face_trait_path(iface, quote! { P::Encoding });
    let shared = commands
        .iter()
        .chain(queries)
        .chain(streams)
        .any(Call::upload);
    // The port is held in a `RefCell` when an upload shares it with its sink,
    // and when a view of a nested member borrows it through `&self`.
    let cell = shared || !nested.is_empty();
    let loan = if cell {
        quote! { self.port.get_mut() }
    } else {
        quote! { &mut self.port }
    };
    let read_port = if cell {
        quote! { self.port.borrow() }
    } else {
        quote! { self.port }
    };
    let mutable_port = if cell {
        quote! { self.port.get_mut() }
    } else {
        quote! { self.port }
    };
    let bounds = client_bounds(signals, events, commands, queries, streams, nested);
    let port = ident("P");
    let mut encoding = encoding_bounds(&port, iface, payloads);
    encoding.extend(nested_bounds(nested, &quote! { P::Encoding }, 1));

    let mut methods: Vec<TokenStream> = Vec::new();

    for (member, payload) in signals {
        let method = &member.method;
        let ordinal = &member.ordinal;
        let descriptor = &member.descriptor;
        let path = ty(payload);
        let buffer = buffer_prologue(payload_buffer(payload, &port));
        let doc = format!(
            "Reads signal `{}` and returns its value with the provenance, the \
             freshness and the envelope the runtime resolved. Before the \
             first publication, and when the channel is invalidated with no \
             prior publication, there is no payload to check and the value \
             is the channel's init value, under `Provenance::Init` or \
             `Provenance::Invalid(Cause::Declared)` respectively (ridl §4.4, \
             §4.5). A payload that fails its check is reported as \
             `Provenance::Invalid` with the detection; the runtime keeps the \
             last good value, or the init value when there is none \
             (`SignalReader::check_with`).",
            member.declared
        );
        let doc = member_doc(member, &doc);
        let deprecated = deprecated_attr(member.deprecated);
        methods.push(quote! {
            #doc
            #deprecated
            pub fn #method(
                &self,
            ) -> ::core::result::Result<
                ::ridl_rt::sample::Sample<#path>,
                ::ridl_rt::port::ReadError,
            > {
                #buffer
                let raw = #read_port.read(self.iface, #ordinal, buf)?;
                let (value, provenance) = match raw.provenance {
                    ::ridl_rt::sample::Provenance::Init
                    | ::ridl_rt::sample::Provenance::Invalid(_) if raw.len == 0 => {
                        (<#descriptor as ::ridl_rt::contract::Signal>::init(), raw.provenance)
                    }
                    _ => match ::ridl_rt::payload::Ref::<#path, P::Encoding>::verify(
                        &buf[..raw.len],
                    ) {
                        Ok(checked) => (checked.decode(), raw.provenance),
                        Err(error) => (
                            <#descriptor as ::ridl_rt::contract::Signal>::init(),
                            ::ridl_rt::sample::Provenance::Invalid(
                                ::ridl_rt::sample::Cause::Detected(match error {
                                    ::ridl_rt::payload::VerifyError::Contract(violation) => {
                                        ::ridl_rt::sample::Detection::InvalidValue(violation)
                                    }
                                    _ => ::ridl_rt::sample::Detection::Corrupt,
                                }),
                            ),
                        ),
                    },
                };
                Ok(::ridl_rt::sample::Sample {
                    value,
                    provenance,
                    freshness: raw.freshness,
                    envelope: raw.envelope,
                })
            }
        });
    }

    for call in commands {
        methods.push(if call.upload() {
            upload::method(call)
        } else {
            call_method(call, "command", cell)
        });
    }

    for call in queries {
        methods.push(if call.upload() {
            upload::method(call)
        } else {
            call_method(call, "query", cell)
        });
    }

    for call in streams {
        methods.push(if call.upload() {
            upload::method(call)
        } else {
            stream_call_method(call, cell)
        });
    }

    for member in nested {
        methods.push(accessor(iface, member, ViewOf::Client));
    }

    // The member methods above are inherent; the fixed methods `new` and
    // `next_event` and the derived `subscribe_<event>` are trait methods
    // (ADR-0023 decision 7), so a member of one of those names compiles.
    let mut fixed: Vec<TokenStream> = Vec::new();

    if !events.is_empty() || nested_events(nested) {
        let doc = format!(
            "Takes the next occurrence of any subscribed event of \
             {subject}, routed to its variant by ordinal, as a future: it \
             resolves when an occurrence is waiting and is `Pending` while \
             none is. One method serves every event, because the payload type \
             is not known until the occurrence's ordinal is read. The future \
             holds this client's port until it is dropped.\n\nThe interface \
             number is checked before the ordinal, for the reason `serve` \
             checks it: a port is attached to a whole catalog, ordinals \
             restart at 1 in each interface, and an occurrence of a sibling \
             interface at the same ordinal would otherwise be decoded as this \
             interface's payload. Such an occurrence is reported as \
             `Contract::UnknownInteraction`; `EventSource::next` has already \
             consumed it, so this face cannot hand it back to the interface it \
             belongs to. Subscribe on a port this interface owns.{nested_doc}",
            nested_doc = if nested_events(nested) {
                "\n\nAn occurrence of an instance of a nested member, which a \
                 view of the instance subscribed, is taken here too, and is \
                 routed by its interface number to the member's variant, with \
                 the instance's index for an indexed member. A view takes no \
                 event."
            } else {
                ""
            },
        );
        fixed.push(quote! {
            impl<P: #(#bounds)+*> ::ridl_rt::face::Events for Client<P>
            where
                #encoding
            {
                type Next<'a> = NextEvent<'a, P> where Self: 'a;

                #[doc = #doc]
                fn next_event(&mut self) -> NextEvent<'_, P> {
                    NextEvent { port: #loan, iface: self.iface }
                }
            }
        });
    }

    if !events.is_empty() {
        let subscribes = events.iter().map(|(member, _)| {
            let method = format_ident!("subscribe_{}", member.method);
            let ordinal = &member.ordinal;
            let doc = member_doc(member, &subscribe_sentence(member));
            quote! {
                #doc
                fn #method(
                    &mut self,
                ) -> ::core::result::Result<(), ::ridl_rt::port::SubscribeError> {
                    #mutable_port.subscribe(self.iface, &[#ordinal])
                }
            }
        });
        fixed.push(quote! {
            impl<P: #(#bounds)+*> Subscribe for Client<P>
            where
                #encoding
            {
                #(#subscribes)*
            }
        });
    }

    let inherent = (!methods.is_empty()).then(|| {
        quote! {
            impl<P: #(#bounds)+*> Client<P>
            where
                #encoding
            {
                #(#methods)*
            }
        }
    });

    // The rustdoc names only the traits this interface's client implements:
    // `Events` and `Subscribe` exist on it only when the interface declares
    // an event.
    let traits = if !events.is_empty() {
        "`new` is `ridl_rt::face::Bind`'s, `next_event` is \
         `ridl_rt::face::Events`'s and `subscribe_<event>` is this module's \
         `Subscribe`'s, all in scope through `prelude`."
    } else if nested_events(nested) {
        "`new` is `ridl_rt::face::Bind`'s and `next_event` is \
         `ridl_rt::face::Events`'s, both in scope through `prelude`."
    } else {
        "`new` is `ridl_rt::face::Bind`'s, in scope through `prelude`."
    };
    let new_doc = bind_new_doc(iface);
    let doc = format!(
        "The consumer face of {subject}, generic over exactly \
         the ports the interface's interactions need. Its member methods are \
         inherent; {traits}"
    );

    let port_type = if cell {
        quote! { ::core::cell::RefCell<P> }
    } else {
        quote! { P }
    };
    let mut checks: Vec<TokenStream> = Vec::new();
    if !signals.is_empty() {
        checks.push(quote! {
            #module_trait::register_checks(&port, #number);
        });
    }
    // The checks of each instance of a nested member that has a signal, under
    // the instance's number: a view registers none.
    for member in nested.iter().filter(|member| member.signal) {
        let ty = member.type_path(1);
        let module = member.module_path(1);
        for row in &member.rows {
            let row = Literal::usize_unsuffixed(*row);
            checks.push(quote! {
                <#ty as #module::__ridl_face::__RidlFace<P::Encoding>>::register_checks(
                    &port,
                    <super::#iface as ::ridl_rt::contract::Interface>::NESTED[#row].number,
                );
            });
        }
    }
    let extra_field = shared.then(|| quote! { upload: UploadState, });
    let init = match (cell, shared) {
        (true, true) => {
            quote! { port: ::core::cell::RefCell::new(port), upload: UploadState::new(), }
        }
        (true, false) => quote! { port: ::core::cell::RefCell::new(port), },
        _ => quote! { port, },
    };
    // A client whose interface has no member of its own and no nested event
    // only hands out views, and no method reads its number: the field is
    // kept, so every face has one shape, and allowed as dead code.
    let unread = (signals.is_empty()
        && events.is_empty()
        && commands.is_empty()
        && queries.is_empty()
        && streams.is_empty()
        && !nested_events(nested))
    .then(|| quote! { #[allow(dead_code)] });
    quote! {
        #[doc = #doc]
        pub struct Client<P: #(#bounds)+*> {
            port: #port_type,
            #extra_field
            #unread
            iface: ::ridl_rt::contract::InterfaceNo,
        }

        #inherent

        // A face that uses `iface` as its interface number, for an instance
        // of a nested member; an outer face builds it over a port it already
        // checked, so it checks no catalog and registers no check. Private,
        // so no doc.
        impl<P: #(#bounds)+*> Client<P> {
            #[allow(dead_code)]
            pub(crate) fn __ridl_view(port: P, iface: ::ridl_rt::contract::InterfaceNo) -> Self {
                Client { #init iface }
            }
        }

        impl<P: #(#bounds)+*> ::ridl_rt::face::Bind for Client<P>
        where
            #encoding
        {
            type Port = P;

            #[doc = #new_doc]
            #[track_caller]
            fn new(port: P) -> Self {
                check_catalog(::ridl_rt::port::Attached::catalog(&port));
                #(#checks)*
                Client { #init iface: #number }
            }
        }

        impl<P: #(#bounds)+*> ::ridl_rt::face::Face for Client<P>
        where
            #encoding
        {
            type Interface = super::#iface;
        }

        impl<P: #(#bounds)+*> ::ridl_rt::face::ConsumerFace for Client<P>
        where
            #encoding
        {
        }

        #(#fixed)*
    }
}

/// The face a nested member's accessor is emitted on, and the view it
/// returns: the nested module's type of the same name.
#[derive(Clone, Copy)]
enum ViewOf {
    Client,
    Publisher,
}

/// The accessor of one nested member on `Client` or on `Publisher`: a view of
/// one instance, which is the nested interface's own face of the same kind
/// over this face's port, borrowed, and under the instance's interface
/// number. An indexed member also gets the associated constant of its count,
/// which the accessor checks an index against before it reads the rows.
fn accessor(iface: &Ident, member: &Nested, of: ViewOf) -> TokenStream {
    let method = &member.method;
    let module = member.module_path(1);
    let rows = member.rows_literal();
    let nested = quote! { <super::#iface as ::ridl_rt::contract::Interface>::NESTED };
    let (face, port, what) = match of {
        ViewOf::Client => (
            ident("Client"),
            ident("P"),
            "client over this client's port, which it borrows for the length of \
             each port call, and it reads, subscribes and calls under the \
             instance's interface number"
                .to_string(),
        ),
        ViewOf::Publisher => {
            let verbs = match (member.signal, member.event) {
                (true, true) => "stages signals and raises events",
                (true, false) => "stages signals",
                _ => "raises events",
            };
            (
                ident("Publisher"),
                ident("W"),
                format!(
                    "publisher over this publisher's port, which it borrows for \
                     the length of each port call, and it {verbs} under the \
                     instance's interface number"
                ),
            )
        }
    };
    let view = quote! { #module::#face<::ridl_rt::port::Borrowed<'_, #port>> };
    let events = match of {
        ViewOf::Client if member.event => format!(
            " A view takes no event: an event of the instance, once the view \
             subscribed it, arrives on this client's `next_event` as \
             `Event::{}`.",
            member.camel
        ),
        ViewOf::Publisher if member.signal => " A commit through a view \
             publishes the values staged under that instance on a port that \
             has a commit of its own for each interface \
             (`SignalWriter::commit_interface`); a port that keeps the default \
             of that method commits every staged value. The commit of this \
             publisher commits every value staged through it and through each \
             of its views."
            .to_string(),
        _ => String::new(),
    };
    match member.count {
        Some(count) => {
            let count_const = member.count_const();
            let count = Literal::usize_unsuffixed(count);
            let count_doc = format!(
                "The number of instances of nested member `{}`.",
                member.declared
            );
            let sentence = format!(
                "Returns a view of instance `index` of nested member `{}`, or \
                 `None` when `index` is `Self::{count_const}` or more. The view \
                 is the nested interface's {what}. Several views may be open at \
                 the same time.{events}",
                member.declared
            );
            let doc = member.doc.render(Some(&sentence), &[]);
            quote! {
                #[doc = #count_doc]
                pub const #count_const: ::core::primitive::usize = #count;

                #doc
                pub fn #method(
                    &self,
                    index: ::core::primitive::usize,
                ) -> ::core::option::Option<#view> {
                    const ROWS: [::core::primitive::usize; #count] = #rows;
                    if index >= Self::#count_const {
                        return ::core::option::Option::None;
                    }
                    let number = #nested[ROWS[index]].number;
                    ::core::option::Option::Some(#module::#face::__ridl_view(
                        ::ridl_rt::port::Borrowed::new(&self.port),
                        number,
                    ))
                }
            }
        }
        None => {
            let row = Literal::usize_unsuffixed(member.rows.first().copied().unwrap_or_default());
            let sentence = format!(
                "Returns a view of nested member `{}`. The view is the nested \
                 interface's {what}. Several views may be open at the same \
                 time.{events}",
                member.declared
            );
            let doc = member.doc.render(Some(&sentence), &[]);
            quote! {
                #doc
                pub fn #method(&self) -> #view {
                    let number = #nested[#row].number;
                    #module::#face::__ridl_view(
                        ::ridl_rt::port::Borrowed::new(&self.port),
                        number,
                    )
                }
            }
        }
    }
}

/// The per-interface `Subscribe` trait, one `subscribe_<event>` per event,
/// for an interface that declares one. It lives in the interface module,
/// where every derived type carries a fixed suffix, so its fixed name meets
/// no derived one; both clients implement it. The blocking client's
/// delegation names it by path, `super::Subscribe::subscribe_<event>`, so a
/// member named `subscribe<Event>` cannot capture that call.
fn subscribe_trait(subject: &str, events: &[(Member, &str)]) -> TokenStream {
    let methods = events.iter().map(|(member, _)| {
        let method = format_ident!("subscribe_{}", member.method);
        let doc = subscribe_sentence(member);
        quote! {
            #[doc = #doc]
            fn #method(
                &mut self,
            ) -> ::core::result::Result<(), ::ridl_rt::port::SubscribeError>;
        }
    });
    let doc = format!(
        "Starts delivery of one event of {subject}: one method \
         per event, implemented by `Client` and by `blocking::Client`. A trait \
         rather than inherent methods so that a member of the interface may be \
         named `subscribe<Event>`; `prelude` brings it into scope \
         anonymously."
    );
    quote! {
        #[doc = #doc]
        pub trait Subscribe {
            #(#methods)*
        }
    }
}

/// The face's generated sentence for `subscribe_<event>` of `member`.
fn subscribe_sentence(member: &Member) -> String {
    format!("Starts delivery of event `{}`.", member.declared)
}

/// The per-interface `Invalidate` trait, one `invalidate_<signal>` per
/// signal, for an interface that declares one; `Publisher` implements it.
/// The same reasoning as [`subscribe_trait`].
fn invalidate_trait(subject: &str, signals: &[(Member, &str)]) -> TokenStream {
    let methods = signals.iter().map(|(member, _)| {
        let method = format_ident!("invalidate_{}", member.method);
        let doc = format!(
            "Stages the invalid state for signal `{}`, with \
             `Cause::Declared`. It is published by `commit`.",
            member.declared
        );
        quote! {
            #[doc = #doc]
            fn #method(
                &mut self,
            ) -> ::core::result::Result<(), ::ridl_rt::port::WriteError>;
        }
    });
    let doc = format!(
        "Stages the invalid state of one signal of {subject}: \
         one method per signal, implemented by `Publisher`. A trait rather \
         than inherent methods so that a member of the interface may be named \
         `invalidate<Signal>`; `prelude` brings it into scope anonymously."
    );
    quote! {
        #[doc = #doc]
        pub trait Invalidate {
            #(#methods)*
        }
    }
}

/// The `prelude` module of one interface: the `ridl-rt` face traits the
/// module's types implement, except the marker traits `Face`, `ProviderFace`
/// and `ConsumerFace`, re-exported by name so that a consumer can
/// write `<Client<_> as Bind>::new(port)` from the prelude alone, and the
/// module's own `Subscribe` and `Invalidate` re-exported as `_`, so that two
/// interfaces' preludes glob-imported into one scope do not conflict. Nothing
/// is re-exported that no type of the module implements: no `Events` with no
/// event, no `Publish` with no signal of its own and no nested signal, no
/// `Invalidate` with no signal of its own, no `Subscribe`
/// with no event, and `Timeout` only where the `blocking` module is emitted.
fn prelude(
    subject: &str,
    signals: &[(Member, &str)],
    events: &[(Member, &str)],
    nested_events: bool,
    nested_signals: bool,
    has_blocking: bool,
) -> TokenStream {
    let mut uses: Vec<TokenStream> = vec![quote! { pub use ::ridl_rt::face::Bind; }];
    if !events.is_empty() || nested_events {
        uses.push(quote! { pub use ::ridl_rt::face::Events; });
    }
    if !events.is_empty() {
        uses.push(quote! { pub use super::Subscribe as _; });
    }
    if !signals.is_empty() || nested_signals {
        uses.push(quote! { pub use ::ridl_rt::face::Publish; });
    }
    if !signals.is_empty() {
        uses.push(quote! { pub use super::Invalidate as _; });
    }
    if has_blocking {
        uses.push(quote! {
            #[cfg(feature = "std")]
            pub use ::ridl_rt::face::Timeout;
        });
    }
    // The rustdoc names only the methods the re-exported traits carry, so
    // an interface without an event, a signal or a blocking module is not
    // documented with a method its face lacks.
    let mut methods = vec!["`new`"];
    if !events.is_empty() {
        methods.extend(["`next_event`", "`subscribe_<event>`"]);
    } else if nested_events {
        methods.push("`next_event`");
    }
    if !signals.is_empty() || nested_signals {
        methods.push("`commit`");
    }
    if !signals.is_empty() {
        methods.push("`invalidate_<signal>`");
    }
    if has_blocking {
        methods.extend(["`with_timeout`", "`set_timeout`"]);
    }
    let methods = methods.join(", ");
    let doc = format!(
        "The traits a consumer of {subject}'s face needs in \
         scope. Glob-import this module, `use <this interface's \
         module>::prelude::*;`, and every method of those traits — \
         {methods} — is called as an inherent method would be. Only \
         the `ridl-rt` traits are re-exported by name; this module's own \
         traits are re-exported as `_`, so the preludes of two interfaces can \
         share one scope."
    );
    quote! {
        #[doc = #doc]
        pub mod prelude {
            #(#uses)*
        }
    }
}

/// The name of one call's future type, `<Name>Call`.
fn future_type(call: &Call) -> Ident {
    call_type_ident(call.member.camel, CALL_SUFFIXES[0])
}

/// The name of one call's phase enum, `<Name>Phase`, private to the module.
fn phase_type(call: &Call) -> Ident {
    call_type_ident(call.member.camel, CALL_SUFFIXES[1])
}

/// The suffixes of the three types the face module holds per command and per
/// query: the future `<Name>Call`, the phase enum `<Name>Phase` and the
/// correlation newtype `<Name>Correlation`. No fixed type name of the face
/// module ends with one of them, nor with [`STREAM_SUFFIX`], so a name
/// spelled from a member can meet only another name spelled from a member.
pub(crate) const CALL_SUFFIXES: [&str; 3] = ["Call", "Phase", "Correlation"];

/// The suffix of the fourth type a query with a streamed reply adds, the
/// stream value `<Name>Stream`.
pub(crate) const STREAM_SUFFIX: &str = "Stream";

/// The name of one streamed query's stream value, `<Name>Stream`.
fn stream_type(call: &Call) -> Ident {
    call_type_ident(call.member.camel, STREAM_SUFFIX)
}

/// One call's type of the face module: the member's `camel_case` followed by
/// one of [`CALL_SUFFIXES`]. The claim table (`crate::claims`) claims the
/// names it returns.
pub(crate) fn call_type_ident(camel: &str, suffix: &str) -> Ident {
    ident(&format!("{camel}{suffix}"))
}

/// Whether an interface is declared `internal`. Such an interface gets no
/// face: a face is public API whose signatures name the interface's payload
/// types, and those types may be `pub(crate)` under an `internal` interface,
/// so a public item could name a private type (E0446). The interface's
/// descriptors are still emitted, with the interface's own visibility.
pub(crate) fn is_internal(interface: &v1::Interface) -> bool {
    interface.visibility == v1::Visibility::Internal as i32
}

/// The interaction kinds the face module carries: a signal, an event, a
/// command and a query, including a query whose only stream is its reply.
/// An interface that declares at least one live member of those kinds, or a
/// nested member whose interface has a signal, an event, or a command or a
/// query that the face carries, gets a face module when its face is emitted, and one that
/// declares none (only `fixed` members, members with a stream in another
/// form, or no member) gets none, which is
/// when [`one_interface`] returns `None`. An `internal` interface gets none
/// either (see [`is_internal`]).
pub(crate) fn emits_module(interface: &v1::Interface) -> bool {
    !is_internal(interface)
        && (nested_slots(interface).into_iter().any(has_accessor)
            || interactions(interface).iter().any(|(_, interaction)| {
                face_carries(interaction)
                    && matches!(
                        interaction.shape.as_ref(),
                        Some(
                            v1::interaction::Shape::Signal(_)
                                | v1::interaction::Shape::Event(_)
                                | v1::interaction::Shape::Command(_)
                                | v1::interaction::Shape::Query(_)
                        )
                    )
            }))
}

/// The name of an interface's face module: the pinned `snake_case` of the
/// interface's declared name, through [`ident`].
///
/// This module once had a `snake_case` of its own, which differed
/// from the transform ADR-0016 decision 1 pins on an acronym followed by a
/// word — `HTTPServer` became `httpserver` rather than `http_server`
/// (driftsys/ridl#450). The model carries the pinned spelling only, so
/// reading it closes that divergence.
pub(crate) fn module_ident(
    model: &v1::Model,
    interface: &v1::Interface,
) -> Result<Ident, GenerateError> {
    Ok(ident(&shape_name(model, interface)?.spellings.snake))
}

/// The name of one call's internal send, `send_<name>`.
fn send_fn(call: &Call) -> Ident {
    format_ident!("send_{}", call.member.method)
}

/// The name of one call's internal outcome read: `poll_<name>_ack` for a
/// command, `poll_<name>_reply` for a query.
fn read_fn(call: &Call) -> Ident {
    let suffix = if call.reply_type.is_some() {
        "reply"
    } else {
        "ack"
    };
    format_ident!("poll_{}_{}", call.member.method, suffix)
}

/// One public call method: sends when it is called, and returns the call's
/// future with the result of that attempt inside it (the async face design,
/// note F-4).
///
/// The parameter keeps the ridl name, so a reader sees the name the source
/// used, and the body rebinds it to `__arg` on its first line, before any
/// local is declared. A ridl identifier cannot start with an underscore
/// (`ridl check` refuses one), so `__arg`, like the codec's `__p` and `__v`,
/// cannot be the name of a parameter, and the locals that follow — `deadline`,
/// `phase`, `correlation`, `error` — cannot shadow the argument whatever it is
/// called. The futures' `poll` binds the same `__arg` in place of the ridl
/// name, for the same reason, and the internal send names its port parameter
/// `__port`. `dispatch` binds the decoded argument as `__arg` too.
fn call_method(call: &Call, kind: &str, shared: bool) -> TokenStream {
    let doc = format!(
        "Sends {kind} `{}` and returns its future. The call is sent when this \
         method runs, not when the future is first polled, and the future \
         resolves on the outcome. {}",
        call.member.declared, CALL_METHOD_DOC_TAIL,
    );
    call_method_with(call, &doc, false, shared)
}

/// The second half of a call method's generated sentence, shared by a plain
/// call and a streamed query.
const CALL_METHOD_DOC_TAIL: &str = "A `require` clause that fails, or a send \
    failure other than `SendError::Busy`, is a future that is ready with \
    `ClientError::Send` and sends nothing. `SendError::Busy` is a future that \
    waits for a free slot and sends on a later poll.\n\nThe call's bound is \
    the member's `max`, measured from the port's clock when this method runs; \
    a member with no `max` waits without a bound. The deadline is \
    handed to the port with `Caller::expire_at` when the call is sent, by \
    this method or by the poll that sends it after `SendError::Busy`, and \
    the port decides when the call is lost and which expired outcome it \
    returns; the future resolves only to what the port returns. The future \
    holds this client's port until it is dropped.";

/// [`call_method`] for a query whose reply is a stream: the same send, and a
/// future that resolves to the stream value rather than to a reply. The
/// future holds its port as an `Option`, so that it can hand the borrow to
/// the stream when it resolves.
fn stream_call_method(call: &Call, shared: bool) -> TokenStream {
    let stream = stream_type(call);
    let doc = format!(
        "Sends query `{}` and returns its future, which resolves to the \
         reply stream, `{stream}`, once the first element or the end of the \
         stream arrived. The call is sent when this method runs, not when the \
         future is first polled. {}",
        call.member.declared, CALL_METHOD_DOC_TAIL,
    );
    call_method_with(call, &doc, true, shared)
}

/// The body every call method shares: `port` is the expression the future's
/// `port` field is built from.
fn call_method_with(call: &Call, doc: &str, stream: bool, shared: bool) -> TokenStream {
    let member = &call.member;
    let method = &member.method;
    let descriptor = &member.descriptor;
    let arg = &call.arg;
    let path = ty(call.arg_type);
    let future = future_type(call);
    let phase = phase_type(call);
    let send = send_fn(call);
    let doc = call_doc(call, doc);
    let deprecated = deprecated_attr(member.deprecated);
    let loan = if shared {
        quote! { self.port.get_mut() }
    } else {
        quote! { &mut self.port }
    };
    let now = if shared {
        quote! { self.port.get_mut().now() }
    } else {
        quote! { self.port.now() }
    };
    let port = if stream {
        quote! { Some(#loan) }
    } else {
        loan.clone()
    };
    quote! {
        #doc
        #deprecated
        pub fn #method(&mut self, #arg: #path) -> #future<'_, P> {
            let __arg = #arg;
            let deadline = <#descriptor as ::ridl_rt::contract::Interaction>::MEMBER
                .call_deadline()
                .map(|max| ::ridl_rt::sample::Timestamp(
                    #now.0.saturating_add(max.0),
                ));
            let phase = match #send(#loan, self.iface, &__arg) {
                Ok(correlation) => {
                    if let Some(deadline) = deadline {
                        ::ridl_rt::port::Caller::expire_at(#loan, correlation.0, deadline);
                    }
                    #phase::Waiting(correlation)
                }
                Err(::ridl_rt::port::SendError::Busy) => #phase::Unsent(__arg),
                Err(error) => #phase::Failed(error),
            };
            #future {
                port: #port,
                iface: self.iface,
                phase,
                deadline,
            }
        }
    }
}

/// The occurrence enum one `next_event` routes into.
///
/// A nested member whose interface has an event adds one variant, which holds
/// the nested interface's own `Event`, after the index of the instance for an
/// indexed member. Such an enum derives `Debug`, `Clone` and `PartialEq`
/// only, the three every `Event` derives, because the nested `Event`'s other
/// derives are not known here.
fn event_enum(
    ctx: &Ctx,
    subject: &str,
    events: &[(Member, &str)],
    payloads: &[&v1::TypeRef],
    nested: &[Nested],
) -> TokenStream {
    let mut variants: Vec<TokenStream> = events
        .iter()
        .map(|(member, payload)| {
            let variant = ident(member.camel);
            let path = ty(payload);
            let doc = format!("An occurrence of event `{}`.", member.declared);
            quote! {
                #[doc = #doc]
                #variant(::ridl_rt::sample::Occurrence<#path>)
            }
        })
        .collect();
    for member in nested.iter().filter(|member| member.event) {
        let variant = ident(member.camel);
        let module = member.module_path(1);
        variants.push(if member.count.is_some() {
            let doc = format!(
                "An occurrence of an event of an instance of nested member `{}`, \
                 after the instance's index.",
                member.declared
            );
            quote! {
                #[doc = #doc]
                #variant(::core::primitive::usize, #module::Event)
            }
        } else {
            let doc = format!(
                "An occurrence of an event of nested member `{}`.",
                member.declared
            );
            quote! {
                #[doc = #doc]
                #variant(#module::Event)
            }
        });
    }
    let doc = format!("One occurrence of an event of {subject}.");
    let derives = if nested_events(nested) {
        quote! { #[derive(Debug, Clone, PartialEq)] }
    } else {
        derives::event_derive_attr(ctx, payloads)
    };
    quote! {
        #[doc = #doc]
        #derives
        pub enum Event {
            #(#variants),*
        }
    }
}

// ---------------------------------------------------------------------------
// The provider face.
// ---------------------------------------------------------------------------

/// The provider face of the interface's signals and events, `Publisher<W>`.
///
/// A nested member whose interface has a signal or an event gets an accessor
/// that returns a view of one instance: the nested module's `Publisher` over
/// a `ridl_rt::port::Borrowed` of this publisher's port, which this
/// publisher then holds in a `RefCell`, under the instance's number. The
/// port bounds are the union of the interface's own and those of each such
/// nested interface.
fn publisher(
    iface: &Ident,
    subject: &str,
    payloads: &[&str],
    signals: &[(Member, &str)],
    events: &[(Member, &str)],
    nested: &[Nested],
) -> TokenStream {
    let number = interface_number(iface);
    let port = ident("W");
    let encoding = encoding_bounds(&port, iface, payloads);
    let views: Vec<&Nested> = nested
        .iter()
        .filter(|member| member.signal || member.event)
        .collect();
    // The port is held in a `RefCell` when a view of a nested member borrows
    // it through `&self`.
    let cell = !views.is_empty();
    let loan = if cell {
        quote! { self.port.get_mut() }
    } else {
        quote! { self.port }
    };
    let mut bounds: Vec<TokenStream> = vec![quote! { ::ridl_rt::port::Encoded }];
    if !signals.is_empty() || views.iter().any(|member| member.signal) {
        bounds.push(quote! { ::ridl_rt::port::SignalWriter });
    }
    if !events.is_empty() || views.iter().any(|member| member.event) {
        bounds.push(quote! { ::ridl_rt::port::EventSink });
    }

    let mut methods: Vec<TokenStream> = Vec::new();

    for (member, payload) in signals {
        let method = &member.method;
        let ordinal = &member.ordinal;
        let path = ty(payload);
        let buffer = buffer_prologue(payload_buffer(payload, &port));
        let encode = encode_into(
            payload,
            quote! { &value },
            quote! { buf },
            "the payload buffer",
            &port,
            quote! {
                ::core::result::Result::Err(::ridl_rt::port::WriteError::Contract(
                    ::ridl_rt::error::Contract::InvalidValue(__violation),
                ))
            },
        );
        let set_doc = format!(
            "Stages a new value for signal `{}`. It is published by `commit`.",
            member.declared
        );
        let set_doc = member_doc(member, &set_doc);
        methods.push(quote! {
            #set_doc
            pub fn #method(
                &mut self,
                value: #path,
            ) -> ::core::result::Result<(), ::ridl_rt::port::WriteError> {
                #buffer
                #encode
                #loan.set(self.iface, #ordinal, bytes)
            }
        });
    }

    for (member, payload) in events {
        let method = &member.method;
        let ordinal = &member.ordinal;
        let path = ty(payload);
        let buffer = buffer_prologue(payload_buffer(payload, &port));
        let encode = encode_into(
            payload,
            quote! { &value },
            quote! { buf },
            "the payload buffer",
            &port,
            quote! {
                ::core::result::Result::Err(::ridl_rt::port::RaiseError::Contract(
                    ::ridl_rt::error::Contract::InvalidValue(__violation),
                ))
            },
        );
        let doc = format!("Raises one occurrence of event `{}`.", member.declared);
        let doc = member_doc(member, &doc);
        methods.push(quote! {
            #doc
            pub fn #method(
                &mut self,
                value: #path,
            ) -> ::core::result::Result<(), ::ridl_rt::port::RaiseError> {
                #buffer
                #encode
                #loan.raise(self.iface, #ordinal, bytes, ::core::option::Option::None)
            }
        });
    }

    for member in &views {
        methods.push(accessor(iface, member, ViewOf::Publisher));
    }

    // The member methods above are inherent; `new` and `commit` and the
    // derived `invalidate_<signal>` are trait methods (ADR-0023 decision 7).
    // `commit` exists when the interface or a nested member has a signal;
    // `invalidate_<signal>` only for the interface's own signals.
    let has_commit = !signals.is_empty() || views.iter().any(|member| member.signal);
    let publish = has_commit.then(|| {
        quote! {
            impl<W: #(#bounds)+*> ::ridl_rt::face::Publish for Publisher<W>
            where
                #encoding
            {
                /// Publishes the staged signal changes: every change staged
                /// through this publisher and through each of its views when
                /// this is the publisher of its interface, and only the
                /// changes staged under this instance's interface number
                /// when this is the view of one instance.
                fn commit(&mut self) {
                    if self.iface == #number {
                        #loan.commit()
                    } else {
                        #loan.commit_interface(self.iface)
                    }
                }
            }
        }
    });
    let fixed = (!signals.is_empty()).then(|| {
        let invalidates = signals.iter().map(|(member, _)| {
            let invalidate = format_ident!("invalidate_{}", member.method);
            let ordinal = &member.ordinal;
            quote! {
                fn #invalidate(
                    &mut self,
                ) -> ::core::result::Result<(), ::ridl_rt::port::WriteError> {
                    #loan.invalidate(self.iface, #ordinal)
                }
            }
        });
        quote! {
            impl<W: #(#bounds)+*> Invalidate for Publisher<W>
            where
                #encoding
            {
                #(#invalidates)*
            }
        }
    });

    // The rustdoc names only the traits this interface's publisher
    // implements: `Publish` exists on it when the interface or a nested
    // member declares a signal, and `Invalidate` only when the interface
    // declares one.
    let traits = if !has_commit {
        "`new` is `ridl_rt::face::Bind`'s, in scope through `prelude`."
    } else if signals.is_empty() {
        "`new` is `ridl_rt::face::Bind`'s and `commit` is \
         `ridl_rt::face::Publish`'s, both in scope through `prelude`."
    } else {
        "`new` is `ridl_rt::face::Bind`'s, `commit` is \
         `ridl_rt::face::Publish`'s and `invalidate_<signal>` is this \
         module's `Invalidate`'s, all in scope through `prelude`."
    };
    let new_doc = bind_new_doc(iface);
    let doc = format!(
        "The provider face of {subject}'s signals and events. \
         Its member methods are inherent; {traits}"
    );
    let port_type = if cell {
        quote! { ::core::cell::RefCell<W> }
    } else {
        quote! { W }
    };
    let init = if cell {
        quote! { port: ::core::cell::RefCell::new(port), }
    } else {
        quote! { port, }
    };
    // A publisher whose interface has no signal and no event of its own and
    // no `commit` only hands out views, and no method reads its number: the
    // field is kept, so every face has one shape, and allowed as dead code.
    let unread = (signals.is_empty() && events.is_empty() && !has_commit)
        .then(|| quote! { #[allow(dead_code)] });
    quote! {
        #[doc = #doc]
        pub struct Publisher<W: #(#bounds)+*> {
            port: #port_type,
            #unread
            iface: ::ridl_rt::contract::InterfaceNo,
        }

        impl<W: #(#bounds)+*> Publisher<W>
        where
            #encoding
        {
            #(#methods)*
        }

        // A face that uses `iface` as its interface number, for an instance
        // of a nested member; see `Client::__ridl_view`. Private, so no doc.
        impl<W: #(#bounds)+*> Publisher<W> {
            #[allow(dead_code)]
            pub(crate) fn __ridl_view(port: W, iface: ::ridl_rt::contract::InterfaceNo) -> Self {
                Publisher { #init iface }
            }
        }

        impl<W: #(#bounds)+*> ::ridl_rt::face::Bind for Publisher<W>
        where
            #encoding
        {
            type Port = W;

            #[doc = #new_doc]
            #[track_caller]
            fn new(port: W) -> Self {
                check_catalog(::ridl_rt::port::Attached::catalog(&port));
                Publisher { #init iface: #number }
            }
        }

        impl<W: #(#bounds)+*> ::ridl_rt::face::Face for Publisher<W>
        where
            #encoding
        {
            type Interface = super::#iface;
        }

        impl<W: #(#bounds)+*> ::ridl_rt::face::ProviderFace for Publisher<W>
        where
            #encoding
        {
        }

        #publish

        #fixed
    }
}

/// The `Provider` trait: one method per command and query of the interface,
/// and, for each nested member whose interface has a command or a query that
/// the face carries, an associated type bound on the nested module's `Provider` and an accessor
/// that returns the provider of one instance, which `dispatch` serves the
/// instance's claims with.
fn provider(
    subject: &str,
    commands: &[Call],
    queries: &[Call],
    streams: &[Call],
    nested: &[Nested],
) -> TokenStream {
    let command_methods = commands.iter().map(|call| {
        let member = &call.member;
        let method = &member.method;
        let arg = &call.arg;
        let path = ty(call.arg_type);
        if call.upload() {
            return upload::provider(call);
        }
        let doc = format!(
            "Serves command `{}`. It returns nothing: a command has no failure \
             the application reports (ridl §6.1). Arguments that break their \
             typl constraints or the `require` clauses never reach it.",
            member.declared
        );
        let doc = call_doc(call, &doc);
        let deprecated = deprecated_attr(member.deprecated);
        quote! {
            #doc
            #deprecated
            fn #method(&mut self, #arg: &#path);
        }
    });
    let query_methods = queries.iter().map(|call| {
        if call.upload() {
            return upload_query::provider(call);
        }
        let member = &call.member;
        let method = &member.method;
        let arg = &call.arg;
        let path = ty(call.arg_type);
        let reply_path = ty(call.reply_type.unwrap_or(call.arg_type));
        let doc = format!(
            "Serves query `{}`. A reply that breaks an `ensure` clause is \
             discarded by `serve`, which settles `ContractBroken` instead.",
            member.declared
        );
        let doc = call_doc(call, &doc);
        let deprecated = deprecated_attr(member.deprecated);
        quote! {
            #doc
            #deprecated
            fn #method(&mut self, #arg: &#path) -> #reply_path;
        }
    });
    // A streamed reply: the method returns the source `serve` drives, whose
    // type the application names through the associated type of the
    // member's `camelCase` name.
    let stream_methods = streams.iter().map(|call| {
        if call.upload() {return upload_query::provider(call);}
        let member = &call.member;
        let method = &member.method;
        let source = ident(member.camel);
        let arg = &call.arg;
        let path = ty(call.arg_type);
        if call.raw_stream() {
            let type_doc = format!("The byte source of query `{}`'s reply stream.", member.declared);
            let doc = call_doc(call, "Returns the byte source `serve` drives. It fills chunks up to the stream's LIMIT and sends a partial chunk when the source is pending or ends. Text is checked for UTF-8 and chunk boundaries preserve complete code points. A source interruption stops the stream with Transport::Interrupted.");
            let deprecated = deprecated_attr(member.deprecated);
            return quote! {
                #[doc = #type_doc]
                type #source: ::ridl_rt::face::ByteSource;
                #doc
                #deprecated
                fn #method(&mut self, #arg: &#path) -> Self::#source;
            };
        }
        let element = call.reply_type.unwrap_or(call.arg_type);
        let element_path = ty(element);
        let type_doc = format!(
            "The source of query `{}`'s reply stream, which `serve` polls \
             for each `{element}` it sends.",
            member.declared
        );
        let doc = format!(
            "Serves query `{}`, whose reply is a stream of `{element}`: it \
             returns the source `serve` drives. `serve` polls the source at \
             most once per poll of its own, and only while the stream's window \
             has room; it checks each element against its type before it is \
             sent and ends the stream with `Contract::InvalidValue` on the \
             first one that fails, sends `Ready(None)` as the end of the \
             stream, and an `Interrupted` as `Transport::Interrupted`. The \
             source is dropped once the stream ended, failed, or the caller \
             stopped reading it. `ensure` clauses are not evaluated on a \
             streamed reply.",
            member.declared
        );
        let doc = call_doc(call, &doc);
        let deprecated = deprecated_attr(member.deprecated);
        quote! {
            #[doc = #type_doc]
            type #source: ::ridl_rt::face::Source<Item = #element_path>;
            #doc
            #deprecated
            fn #method(&mut self, #arg: &#path) -> Self::#source;
        }
    });
    let nested_methods = nested.iter().filter(|member| member.call).map(|member| {
        let method = &member.method;
        let source = ident(member.camel);
        let module = member.module_path(1);
        let type_doc = format!(
            "The provider of the instances of nested member `{}`.",
            member.declared
        );
        let (sentence, signature) = match member.count {
            Some(count) => (
                format!(
                    "Returns the provider of instance `index` of nested member \
                     `{}`, which serves the commands and queries of that \
                     instance. `serve` calls it only with an `index` below {count}, \
                     the member's count.",
                    member.declared
                ),
                quote! {
                    fn #method(&mut self, index: ::core::primitive::usize) -> &mut Self::#source;
                },
            ),
            None => (
                format!(
                    "Returns the provider of nested member `{}`, which serves the \
                     commands and queries of that instance.",
                    member.declared
                ),
                quote! {
                    fn #method(&mut self) -> &mut Self::#source;
                },
            ),
        };
        let doc = member.doc.render(Some(&sentence), &[]);
        quote! {
            #[doc = #type_doc]
            type #source: #module::Provider;
            #doc
            #signature
        }
    });
    let nested_doc = if nested.iter().any(|member| member.call) {
        "\n\nThe calls of an instance of a nested member are served by the \
         provider the member's accessor returns, which implements the nested \
         interface's own `Provider`."
    } else {
        ""
    };
    let arguments = if commands.is_empty() && queries.is_empty() && streams.is_empty() {
        ""
    } else {
        "\n\nAn argument is taken by reference because `serve` reads it again \
         when it evaluates a query's `ensure` clauses."
    };
    let doc = format!(
        "What an application implements to serve {subject}'s \
         calls.{arguments}{nested_doc}"
    );
    quote! {
        #[doc = #doc]
        pub trait Provider {
            #(#command_methods)*
            #(#query_methods)*
            #(#stream_methods)*
            #(#nested_methods)*
        }
    }
}

// ---------------------------------------------------------------------------
// Shared pieces.
// ---------------------------------------------------------------------------

/// `check_catalog`, the interface module's private comparison of a port's
/// catalog with the interface's `CATALOG` (ADR-0023 decision 8). It is
/// emitted once per module and called once per binding, so the generated code
/// carries one comparison and one panic message per interface. The whole
/// `CatalogRef` is compared, name and hash. `::core::panic!` keeps it valid
/// under `no_std`. It and every generated function that calls it — both
/// `Bind::new`s, the blocking `Bind::new` and both `serve`s — are
/// `#[track_caller]`, so the panic reports the program's binding call as its
/// location, not a line of the generated file.
fn check_catalog(iface: &Ident, subject: &str) -> TokenStream {
    let message = format!(
        "the face of {subject} was generated from catalog {{:?}}, \
         but the port is attached to catalog {{:?}}"
    );
    // Private, so no doc: every `Bind::new` of the face, and `serve` where the
    // interface emits one, call it once, before they store or use the port.
    quote! {
        #[track_caller]
        fn check_catalog(found: &::ridl_rt::contract::CatalogRef) {
            let expected = <super::#iface as ::ridl_rt::contract::Interface>::CATALOG;
            if *found != *expected {
                ::core::panic!(#message, expected, found);
            }
        }
    }
}

/// The rustdoc of the async `Client`'s and of `Publisher`'s `Bind::new`: the
/// binding, then its `# Panics` section.
fn bind_new_doc(iface: &Ident) -> String {
    format!(
        "Binds the face to a port. The port is held by value: pass a handle, \
         or a `&mut` borrow of one.\n\n{}",
        catalog_panics_doc(
            iface,
            "port",
            "the comparison is made once, before the port is stored",
        )
    )
}

/// The `# Panics` section of every rustdoc whose function compares the
/// port's catalog, directly or through the async face: what panics, where the
/// comparison is made (`when`), and the comparison a program makes first to
/// handle a mismatch without the panic, in the paths a consumer of the
/// generated crate writes.
pub(super) fn catalog_panics_doc(iface: &Ident, port: &str, when: &str) -> String {
    format!(
        "# Panics\n\nPanics when `{port}` is attached to a catalog other than \
         the one this face was generated from, that is, when the package name \
         or the catalog hash differs (ADR-0023 decision 8); {when}. A program \
         that must not panic makes the same comparison first, \
         `{port}.catalog() == <{iface} as ridl_rt::contract::Interface>::CATALOG` \
         with `ridl_rt::port::Attached` in scope, where `{iface}` is the \
         interface's descriptor type, declared beside this interface's \
         module, and handles a mismatch its own way."
    )
}

/// `__RidlFace`, the module's private trait, and its implementation for the
/// interface's descriptor type. Every face module has both, also a module
/// with none of the routines below, so that a face of another interface can
/// name `<Iface>: __RidlFace<P::Encoding>` for any interface it nests. The trait is generic over the encoding `E`, and the
/// implementation carries the module's encoding predicates over `E`, so a
/// generic caller names one predicate, `<Iface>: __RidlFace<P::Encoding>`,
/// and not the payload types of the module. Its routines, each present when
/// the interface has what it serves:
///
/// - `register_checks`, when the interface has a signal: registers the check
///   of every signal with the port under interface number `iface`;
/// - `decode_event`, when it has an event: the ordinal match of the event
///   poll ([`decode_event`]);
/// - `dispatch_claim`, when it has a command or a query and no stream member
///   and no upload: the per-claim match of `dispatch` ([`dispatch_claim`]);
/// - `Streams` and the routines `streams_new`, `streams_claim`,
///   `streams_drive`, `streams_take_started` and `streams_stop`, when it has a
///   stream member or an upload and no nested member whose interface has one:
///   the generic associated type is the interface's `Streams`, and each
///   routine is the method of that name, so that an outer face holds the
///   `Streams` of each instance of a nested member without naming the payload
///   types of the nested interface.
///
/// The module's own `Bind::new` of `Client`, `poll_next_event` and
/// `dispatch` call these routines, so one code path serves the module's own
/// number and any other number a caller passes.
#[allow(clippy::too_many_arguments)]
fn face_trait(
    iface: &Ident,
    payloads: &[&str],
    signals: &[(Member, &str)],
    events: &[(Member, &str)],
    commands: &[Call],
    queries: &[Call],
    streams: &[Call],
    nested: &[Nested],
) -> TokenStream {
    let mut declarations: Vec<TokenStream> = Vec::new();
    let mut routines: Vec<TokenStream> = Vec::new();
    if !signals.is_empty() {
        declarations.push(quote! {
            fn register_checks<P: ::ridl_rt::port::SignalReader>(
                port: &P,
                iface: ::ridl_rt::contract::InterfaceNo,
            );
        });
        let checks = signals.iter().map(|(member, payload)| {
            let ordinal = &member.ordinal;
            let path = ty(payload);
            quote! {
                ::ridl_rt::port::SignalReader::check_with(
                    port, iface, #ordinal,
                    ::ridl_rt::payload::check::<#path, E>,
                );
            }
        });
        routines.push(quote! {
            fn register_checks<P: ::ridl_rt::port::SignalReader>(
                port: &P,
                iface: ::ridl_rt::contract::InterfaceNo,
            ) {
                #(#checks)*
            }
        });
    }
    if !events.is_empty() {
        declarations.push(quote! {
            fn decode_event(
                occurrence: &::ridl_rt::port::RawOccurrence,
                bytes: &[u8],
            ) -> ::core::result::Result<super::Event, ::ridl_rt::port::ReadError>;
        });
        routines.push(decode_event(events));
    }
    if splits_claims(commands, queries, streams) {
        declarations.push(quote! {
            fn dispatch_claim<H, Pr: super::Provider>(
                h: &mut H,
                p: &mut Pr,
                claim: &::ridl_rt::port::Claim,
                buf: &mut [u8],
            ) -> ::core::result::Result<(), ::ridl_rt::port::SettleError>
            where
                H: ::ridl_rt::port::Handler + ::ridl_rt::port::Encoded<Encoding = E>;
        });
        routines.push(dispatch_claim(commands, queries));
    }
    if has_streams(commands, queries, streams) && !nested.iter().any(|member| member.stream) {
        // The bounds of the handler and the provider that the inherent items
        // of `Streams` carry, over the encoding `E`. An outer face names
        // `Streams` through this trait and not by its own path, because the
        // payload types of an interface of another package are not known to
        // it, and states these bounds once, here.
        let bounds = |provider: TokenStream| {
            quote! {
                H: ::ridl_rt::port::Encoded<Encoding = E>
                    + ::ridl_rt::port::Handler
                    + ::ridl_rt::port::Wakeable
                    + ::ridl_rt::port::StreamHandler,
                P: #provider
            }
        };
        let declared_bounds = bounds(quote! { super::Provider });
        let bounds = bounds(quote! { Provider });
        // The routines have a caller only in the face of an interface that
        // nests this one, which this package may not have, so an unused one
        // is no defect.
        declarations.push(quote! {
            type Streams<H, P> where #declared_bounds;
            #[allow(dead_code)]
            fn streams_new<H, P>() -> Self::Streams<H, P> where #declared_bounds;
            #[allow(dead_code)]
            fn streams_claim<H, P>(
                streams: &mut Self::Streams<H, P>,
                h: &mut H,
                p: &mut P,
                claim: &::ridl_rt::port::Claim,
                buf: &mut [u8],
            ) -> ::core::result::Result<(), ::ridl_rt::port::SettleError>
            where #declared_bounds;
            #[allow(dead_code)]
            fn streams_drive<H, P>(
                streams: &mut Self::Streams<H, P>,
                h: &mut H,
                p: &mut P,
                cx: &mut ::core::task::Context<'_>,
                budget: &mut usize,
            ) -> bool
            where #declared_bounds;
            #[allow(dead_code)]
            fn streams_take_started<H, P>(streams: &mut Self::Streams<H, P>) -> bool
            where #declared_bounds;
            #[allow(dead_code)]
            fn streams_stop<H, P>(streams: &mut Self::Streams<H, P>, h: &mut H)
            where #declared_bounds;
        });
        routines.push(quote! {
            type Streams<H, P> = Streams<H, P> where #bounds;
            fn streams_new<H, P>() -> Self::Streams<H, P> where #bounds {
                Streams::new()
            }
            fn streams_claim<H, P>(
                streams: &mut Self::Streams<H, P>,
                h: &mut H,
                p: &mut P,
                claim: &::ridl_rt::port::Claim,
                buf: &mut [u8],
            ) -> ::core::result::Result<(), ::ridl_rt::port::SettleError>
            where #bounds
            {
                streams.claim(h, p, claim, buf)
            }
            fn streams_drive<H, P>(
                streams: &mut Self::Streams<H, P>,
                h: &mut H,
                p: &mut P,
                cx: &mut ::core::task::Context<'_>,
                budget: &mut usize,
            ) -> bool
            where #bounds
            {
                streams.drive(h, p, cx, budget)
            }
            fn streams_take_started<H, P>(streams: &mut Self::Streams<H, P>) -> bool
            where #bounds
            {
                streams.take_started()
            }
            fn streams_stop<H, P>(streams: &mut Self::Streams<H, P>, h: &mut H)
            where #bounds
            {
                streams.stop(h)
            }
        });
    }
    let encoding = encoding_bounds_over(&quote! { E }, iface, payloads);
    // Private, so no doc: the routines a face of another interface calls for
    // an instance of this one, under the instance's number, and that this
    // module's own face calls under its own number. The trait is `pub` in a
    // `pub(crate)` module, so it cannot be named outside the crate, and a
    // public impl whose `where` clause names it draws no `private_bounds`
    // lint, which a `pub(crate)` trait would.
    quote! {
        pub(crate) mod __ridl_face {
            pub trait __RidlFace<E: ::ridl_rt::encoding::Encoding> {
                #(#declarations)*
            }
        }

        impl<E: ::ridl_rt::encoding::Encoding> __ridl_face::__RidlFace<E> for super::#iface
        where
            #encoding
        {
            #(#routines)*
        }
    }
}

/// Whether the interface keeps a running stream in a slot of `Streams`: it has
/// a stream member, or a command or a query with a stream parameter.
fn has_streams(commands: &[Call], queries: &[Call], streams: &[Call]) -> bool {
    !streams.is_empty() || commands.iter().chain(queries).any(Call::upload)
}

/// The path through which a generic item of the face module calls a routine
/// of [`face_trait`]: `<super::<Iface> as __ridl_face::__RidlFace<encoding>>`.
fn face_trait_path(iface: &Ident, encoding: TokenStream) -> TokenStream {
    quote! { <super::#iface as __ridl_face::__RidlFace<#encoding>> }
}

/// The interface's number, named through its descriptor rather than repeated
/// as a literal.
fn interface_number(iface: &Ident) -> TokenStream {
    quote! { <super::#iface as ::ridl_rt::contract::Interface>::NUMBER }
}

/// A type reference as the face names it. A same-package declaration is
/// emitted beside the face module, so it is reached through `super::`; a
/// cross-package reference keeps the `crate::`-anchored path [`type_path`]
/// builds.
pub(super) fn ty(reference: &str) -> TokenStream {
    if reference.contains('.') {
        type_path(reference)
    } else {
        let id = ident(reference);
        quote! { super::#id }
    }
}

/// The payload types an interface's face encodes or decodes: the signal and
/// event payloads, then each call's argument and reply — a streamed reply's
/// element among them — in declaration order, each once.
///
/// It is the list the `where` clause of every item of the face names, one
/// `Payload` predicate per entry, so an interface is tied to exactly the
/// codecs its own interactions use and to no other.
fn payload_types<'a>(
    signals: &[(Member<'a>, &'a str)],
    events: &[(Member<'a>, &'a str)],
    commands: &[Call<'a>],
    queries: &[Call<'a>],
    streams: &[Call<'a>],
) -> Vec<&'a str> {
    fn push<'a>(types: &mut Vec<&'a str>, name: &'a str) {
        if !name.is_empty() && !types.contains(&name) {
            types.push(name);
        }
    }

    let mut types: Vec<&'a str> = Vec::new();
    for (_, payload) in signals.iter().chain(events) {
        push(&mut types, payload);
    }
    for call in commands.iter().chain(queries).chain(streams) {
        push(&mut types, call.arg_type);
        if let Some(element) = call.input {
            push(&mut types, element);
        }
        if let Some(reply) = call.reply_type {
            push(&mut types, reply);
        }
    }
    types
}

/// The predicates that tie the face to the encoding of port `port`:
/// `super::#iface: ::ridl_rt::contract::Sizes<#port::Encoding>` and one
/// `#T: ::ridl_rt::payload::Payload<#port::Encoding>` per entry of `payloads`.
///
/// A trait's `where` clause is not assumed by its users on stable Rust, so
/// generic code that encodes or decodes a payload states the predicate itself.
/// It is written as a `where` clause on every impl and every free function of
/// the face; a struct carries only its port bounds, except `Serve`, whose
/// claim-buffer field projects through `Sizes`, and except the `Drop` impl of
/// a call future, which Rust requires to repeat its type's bounds exactly.
///
/// Each predicate ends with a comma, so the clause is written after the port
/// predicates of the item it sits on.
fn encoding_bounds(port: &Ident, iface: &Ident, payloads: &[&str]) -> TokenStream {
    encoding_bounds_over(&quote! { #port::Encoding }, iface, payloads)
}

/// [`encoding_bounds`] over the encoding `encoding` names, a port's
/// `P::Encoding` or the type parameter `E` of the module's [`face_trait`].
fn encoding_bounds_over(encoding: &TokenStream, iface: &Ident, payloads: &[&str]) -> TokenStream {
    let payloads = payloads.iter().map(|name| {
        let path = ty(name);
        quote! { #path: ::ridl_rt::payload::Payload<#encoding>, }
    });
    quote! {
        super::#iface: ::ridl_rt::contract::Sizes<#encoding>,
        #(#payloads)*
    }
}

/// A zeroed stack buffer of the payload's own type, exactly as large as any
/// legal value of `type_name`: the `Payload::BUFFER` of the encoding port
/// `port` carries.
fn payload_buffer(type_name: &str, port: &Ident) -> TokenStream {
    let path = ty(type_name);
    quote! {
        <#path as ::ridl_rt::payload::Payload<#port::Encoding>>::BUFFER
    }
}

/// The two statements that put `buffer` on the stack and bind `buf` to its
/// bytes.
///
/// `Payload::Buffer` and `Sizes::ClaimBuffer` are associated types, so the
/// value `buffer` evaluates to is not an array the compiler can index or
/// coerce to a slice; the trait states `AsMut<[u8]>` for exactly this, and the
/// emitted code reaches the bytes through it. The storage carries the
/// emitter-owned name `__buf`, which no ridl identifier can be, so the slice
/// keeps the name `buf` the bodies below use.
fn buffer_prologue(buffer: TokenStream) -> TokenStream {
    quote! {
        let mut __buf = #buffer;
        let buf: &mut [::core::primitive::u8] = ::core::convert::AsMut::as_mut(&mut __buf);
    }
}

/// Encodes `value` into `target` and binds the encoded bytes as `bytes`, or
/// leaves the enclosing function with `contract` when the encoder refuses the
/// value.
///
/// `bytes` is `Encoded::bytes`, the subslice of `target` the encoder actually
/// wrote, and a call site passes that slice on unchanged. It is **not** a
/// length, and the bytes are **not** necessarily a prefix of `target`: a
/// FlatBuffers builder fills a buffer from its end, which is why
/// [`Encoded::bytes`](ridl_rt::payload::Encoded::bytes) is documented as a
/// subslice. A call site that reconstructed `&target[..len]` would send the
/// wrong bytes for any such encoding.
///
/// The encode is a `let` statement and not a tail expression. Its scrutinee is
/// a temporary that borrows the buffer, and under edition 2021 a tail
/// expression's temporaries outlive the block's locals, so the payload buffer
/// declared beside it would be dropped while still borrowed.
fn encode_into(
    type_name: &str,
    value: TokenStream,
    target: TokenStream,
    target_name: &str,
    port: &Ident,
    contract: TokenStream,
) -> TokenStream {
    let path = ty(type_name);
    let failures = encode_failures(type_name, target_name);
    quote! {
        let bytes = match ::ridl_rt::payload::Ref::<#path, #port::Encoding>::encode(
            #value,
            #target,
        ) {
            Ok(encoded) => encoded.bytes(),
            Err(::ridl_rt::payload::EncodeError::Contract(__violation)) => {
                return #contract;
            }
            #failures
        };
    }
}

/// The settlement of a query's encoded reply: when the handler refuses the
/// reply as too large, the claim is settled again as `Transport::Corrupt`, the
/// outcome `ridl-transport-ws` settles it with. Without the second settlement
/// no code settles the claim, because the handler is the port that refused
/// (driftsys/ridl#1260). The result is that of the last settlement.
fn settle_reply(claim: TokenStream) -> TokenStream {
    quote! {
        match h.settle(#claim, Ok(bytes)) {
            Err(::ridl_rt::port::SettleError::TooLarge { .. }) => h.settle(
                #claim,
                Err(::ridl_rt::error::CallError::Transport(
                    ::ridl_rt::error::Transport::Corrupt,
                )),
            ),
            settled => settled,
        }
    }
}

/// The same encode where the outcome is a settlement rather than a return:
/// the expression evaluates to `ok`, with the encoded bytes bound as `bytes`,
/// or to `contract`, with the encoder's violation bound as `__violation`.
///
/// `dispatch` settles a claim on every path and returns the pass's own
/// result, so a refused reply is settled here and not returned.
fn encode_into_settled(
    type_name: &str,
    value: TokenStream,
    target: TokenStream,
    target_name: &str,
    port: &Ident,
    ok: TokenStream,
    contract: TokenStream,
) -> TokenStream {
    let path = ty(type_name);
    let failures = encode_failures(type_name, target_name);
    quote! {
        match ::ridl_rt::payload::Ref::<#path, #port::Encoding>::encode(
            #value,
            #target,
        ) {
            Ok(encoded) => {
                let bytes = encoded.bytes();
                #ok
            }
            Err(::ridl_rt::payload::EncodeError::Contract(__violation)) => #contract,
            #failures
        }
    }
}

/// The arms both encode shapes carry for a failure that is not a contract
/// error.
///
/// `target` is at least `<T as Payload<P::Encoding>>::MAX_SIZE` bytes at every
/// call site, and `MAX_SIZE` is the largest encoded size of any legal value, so
/// `EncodeError::Capacity` cannot arise from a value the encoder accepted.
/// Reaching it means the value breaks a constraint the encoder does not check,
/// such as a named scalar built through `new_unchecked`, or its `Payload`
/// implementation does not honor `MAX_SIZE` — a provider-side implementation
/// defect, not one of the five protocol outcomes. It is therefore an explicit
/// `unreachable!` naming the type, the needed size and the available size, and
/// never a manufactured contract error: `EncodeError::Capacity` carries no
/// received bytes and no violated rule to report.
///
/// `EncodeError::Contract` is handled by each shape above, and is not a panic:
/// a bounded collection is a plain field of the generated type, so a value
/// longer than its declared bound is representable (driftsys/ridl#829), and
/// the encoder refusing it is a contract error the call site carries as the
/// typed error that path already returns.
///
/// The violation's binding carries the emitter-owned name `__violation`, which
/// no ridl identifier can be, so a ridl parameter cannot shadow it.
fn encode_failures(type_name: &str, target_name: &str) -> TokenStream {
    encode_failure_arms(&format!("`{type_name}`"), target_name)
}

/// The arms of [`encode_failures`] with the encoded value named by
/// `subject`, for a call site that is generic over the type it encodes, as
/// `serve`'s stream step is.
fn encode_failure_arms(subject: &str, target_name: &str) -> TokenStream {
    let capacity = format!(
        "encoding {subject} needs {{}} bytes and {target_name} has {{}}; a legal value \
         cannot exceed the `MAX_SIZE` of its `Payload` in the port's encoding, so the value \
         breaks a constraint the encoder does not check or its `Payload` implementation does \
         not honor `MAX_SIZE`"
    );
    let other = format!("encoding {subject} failed");
    quote! {
        Err(::ridl_rt::payload::EncodeError::Capacity { needed, available }) => {
            unreachable!(#capacity, needed, available)
        }
        Err(_) => unreachable!(#other),
    }
}

/// Checks a claim's argument bytes and decodes them, or gives the settlement
/// the failure maps to: malformed bytes are a transport corruption, and a
/// value that breaks its typl constraints is a contract error carrying the
/// violation.
fn decode_args(type_name: &str, port: &Ident) -> TokenStream {
    let path = ty(type_name);
    quote! {
        match ::ridl_rt::payload::Ref::<#path, #port::Encoding>::verify(
            &buf[..claim.len],
        ) {
            Ok(checked) => Ok(checked.decode()),
            Err(::ridl_rt::payload::VerifyError::Structure(_)) => {
                Err(::ridl_rt::error::CallError::Transport(
                    ::ridl_rt::error::Transport::Corrupt,
                ))
            }
            Err(::ridl_rt::payload::VerifyError::Contract(violation)) => {
                Err(::ridl_rt::error::CallError::Contract(
                    ::ridl_rt::error::Contract::InvalidValue(violation),
                ))
            }
            Err(_) => Err(::ridl_rt::error::CallError::Transport(
                ::ridl_rt::error::Transport::Corrupt,
            )),
        }
    }
}

/// The name of a call method's one argument, in snake case: the declared
/// parameter's own name when the call sends that parameter as it is, and
/// `args` when it sends the induced argument struct, whose fields are the
/// parameters (driftsys/ridl#713).
///
/// `declared` is whether the lowering stated a request payload, which it does
/// for exactly one named parameter and for no other shape. The fallback is
/// unreachable under it; it is a value rather than a panic because codegen is
/// total.
fn call_arg_name(params: &[v1::Param], declared: bool) -> Ident {
    if !declared {
        return ident("args");
    }
    params
        .iter()
        .find(|param| {
            !matches!(
                param.r#type.as_ref().and_then(|ty| ty.kind.as_ref()),
                Some(v1::r#type::Kind::Stream(_))
            )
        })
        .map_or_else(
            || ident("args"),
            |param| ident(snake_of(param.name.as_ref())),
        )
}

/// The canonical IR text of the type one payload names.
fn payload_reference(payload: Option<&v1::Payload>) -> &str {
    payload
        .and_then(|payload| payload.r#type.as_ref())
        .map(|reference| reference.reference.as_str())
        .unwrap_or_default()
}

/// Inline storage for a streamed reply, sized by the element or chunk bound.
fn stream_buffer(call: &Call, port: &Ident) -> TokenStream {
    if call.raw_stream() {
        let limit = Literal::usize_unsuffixed(call.limit);
        quote! { [0u8; #limit] }
    } else {
        payload_buffer(call.reply_type.unwrap_or(call.arg_type), port)
    }
}

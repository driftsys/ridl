//! The blocking client and `blocking::serve`: the emitter of the `blocking`
//! module, under the emitted crate's `std` feature (the async face design,
//! notes F-10 and F-11). The face as a whole is described in the
//! documentation of the parent module, `face.rs`.
//!
//! Every waiting method here — a command, a query, `next_event` and `serve` —
//! is `ridl_rt::task::block_on` over the async face's future, polled through
//! `&mut` because every face future is `Unpin`, so the two clients cannot
//! diverge: the future is the one source of a call's behaviour, and this
//! module adds the thread's wait and one timeout per client. A signal read
//! and a `subscribe_*` never wait, and delegate to the async client
//! unchanged. `serve` is emitted for a command or a query with a plain reply,
//! including one with an upload; an event-only interface gets the client alone.
//!
//! What the timeout does and does not bound: the member's `max` is measured
//! by the future on the port's clock for a call that is not yet sent, and the
//! future reads that clock only when it is polled, which under `block_on` is
//! when the port wakes it. For a sent call the future hands the deadline to
//! the port with `Caller::expire_at`, and the expired outcome is the port's.
//! A runtime that expires the call and wakes the waiter ends the call at
//! `max`; `ridl-loopback` expires a call only when it is read, and wakes
//! nobody when its clock is advanced, so over it a call whose provider never
//! serves returns only at the client's timeout (the async face design, F-11,
//! and the paragraph "The limit, stated" of `docs/design/ridl-loopback.md`).
//! At the client's own timeout the client still answers `Undelivered` or
//! `Timeout` for a sent call, because its timeout, and not the port, ended
//! the wait. The emitted rustdoc says the same.
//!
//! The module is emitted for an event, a command or a query with a plain
//! reply, and for a nested member whose interface has an event or a call; a
//! signal-only interface whose nested members' interfaces have signals only
//! gets no `blocking` module. An upload command
//! or an upload query with a plain reply adds blocking `serve` but no blocking
//! client method; a nested member whose interface has a call also adds
//! blocking `serve`. When the module is emitted, a signal, an event, a plain
//! call or a nested member whose interface has a signal, an event or a call
//! adds its `Client`. A query with a streamed
//! reply, including a duplex query, adds neither blocking form, so an interface
//! whose only waiting members are such queries gets no `blocking` module.
//! When the module is emitted for an interface that also has such a query,
//! its `Client` repeats the async client's
//! bounds, the stream extension included, and its `serve` repeats `serve`'s
//! bound on `StreamHandler`.

use super::{
    Call, Member, Nested, allow_deprecated, call_doc, catalog_panics_doc, client_bounds,
    deprecated_attr, ident, member_doc, nested_bounds, nested_events, type_path,
};
use proc_macro2::{Ident, TokenStream};
use quote::{format_ident, quote};

/// A type reference as the blocking module names it: one module deeper than
/// the face module, so a same-package declaration is `super::super::<Name>`,
/// and a cross-package reference keeps its `crate::`-anchored path.
fn ty(reference: &str) -> TokenStream {
    if reference.contains('.') {
        type_path(reference)
    } else {
        let id = ident(reference);
        quote! { super::super::#id }
    }
}

/// The face's encoding predicates, as the blocking module names them: the
/// parent module's [`super::encoding_bounds`] with every same-package path one
/// module deeper. Each predicate ends with a comma, as the parent's do.
fn encoding_bounds(port: &Ident, iface: &Ident, payloads: &[&str]) -> TokenStream {
    let payloads = payloads.iter().map(|name| {
        let path = ty(name);
        quote! { #path: ::ridl_rt::payload::Payload<#port::Encoding>, }
    });
    quote! {
        super::super::#iface: ::ridl_rt::contract::Sizes<#port::Encoding>,
        #(#payloads)*
    }
}

/// The `blocking` module, or nothing for an interface with no event, command
/// or query.
#[allow(clippy::too_many_arguments)]
pub(super) fn blocking(
    iface: &Ident,
    subject: &str,
    payloads: &[&str],
    signals: &[(Member, &str)],
    events: &[(Member, &str)],
    commands: &[Call],
    queries: &[Call],
    streams: &[Call],
    nested: &[Nested],
) -> Option<TokenStream> {
    let has_calls = !commands.is_empty() || !queries.is_empty();
    let nested_waits = nested.iter().any(|member| member.event || member.call);
    if events.is_empty() && !has_calls && !nested_waits {
        return None;
    }
    // The deadline helper serves the waiting methods of this module's own
    // client and `serve`, which serves the calls of the nested members too;
    // an accessor forwards its timeout to the view and waits on nothing, so a
    // module with accessors alone has no helper.
    let nested_calls = nested.iter().any(|member| member.call);
    let mut items = Vec::new();
    if !events.is_empty() || nested_events(nested) || has_calls || nested_calls {
        items.push(deadline_after());
    }
    let has_client = !signals.is_empty()
        || !events.is_empty()
        || !nested.is_empty()
        || queries.iter().any(|call| !call.upload())
        || commands.iter().any(|call| !call.upload());
    if has_client {
        let mut encoding = encoding_bounds(&ident("P"), iface, payloads);
        encoding.extend(nested_bounds(nested, &quote! { P::Encoding }, 2));
        items.push(client(
            iface, subject, &encoding, signals, events, commands, queries, streams, nested,
        ));
    }
    if has_calls || nested_calls {
        let mut encoding = encoding_bounds(&ident("H"), iface, payloads);
        encoding.extend(nested_bounds(
            nested.iter().filter(|member| member.call),
            &quote! { H::Encoding },
            2,
        ));
        items.push(serve(
            iface,
            subject,
            &encoding,
            !streams.is_empty()
                || commands
                    .iter()
                    .chain(queries)
                    .chain(streams)
                    .any(Call::upload)
                || nested.iter().any(|member| member.stream),
        ));
    }

    let doc = format!(
        "The blocking face of {subject}, under the crate's `std` \
         feature: `Client`, and `serve` when the interface declares a command \
         or a query, as `ridl_rt::task::block_on` over the async face's \
         futures, each bounded by a timeout. What a call does is the future's; \
         this module adds the thread's wait and the timeout."
    );
    let doc = if has_client {
        doc
    } else {
        format!(
            "The blocking provider face of {subject}, under the crate's std feature. The serve function runs the async provider until its timeout or a port failure."
        )
    };
    Some(quote! {
        #[doc = #doc]
        #[cfg(feature = "std")]
        pub mod blocking {
            #(#items)*
        }
    })
}

/// The one place a timeout becomes a `block_on` deadline. `checked_add`
/// rather than `+`: `Instant + Duration` panics when the sum cannot be
/// represented, and the call future's own deadline saturates for the same
/// reason; a timeout that large is a wait with no bound.
fn deadline_after() -> TokenStream {
    // The emitted function returns the instant `timeout` ends for a wait that
    // starts now: `None` with no timeout, and with a timeout so large that the
    // instant cannot be represented, which is then a wait with no bound. It
    // is private, so it carries no doc.
    quote! {
        fn __deadline_after(
            timeout: ::core::option::Option<::std::time::Duration>,
        ) -> ::core::option::Option<::std::time::Instant> {
            timeout.and_then(|timeout| ::std::time::Instant::now().checked_add(timeout))
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn client(
    iface: &Ident,
    subject: &str,
    encoding: &TokenStream,
    signals: &[(Member, &str)],
    events: &[(Member, &str)],
    commands: &[Call],
    queries: &[Call],
    streams: &[Call],
    nested: &[Nested],
) -> TokenStream {
    // The blocking client is the async one and its timeout, so it repeats the
    // async client's port bounds, the stream extension included: the inner
    // async client is built over the same `P`.
    let bounds = client_bounds(signals, events, commands, queries, streams, nested);
    let new_doc = format!(
        "Binds the face to a port, with no timeout. The port is held by value: \
         pass a handle, or a `&mut` borrow of one.\n\n{}",
        catalog_panics_doc(
            iface,
            "port",
            "the comparison is made once, by `super::Client`'s `new`",
        )
    );
    let mut methods: Vec<TokenStream> = Vec::new();

    for (member, payload) in signals {
        let method = &member.method;
        let path = ty(payload);
        let doc = format!(
            "Reads signal `{}`, as `Client::{method}` does: a read never waits.",
            member.declared
        );
        let doc = member_doc(member, &doc);
        let deprecated = deprecated_attr(member.deprecated);
        let allow = allow_deprecated(std::iter::once(member));
        methods.push(quote! {
            #doc
            #deprecated
            #allow
            pub fn #method(
                &self,
            ) -> ::core::result::Result<
                ::ridl_rt::sample::Sample<#path>,
                ::ridl_rt::port::ReadError,
            > {
                super::Client::#method(&self.inner)
            }
        });
    }

    for call in commands.iter().filter(|call| !call.upload()) {
        methods.push(call_method(call, "command", quote! { () }, "Undelivered"));
    }

    for call in queries.iter().filter(|call| !call.upload()) {
        methods.push(call_method(
            call,
            "query",
            ty(call.reply_type.unwrap_or(call.arg_type)),
            "Timeout",
        ));
    }

    for member in nested {
        methods.push(accessor(member));
    }

    // The member methods above are inherent; the fixed methods and the
    // derived `subscribe_<event>` are trait methods (ADR-0023 decision 7),
    // and this client's own calls into the async one go through the traits'
    // paths, so a member named `new`, `nextEvent` or `subscribe<Event>`
    // cannot capture them. A member keeps the dot call for every fixed name
    // but `with_timeout`: `Timeout::with_timeout` takes `self` by value, and
    // Rust's method probe tries the by-value receiver before `&mut`, so on a
    // client held by value `client.with_timeout(x)` is the trait method even
    // beside a member `withTimeout`, which the consumer reaches through the
    // inherent path `blocking::Client::with_timeout(&mut client, x)`.
    let subscribe_impl = (!events.is_empty()).then(|| {
        let subscribes = events.iter().map(|(member, _)| {
            let method = format_ident!("subscribe_{}", member.method);
            let doc = format!(
                "Starts delivery of event `{}`, as the async client's \
                 `Subscribe::{method}` does.",
                member.declared
            );
            let doc = member_doc(member, &doc);
            quote! {
                #doc
                fn #method(
                    &mut self,
                ) -> ::core::result::Result<(), ::ridl_rt::port::SubscribeError> {
                    super::Subscribe::#method(&mut self.inner)
                }
            }
        });
        quote! {
            impl<P: #(#bounds)+*> super::Subscribe for Client<P>
            where
                #encoding
            {
                #(#subscribes)*
            }
        }
    });
    let events_impl = (!events.is_empty() || nested_events(nested)).then(|| {
        let doc = format!(
            "Waits for the next occurrence of any subscribed event of \
             {subject} and returns it, routed to its variant by ordinal, \
             or `Ok(None)` when this client's timeout passes first. With no \
             timeout it returns only with an occurrence or a read failure. It \
             is `block_on` over the async client's \
             `ridl_rt::face::Events::next_event`."
        );
        quote! {
            impl<P: #(#bounds)+*> ::ridl_rt::face::Events for Client<P>
            where
                #encoding
            {
                type Next<'a> = ::core::result::Result<
                    ::core::option::Option<super::Event>,
                    ::ridl_rt::port::ReadError,
                > where Self: 'a;

                #[doc = #doc]
                fn next_event(
                    &mut self,
                ) -> ::core::result::Result<
                    ::core::option::Option<super::Event>,
                    ::ridl_rt::port::ReadError,
                > {
                    let __deadline = __deadline_after(self.timeout);
                    let mut __next = ::ridl_rt::face::Events::next_event(&mut self.inner);
                    match ::ridl_rt::task::block_on(&mut __next, __deadline) {
                        Some(Ok(event)) => Ok(Some(event)),
                        Some(Err(error)) => Err(error),
                        None => Ok(None),
                    }
                }
            }

            #subscribe_impl
        }
    });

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

    // The rustdoc names only the traits this client implements: `Events`
    // and `Subscribe` exist on it only when the interface declares an event.
    let events_traits = if !events.is_empty() {
        ", `next_event` is `ridl_rt::face::Events`'s and `subscribe_<event>` \
         is the parent module's `Subscribe`'s"
    } else if nested_events(nested) {
        ", `next_event` is `ridl_rt::face::Events`'s"
    } else {
        ""
    };
    let doc = format!(
        "The blocking consumer face of {subject}: the async \
         `Client` with a timeout, over the same ports. Every call is \
         `ridl_rt::task::block_on` over the async call's future, so a call \
         parks the calling thread until its outcome or this client's timeout. \
         The port measures the bound of a sent call and ends the call with the \
         expired outcome when it decides that the call is lost; a runtime that \
         also wakes the waiter then ends a blocking call with no client \
         timeout. `ridl-loopback` expires a call only when it is read and \
         wakes nobody when its clock is advanced, so over it a call that no \
         provider serves returns only at this client's timeout. The timeout is \
         `None` until `with_timeout` or `set_timeout` sets it, and with none a \
         call returns only with its outcome, or with the expired outcome of a \
         port that decides the call is lost and wakes the waiter. Its \
         member methods are inherent; `new` is `ridl_rt::face::Bind`'s, \
         `with_timeout` and `set_timeout` are `ridl_rt::face::Timeout`'s{events_traits}, \
         all in scope through the parent module's `prelude`."
    );
    quote! {
        #[doc = #doc]
        pub struct Client<P: #(#bounds)+*> {
            inner: super::Client<P>,
            timeout: ::core::option::Option<::std::time::Duration>,
        }

        #inherent

        // The blocking face of a view: `inner` is the async view, and
        // `timeout` the timeout of the outer blocking client. Private, so no
        // doc.
        impl<P: #(#bounds)+*> Client<P> {
            #[allow(dead_code)]
            pub(crate) fn __ridl_view(
                inner: super::Client<P>,
                timeout: ::core::option::Option<::std::time::Duration>,
            ) -> Self {
                Client { inner, timeout }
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
                Client {
                    inner: <super::Client<P> as ::ridl_rt::face::Bind>::new(port),
                    timeout: None,
                }
            }
        }

        impl<P: #(#bounds)+*> ::ridl_rt::face::Face for Client<P>
        where
            #encoding
        {
            type Interface = super::super::#iface;
        }

        impl<P: #(#bounds)+*> ::ridl_rt::face::ConsumerFace for Client<P>
        where
            #encoding
        {
        }

        impl<P: #(#bounds)+*> ::ridl_rt::face::Timeout for Client<P>
        where
            #encoding
        {
            /// Sets the timeout every waiting method of this client is
            /// bounded by, and returns the client. A timeout shorter than a
            /// member's `max` is accepted, and ends the call first; a longer
            /// one ends an unserved call at `max` only on a runtime that
            /// expires the call at its deadline and wakes it.
            fn with_timeout(mut self, timeout: ::std::time::Duration) -> Self {
                self.timeout = Some(timeout);
                self
            }

            /// Sets or clears the timeout every waiting method of this
            /// client is bounded by.
            fn set_timeout(&mut self, timeout: ::core::option::Option<::std::time::Duration>) {
                self.timeout = timeout;
            }
        }

        #events_impl
    }
}

/// The accessor of one nested member on the blocking `Client`: the async
/// client's view, as the nested module's blocking `Client` with this
/// client's timeout when the nested interface has an event or a call that is
/// not a stream member and has no upload, which are what a blocking client
/// waits on, and as the async view when it has signals and streamed calls
/// only, which no blocking client waits on.
fn accessor(member: &Nested) -> TokenStream {
    let method = &member.method;
    let module = member.module_path(2);
    let borrowed = quote! { ::ridl_rt::port::Borrowed<'_, P> };
    let blocking = member.event || member.wait_call;
    let view = if blocking {
        quote! { #module::blocking::Client<#borrowed> }
    } else {
        quote! { #module::Client<#borrowed> }
    };
    let wrap = |inner: TokenStream| {
        if blocking {
            quote! { #module::blocking::Client::__ridl_view(#inner, self.timeout) }
        } else {
            inner
        }
    };
    let kind = if blocking {
        "the nested interface's blocking client, with this client's timeout"
    } else {
        "the nested interface's client"
    };
    match member.count {
        Some(_) => {
            let count_const = member.count_const();
            let doc = format!(
                "Returns a view of instance `index` of nested member `{}`, as \
                 `super::Client::{method}` does, or `None` when `index` is \
                 `super::Client::{count_const}` or more. The view is {kind}.",
                member.declared
            );
            let doc = member.doc.render(Some(&doc), &[]);
            // The async view is returned as it is: mapping it to itself is
            // what clippy reports as `map_identity`.
            let body = if blocking {
                let view_value = wrap(quote! { view });
                quote! { super::Client::#method(&self.inner, index).map(|view| #view_value) }
            } else {
                quote! { super::Client::#method(&self.inner, index) }
            };
            quote! {
                #doc
                pub fn #method(
                    &self,
                    index: ::core::primitive::usize,
                ) -> ::core::option::Option<#view> {
                    #body
                }
            }
        }
        None => {
            let doc = format!(
                "Returns a view of nested member `{}`, as \
                 `super::Client::{method}` does. The view is {kind}.",
                member.declared
            );
            let doc = member.doc.render(Some(&doc), &[]);
            let view_value = wrap(quote! { super::Client::#method(&self.inner) });
            quote! {
                #doc
                pub fn #method(&self) -> #view {
                    #view_value
                }
            }
        }
    }
}

/// One blocking call: the async call's future, waited on until it resolves
/// or the client's timeout passes. At the timeout the future is asked
/// whether the call was sent, and the client itself answers (note F-11):
/// unsent is `SendError::Busy`, sent is the expired outcome for the call's
/// kind, because its timeout ended the wait and the port did not. Dropping
/// the future then forgets a sent call.
///
/// The parameter keeps the ridl name, as `Client`'s does, and the locals are
/// `__deadline` and `__call`, which no ridl identifier can be. The deadline
/// comes from the module-level `__deadline_after` rather than from a method
/// of `blocking::Client`, because a method with a name of the emitter's own
/// would collide with a member of that name: `face_compile.rs` declares a
/// command `deadline`. The function carries the `__` prefix for the same
/// reason: a parameter named `deadlineAfter` is bound as the local
/// `deadline_after` in the method body, which would shadow a function of
/// that name (rustc E0618); `face_compile.rs` declares that parameter too.
fn call_method(call: &Call, kind: &str, output: TokenStream, expired: &str) -> TokenStream {
    let member = &call.member;
    let method = &member.method;
    let arg = &call.arg;
    let path = ty(call.arg_type);
    let doc = format!(
        "Sends {kind} `{}` and waits for its outcome, as `block_on` over \
         `Client::{method}`. At this client's timeout a call that was never \
         sent, because no slot was free, is `ClientError::Send(SendError::Busy)`, \
         and one that was sent is `Transport::{expired}`, which this client \
         answers because its timeout ended the wait; the port may expire the \
         call earlier, at the member's bound. Either way nothing is left \
         waiting at the port.",
        member.declared,
    );
    let doc = call_doc(call, &doc);
    let deprecated = deprecated_attr(member.deprecated);
    let allow = allow_deprecated(std::iter::once(member));
    let expired = ident(expired);
    let expired = quote! { ::ridl_rt::error::Transport::#expired };
    quote! {
        #doc
        #deprecated
        #allow
        pub fn #method(
            &mut self,
            #arg: #path,
        ) -> ::core::result::Result<#output, ::ridl_rt::error::ClientError> {
            let __deadline = __deadline_after(self.timeout);
            let mut __call = super::Client::#method(&mut self.inner, #arg);
            match ::ridl_rt::task::block_on(&mut __call, __deadline) {
                Some(outcome) => outcome,
                None if __call.sent() => Err(::ridl_rt::error::ClientError::Call(
                    ::ridl_rt::error::CallError::Transport(#expired),
                )),
                None => Err(::ridl_rt::error::ClientError::Send(
                    ::ridl_rt::port::SendError::Busy,
                )),
            }
        }
    }
}

/// `blocking::serve`: `block_on` over `serve`'s future, which never resolves
/// to `Ok`, so `Ok(())` here means the timeout passed (note F-11). The handler
/// repeats `serve`'s bound on `StreamHandler` when the interface declares a
/// stream member or has a nested member whose interface does, which `serve`
/// drives.
fn serve(iface: &Ident, subject: &str, encoding: &TokenStream, streams: bool) -> TokenStream {
    let stream_bound = streams.then(|| quote! { + ::ridl_rt::port::StreamHandler });
    let doc = format!(
        "Serves {subject}'s commands and queries with `p`, over \
         the handler port `h`, on the calling thread, until the handler port \
         fails or `timeout` passes: it is `block_on` over `serve`. A failure \
         is returned as `serve`'s future resolves to it; the timeout is \
         `Ok(())`, so a loop that also does other work can call this \
         repeatedly. With `None` it returns only on a failure. `h` is dropped \
         when this returns.\n\n{panics}",
        panics = catalog_panics_doc(iface, "h", "the comparison is made once, by `super::serve`"),
    );
    quote! {
        #[doc = #doc]
        #[track_caller]
        pub fn serve<H, P>(
            h: H,
            p: &mut P,
            timeout: ::core::option::Option<::std::time::Duration>,
        ) -> ::core::result::Result<(), ::ridl_rt::error::ProviderError>
        where
            H: ::ridl_rt::port::Encoded
                + ::ridl_rt::port::Handler
                + ::ridl_rt::port::Wakeable
                #stream_bound,
            P: super::Provider,
            #encoding
        {
            let __deadline = __deadline_after(timeout);
            let mut __serve = super::serve(h, p);
            match ::ridl_rt::task::block_on(&mut __serve, __deadline) {
                Some(Ok(never)) => match never {},
                Some(Err(error)) => Err(error),
                None => Ok(()),
            }
        }
    }
}

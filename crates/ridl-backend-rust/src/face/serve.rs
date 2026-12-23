//! `serve`: the emitter of the `serve` function and of its future, `Serve`.
//! The face as a whole is described in the documentation of the parent
//! module, `face.rs`.

use super::{
    Call, Nested, catalog_panics_doc, encode_failure_arms, encoding_bounds, ident,
    interface_number, nested_bounds, ty,
};
use proc_macro2::{Delimiter, Group, Ident, Literal, TokenStream, TokenTree};
use quote::quote;

/// The most claims one poll of the generated `Serve` takes
/// (driftsys/ridl#568). It is emitted as the value of the interface module's
/// private `SERVE_BUDGET` and is the number the emitted documentation states.
const SERVE_BUDGET: usize = 32;

/// `serve` and its future (the async face design, note F-7): the handler
/// port's catalog is checked (ADR-0023 decision 8), then the served set is
/// registered when the function is called; each poll registers
/// `Interest::Claim`, then settles claims through `dispatch`, at most
/// `SERVE_BUDGET` of them (driftsys/ridl#568), and wakes its own waker when it
/// stopped at that bound; the handler port's failure is the value the future
/// resolves to, and the future never resolves to `Ok`.
///
/// For each instance of a member of `nested` whose interface has a command or
/// a query, the served set also holds the instance's number with the nested
/// interface's call ordinals, and each poll registers `Interest::Claim` for
/// that number too; the interface's own number is served and waited on only
/// when it has a call of its own.
#[allow(clippy::too_many_arguments)]
pub(super) fn serve(
    iface: &Ident,
    iface_name: &str,
    subject: &str,
    payloads: &[&str],
    commands: &[Call],
    queries: &[Call],
    streams: &[Call],
    nested: &[Nested],
) -> TokenStream {
    let own = !commands.is_empty() || !queries.is_empty() || !streams.is_empty();
    let callable: Vec<&Nested> = nested.iter().filter(|member| member.call).collect();
    let ordinals = commands
        .iter()
        .chain(queries)
        .chain(streams)
        .map(|call| &call.member.ordinal);
    let all_streams: Vec<&Call> = streams
        .iter()
        .chain(commands.iter().filter(|call| call.upload()))
        .chain(queries.iter().filter(|call| call.upload()))
        .collect();
    let streams = all_streams.as_slice();
    // The nested members whose interface has a stream member or an upload:
    // `Streams` holds the `Streams` of each of their instances, so that the
    // same member of two instances runs at the same time.
    let nested_streams: Vec<&Nested> = nested.iter().filter(|member| member.stream).collect();
    let any_streams = !streams.is_empty() || !nested_streams.is_empty();
    let number = interface_number(iface);
    let budget = Literal::usize_unsuffixed(SERVE_BUDGET);
    // The handler is bound on `StreamHandler` only when the interface
    // declares a stream member or has a nested member whose interface does,
    // so an interface without one is served over a runtime without the stream
    // extension.
    let stream_bound = any_streams.then(|| quote! { + ::ridl_rt::port::StreamHandler });
    let bounds = quote! {
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler + ::ridl_rt::port::Wakeable
            #stream_bound,
        P: Provider
    };
    // The handler port states the encoding of the claim bytes this future
    // reads and of the reply bytes it writes.
    let port = ident("H");
    let mut encoding = encoding_bounds(&port, iface, payloads);
    let mut payload_bound = encoding.clone();
    // The `Streams` of an instance of a nested member is named through the
    // nested interface's `__RidlFace`, so the items that name it state that
    // bound.
    let nested_stream_bounds =
        nested_bounds(nested_streams.iter().copied(), &quote! { H::Encoding }, 1);
    payload_bound.extend(nested_stream_bounds.clone());
    encoding.extend(nested_bounds(
        callable.iter().copied(),
        &quote! { H::Encoding },
        1,
    ));
    // The served set and the claim interests: the interface's own number
    // alone when no nested member has a call, and otherwise its own number
    // when it has a call of its own, then each instance's number.
    let (register, wake) = if callable.is_empty() {
        (
            quote! {
                match h.serve(#number, &[#(#ordinals),*]) {
                    Ok(()) => ServeState::Serving,
                    Err(error) => ServeState::Refused(error),
                }
            },
            quote! {
                this.handler.wake_on(
                    ::ridl_rt::port::Interest::Claim(#number),
                    cx.waker(),
                );
            },
        )
    } else {
        let instances = quote! { <super::#iface as ::ridl_rt::contract::Interface>::NESTED };
        let mut served: Vec<TokenStream> = Vec::new();
        let mut waits: Vec<TokenStream> = Vec::new();
        if own {
            served.push(quote! { h.serve(#number, &[#(#ordinals),*]) });
            waits.push(quote! {
                this.handler.wake_on(::ridl_rt::port::Interest::Claim(#number), cx.waker());
            });
        }
        for member in &callable {
            let ordinals = member.call_ordinals.iter().map(|ordinal| {
                let value = Literal::u32_suffixed(*ordinal);
                quote! { ::ridl_rt::contract::Ordinal(#value) }
            });
            let ordinals = quote! { &[#(#ordinals),*] };
            for row in &member.rows {
                let row = Literal::usize_unsuffixed(*row);
                served.push(quote! { h.serve(#instances[#row].number, #ordinals) });
                waits.push(quote! {
                    this.handler.wake_on(
                        ::ridl_rt::port::Interest::Claim(#instances[#row].number),
                        cx.waker(),
                    );
                });
            }
        }
        let first = served.remove(0);
        let rest = served.iter().map(|call| quote! { .and_then(|()| #call) });
        (
            quote! {
                match #first #(#rest)* {
                    Ok(()) => ServeState::Serving,
                    Err(error) => ServeState::Refused(error),
                }
            },
            quote! { #(#waits)* },
        )
    };
    // The future's claim-buffer field projects through `Sizes`, so the struct
    // itself carries that one predicate; the payload predicates sit on the
    // impls, which are what encodes and decodes. The element buffers of the
    // stream slots project through each element's `Payload`, so the struct
    // carries those predicates as well.
    let mut elements: Vec<&str> = streams
        .iter()
        .filter(|call| !call.raw_stream())
        .map(|call| {
            call.input
                .unwrap_or_else(|| call.reply_type.unwrap_or(call.arg_type))
        })
        .collect();
    for call in streams.iter().filter(|call| call.duplex()) {
        let reply = call.reply_type.unwrap();
        if !elements.contains(&reply) {
            elements.push(reply);
        }
    }
    let mut buffer_bound = encoding_bounds(&port, iface, &elements);
    buffer_bound.extend(nested_stream_bounds);
    let stream_items = stream_items(streams, &nested_streams);
    let streams_field = any_streams.then(|| quote! { streams: Streams<H, P>, });
    let streams_init = any_streams.then(|| quote! { streams: Streams::new(), });
    let new_slots = streams.iter().map(|call| &call.member.method);
    let streams_arg = any_streams.then(|| quote! { &mut this.streams, });
    // `Streams::drive` drives each stream slot before the claims are taken,
    // so that a stream is not held back while callers keep sending. A driven
    // stream that may have more to send now, and a stream `dispatch` has just
    // started, which no poll of its source has registered a waker for, make
    // the future wake itself, as a poll that stopped at the bound does.
    // Each slot is a statement that reads `again`, `h`, `p`, `cx` and
    // `budget`.
    let query_upload = streams.iter().any(|call| call.query_upload());
    let provider_param = if query_upload || !nested_streams.is_empty() {
        quote! { p }
    } else {
        quote! { _p }
    };
    // The budget is spent by the interface's own slots only: an instance of a
    // nested member is driven under a budget of its own.
    let budget_param = if streams.is_empty() {
        quote! { _budget }
    } else {
        quote! { budget }
    };
    let drive = streams.iter().map(|call| {
        let method = &call.member.method;
        let source = ident(call.member.camel);
        if call.upload() {
            let driver = quote::format_ident!("drive_input_{}", method);
            if call.query_upload() {
                return quote! {again |= #driver::<H,P>(h,&mut *p,&mut self.#method,cx,budget);};
            }
            return quote! { again |= #driver::<H,P>(h,&mut self.#method,cx,budget); };
        }
        // Reply-only slots check once before any source poll or held push.
        // Upload drivers check their claim once for both directions of duplex.
        let forget = quote! {
            if let Some(stream) = self.#method.as_ref() {
                let claim = stream.claim;
                h.wake_on_claim_forget(claim, cx.waker());
                if h.claim_forget(claim) != ::ridl_rt::port::ClaimForget::NotForgotten {
                    stop_stream(
                        h,
                        claim,
                        ::ridl_rt::port::PushError::Failed(
                            ::ridl_rt::error::CallError::Transport(
                                ::ridl_rt::error::Transport::Interrupted,
                            ),
                        ),
                    );
                    self.#method = None;
                }
            }
        };
        if call.raw_stream() {
            let limit = Literal::usize_unsuffixed(call.limit);
            let text = call.stream_form == Some(ridl_ir::codegen::v1::StreamForm::Text);
            return quote! {
                #forget
                again |= drive_bytes::<H, P::#source, #limit, #text>(
                    h, &mut self.#method, cx, budget,
                );
            };
        }
        let element = ty(call.reply_type.unwrap_or(call.arg_type));
        quote! {
            #forget
            again |= drive_stream::<H, #element, P::#source>(
                h,
                &mut self.#method,
                cx,
                budget,
            );
        }
    });
    let drive_call = any_streams.then(|| {
        quote! {
            let again = this.streams.drive(
                &mut this.handler,
                &mut *this.provider,
                cx,
                &mut budget,
            );
        }
    });
    let wake_condition = if !any_streams {
        quote! { budget == 0 }
    } else {
        quote! {
            this.streams.take_started() || budget == 0 || again
        }
    };

    // A `Drop` impl must repeat its type's bounds exactly, so it carries the
    // struct's `where` clause and no other. Dropping the future while a
    // stream runs, as `blocking::serve` does when its timeout passes, stops
    // each running stream with `Transport::Interrupted`, so that its claim is
    // settled and the caller reads the interruption, and drops its source
    // with the slot. `Streams::stop` does that, and its impl carries the same
    // `where` clause. The result of `abort_claim` is not read: a claim the
    // port no longer holds leaves nothing to settle.
    let serve_drop = any_streams.then(|| {
        quote! {
            impl<#bounds> ::core::ops::Drop for Serve<'_, H, P>
            where
                #buffer_bound
            {
                fn drop(&mut self) {
                    self.streams.stop(&mut self.handler);
                }
            }
        }
    });
    let stop_slots = streams.iter().map(|call| {
        let method = &call.member.method;
        let stream_no = if call.upload() {
            quote! { ::ridl_rt::contract::StreamNo(1) }
        } else {
            quote! { ::ridl_rt::port::REPLY_STREAM }
        };
        let binding=if call.upload() && !call.duplex(){quote! {mut stream}}else{quote! {stream}};
        let notify=if call.query_upload(){
            if call.duplex(){quote! {let _=h.abort_claim(stream.claim,::ridl_rt::port::REPLY_STREAM,::ridl_rt::error::CallError::Transport(::ridl_rt::error::Transport::Interrupted));}}
            else {let consumer=if call.raw_stream(){quote! {::ridl_rt::face::ByteConsumer}}else{quote! {::ridl_rt::face::Consumer}};quote! {#consumer::failed(&mut stream.consumer,::ridl_rt::error::CallError::Transport(::ridl_rt::error::Transport::Interrupted));let _=h.settle(stream.claim,Err(::ridl_rt::error::CallError::Transport(::ridl_rt::error::Transport::Interrupted)));}}
        }else if call.upload(){let consumer=if call.raw_stream(){quote! {::ridl_rt::face::ByteConsumer}}else{quote! {::ridl_rt::face::Consumer}};quote! {#consumer::failed(&mut stream.consumer,::ridl_rt::error::CallError::Transport(::ridl_rt::error::Transport::Interrupted));}}else{TokenStream::new()};
        quote! {
            if let Some(#binding) = self.#method.take() {
                let _ = h.abort_claim(
                    stream.claim,
                    #stream_no,
                    ::ridl_rt::error::CallError::Transport(
                        ::ridl_rt::error::Transport::Interrupted,
                    ),
                );
                #notify
            }
        }
    });
    // The steps `serve` takes on the slots, as methods of `Streams`, so that
    // each runs under the handler and the provider the caller passes and
    // checks no interface number: `new` makes empty slots; `drive` drives
    // every slot (forget check and driver) and answers whether the future
    // must wake itself; `take_started` reads and clears the flag that
    // `claim` sets when it starts a stream; `stop` interrupts every running
    // stream. For each instance of a nested member whose interface has a
    // stream, the same step also runs on the instance's own `Streams`, which
    // the nested interface's `__RidlFace` names; `drive` passes it the
    // provider the member's accessor returns. `new`, `take_started` and `stop`
    // carry the bounds of `Serve`'s `Drop`, the nested ones included. `drive`
    // carries the payload bounds of the `Future` impl and the nested bounds of
    // the members that stream, and not those of the members that only have a
    // call.
    let nested_face = |member: &Nested| {
        let ty = member.type_path(1);
        let module = member.module_path(1);
        quote! { <#ty as #module::__ridl_face::__RidlFace<H::Encoding>> }
    };
    let nested_new = nested_streams.iter().map(|member| {
        let field = &member.method;
        let face = nested_face(member);
        let assoc = ident(member.camel);
        match member.count {
            Some(_) => quote! {
                #field: ::core::array::from_fn(|_| #face::streams_new::<H, P::#assoc>()),
            },
            None => quote! { #field: #face::streams_new::<H, P::#assoc>(), },
        }
    });
    let nested_started = nested_streams.iter().map(|member| {
        let field = &member.method;
        let face = nested_face(member);
        let assoc = ident(member.camel);
        match member.count {
            Some(_) => quote! {
                for streams in &mut self.#field {
                    started |= #face::streams_take_started::<H, P::#assoc>(streams);
                }
            },
            None => quote! {
                started |= #face::streams_take_started::<H, P::#assoc>(&mut self.#field);
            },
        }
    });
    let nested_stop = nested_streams.iter().map(|member| {
        let field = &member.method;
        let face = nested_face(member);
        let assoc = ident(member.camel);
        match member.count {
            Some(_) => quote! {
                for streams in &mut self.#field {
                    #face::streams_stop::<H, P::#assoc>(streams, h);
                }
            },
            None => quote! { #face::streams_stop::<H, P::#assoc>(&mut self.#field, h); },
        }
    });
    // Each instance is driven under a budget of its own, so that the streams
    // of the instances before it cannot spend the budget of the poll: the
    // number of instances is static, so the poll stays bounded, and the claims
    // keep the budget of the poll, which only the interface's own slots share.
    // An instance that has more to send, or that spent its budget, makes the
    // future wake itself.
    let nested_drive = nested_streams.iter().map(|member| {
        let field = &member.method;
        let method = &member.method;
        let face = nested_face(member);
        let assoc = ident(member.camel);
        match member.count {
            Some(_) => quote! {
                for (index, streams) in self.#field.iter_mut().enumerate() {
                    let mut instance_budget = SERVE_BUDGET;
                    again |= #face::streams_drive::<H, P::#assoc>(
                        streams,
                        h,
                        <P as Provider>::#method(&mut *p, index),
                        cx,
                        &mut instance_budget,
                    );
                }
            },
            None => quote! {
                let mut instance_budget = SERVE_BUDGET;
                again |= #face::streams_drive::<H, P::#assoc>(
                    &mut self.#field,
                    h,
                    <P as Provider>::#method(&mut *p),
                    cx,
                    &mut instance_budget,
                );
            },
        }
    });
    let take_started = if nested_streams.is_empty() {
        quote! { ::core::mem::take(&mut self.__started) }
    } else {
        quote! {
            let mut started = ::core::mem::take(&mut self.__started);
            #(#nested_started)*
            started
        }
    };
    let streams_impl = any_streams.then(|| {
        quote! {
            impl<#bounds> Streams<H, P>
            where
                #buffer_bound
            {
                pub(crate) fn new() -> Self {
                    Streams {
                        __started: false,
                        __port: ::core::marker::PhantomData,
                        #(#new_slots: None,)*
                        #(#nested_new)*
                    }
                }

                pub(crate) fn take_started(&mut self) -> bool {
                    #take_started
                }

                pub(crate) fn stop(&mut self, h: &mut H) {
                    #(#stop_slots)*
                    #(#nested_stop)*
                }
            }

            impl<#bounds> Streams<H, P>
            where
                #payload_bound
            {
                pub(crate) fn drive(
                    &mut self,
                    h: &mut H,
                    #provider_param: &mut P,
                    cx: &mut ::core::task::Context<'_>,
                    #budget_param: &mut usize,
                ) -> bool {
                    let mut again = false;
                    #(#drive)*
                    #(#nested_drive)*
                    again
                }
            }
        }
    });

    let serve_doc = format!(
        "Serves {subject}'s commands and queries with `p`, over \
         the handler port `h`, and returns the future that does the serving. \
         `Handler::serve` is called with the interface's command and query \
         ordinals when this function runs; a refusal is a future that is ready \
         with `ProviderError::Serve`. Each poll of the future registers its \
         interest in the interface's claims, then takes and settles the claims \
         the handler has, at most {SERVE_BUDGET} in one poll, so that one poll \
         does not hold a single-threaded executor while callers keep sending. \
         A poll that took {SERVE_BUDGET} claims wakes the future's waker and \
         is `Pending`, so the executor polls it again after other tasks have \
         run; a poll that found no claim left before {SERVE_BUDGET} is \
         `Pending` without waking it. Under `ridl_rt::task::noop_waker` that \
         wake is discarded, so a frame loop that polls the future once per \
         frame settles at most {SERVE_BUDGET} claims per frame; a frame loop \
         that polls with `ridl_rt::task::flag_waker` polls again while its \
         flag was set, up to the loop's own limit of polls per frame. The \
         future resolves only when the handler port fails, to `ProviderError::Claim`; every \
         claim settled before the failure stays settled. `h` is held by value \
         and `p` by `&mut` until the future is dropped.\n\n{panics}",
        panics = catalog_panics_doc(
            iface,
            "h",
            "the comparison is made once, before `Handler::serve` is called",
        ),
    );
    // A poll with a running stream is not `Pending` without waking in every
    // case, and the sentence above is true only while no stream runs.
    let serve_doc = if nested_streams.is_empty() {
        serve_doc
    } else {
        let said = format!(
            "a poll that found no claim left before {SERVE_BUDGET} is \
             `Pending` without waking it."
        );
        assert!(serve_doc.contains(&said));
        serve_doc.replace(
            &said,
            &format!(
                "a poll that found no claim left before {SERVE_BUDGET} is \
                 `Pending`, and wakes the future only when a stream it drives \
                 may have more to send or was started by that poll."
            ),
        )
    };
    let serve_doc = if callable.is_empty() {
        serve_doc
    } else {
        let names: Vec<String> = callable
            .iter()
            .map(|member| format!("`{}`", member.declared))
            .collect();
        let own = if own {
            ""
        } else {
            " The interface has no call of its own, so its own number is not \
             served."
        };
        format!(
            "{serve_doc}\n\n# Nested members\n\n`Handler::serve` is also called \
             under the number of each instance of nested member {}, with the \
             nested interface's command and query ordinals, and each poll \
             registers its interest in the claims of each of those numbers. A \
             claim under an instance's number is served by the provider that \
             the member's accessor on `Provider` returns for that instance, as \
             the nested interface's own `serve` would serve it. A refusal of \
             any of those calls is a future that is ready with \
             `ProviderError::Serve`: the calls stop at the first refusal, and \
             the numbers served before it stay registered with the handler, \
             because `Handler` has no call that withdraws a number.{own}{streams}",
            names.join(", "),
            streams = if nested_streams.is_empty() {
                String::new()
            } else {
                format!(
                    " Each instance of a nested member whose interface has a stream \
                 member or an upload runs its own streams: the same member of \
                 two instances runs at the same time, and a second call of a \
                 member of one instance that still runs is settled \
                 `Transport::Busy`. Each poll first drives the streams of the \
                 interface's own members, then those of each instance in the \
                 member's order, then takes claims. The own streams and the \
                 claims share the budget of the poll; each instance is driven \
                 under a budget of {SERVE_BUDGET} of its own, so the streams \
                 of the instances before it cannot starve it or the claims. \
                 Dropping the future interrupts the streams of every \
                 instance."
                )
            },
        )
    };
    let serve_doc = if streams
        .iter()
        .any(|call| !call.upload() && call.raw_stream())
    {
        format!(
            "{serve_doc}\n\n# Streamed replies\n\nEach query with a streamed reply and no upload returns \
             its reply source after the arguments and require clauses pass. Each serve \
             poll first drives running streams, then takes claims, sharing a budget of \
             {SERVE_BUDGET}. A source is polled at most once for each running call and \
             spends one budget unit. A chunk held while the port window is full is \
             retried before another source poll.\n\nA named-element source uses \
             Source::poll_next: each element is encoded and checked in a \
             Payload buffer before transmission. Ready(None) ends it; \
             Ready(Some(Err(Interrupted))) interrupts it. A byte or text source uses \
             ByteSource::poll_read and fills a byte buffer without element \
             encoding: Ready(Ok(0)) ends it and Ready(Err(Interrupted)) interrupts it. \
             A partial buffer is pushed when the source is pending or ends. Text chunks \
             preserve complete code points; invalid text or an incomplete code point at \
             normal end is refused with Contract::InvalidValue and Rule::Utf8, after \
             the valid prefix.\n\nAn end settles the reply claim successfully; an \
             interruption stops it with Transport::Interrupted. PushError::TooLarge \
             stops it with Transport::Interrupted, and PushError::Failed ends the claim \
             with the caller's outcome. The source is dropped when its stream ends or \
             stops. The buffer of a stream is allocated when the stream starts and \
             freed when the source is dropped. One stream runs per member; a concurrent call is settled \
             Transport::Busy. Before driving a source, serve registers for the \
             caller's forget and queries the claim. A reported forget drops the \
             source without polling it and frees the member. On a runtime using \
             the provided defaults, the next failed push detects the forget. Ready \
             progress wakes serve for another poll; a pending source registers its own \
             waker. Dropping serve interrupts every running stream and drops its \
             source."
        )
    } else if !streams.iter().any(|call| !call.upload()) {
        serve_doc
    } else {
        format!(
            "{serve_doc}\n\n# Streamed replies\n\nA query whose reply is a stream \
             is served from the source its `Provider` method returns, once the \
             arguments and the `require` clauses pass. Each poll of the future \
             first drives every stream it holds, then takes claims: a stream \
             whose last element found the window full pushes that element \
             again, after it registered its interest in the stream, and polls \
             its source only once the element was taken; otherwise the source \
             is polled once, which counts as one of the {SERVE_BUDGET} claims \
             of the poll. An element is encoded into the buffer of its running \
             stream and checked against its type before it is pushed; one \
             that fails stops the stream with `Contract::InvalidValue` and is \
             not sent. `Ready(None)` ends the stream, and the claim is settled \
             `Ok`; `Ready(Some(Err(Interrupted)))` stops it with \
             `Transport::Interrupted`; a push above the member's limit \
             (`PushError::TooLarge`) stops it with `Transport::Interrupted`; a \
             push the caller refused or stopped reading (`PushError::Failed`) \
             ends the claim. The source is dropped once its stream ended or \
             stopped. The buffer of a stream is allocated when the stream \
             starts and freed when the source is dropped. The future drives one stream per member at a time: a \
             call of a member whose stream is still running is settled \
             `Transport::Busy`. Before driving a source, the future registers \
             with `wake_on_claim_forget` and queries `claim_forget`. A reported \
             forget drops the source without polling it and frees the member. \
             A runtime using the provided defaults reports no forget; there a \
             pending source keeps the member busy until its next push fails. \
             Dropping the future \
             stops every stream it still drives with `Transport::Interrupted` \
             and drops its source."
        )
    };
    let serve_doc = if streams.iter().any(|call| call.upload()) {
        format!(
            "{serve_doc}\n\n# Parameter streams\n\nCommands and queries with one \
             parameter stream return a Consumer for named elements or a ByteConsumer \
             for bytes and text. Commands acknowledge delivery before driving the \
             consumer. A plain query reply is computed after the upload ends; a \
             duplex query drives the consumer and its named-element reply Source \
             concurrently. Each member has one active slot, allocated when its upload starts and \
             freed when the upload ends or its call stops; the slot of a duplex \
             query, with its upload buffer, is freed when its reply stream ends or \
             the call stops. Checked elements wait \
             for readiness; a held element or byte suffix is offered before another \
             pull. With nothing held, end and failure are delivered immediately, \
             regardless of readiness. Terminal notifications occur once. Dropping \
             serve interrupts unfinished uploads. Before driving an upload, serve \
             queries the caller's forget. A query registers before querying; a \
             command queries first, then registers and queries again only on \
             NotForgotten. A forgotten query or \
             abandoned command drops its consumer without polling it. A command \
             forgotten after its parameter stream ended normally keeps consuming \
             the queued chunks through End. ByteConsumer::poll_write must \
             accept between one byte and the offered length for nonempty input; \
             violating this contract panics."
        )
    } else {
        serve_doc
    };
    let future_doc = format!(
        "The future `serve` returns over {subject}. It holds \
         the handler, the provider, and the claim buffer of \
         `<{iface_name} as Sizes<H::Encoding>>::MAX_BUFFER_SIZE` bytes, in the \
         encoding the handler port carries. It never resolves to `Ok`, and \
         polling it again after it resolved panics."
    );

    // `SERVE_BUDGET` is the most claims one poll of `Serve` takes
    // (driftsys/ridl#568). A future that holds one poll for an unbounded time
    // blocks every other task on a single-threaded executor; the budget bounds
    // one poll and keeps the cost of registering the claim interest, paid once
    // per poll, small beside the claims the poll settles. It, `ServeState` and
    // its variants are internals, so they carry no doc; `serve`'s own doc
    // states the bound for the user.
    //
    // `ServeState` is where `serve` is, as its future's `poll` moves it:
    // `Refused` when `Handler::serve` refused the members, which the first poll
    // reports; `Serving`, where each poll registers the claim interest and
    // settles at most `SERVE_BUDGET` claims; `Done` once the failure was
    // reported.
    quote! {
        const SERVE_BUDGET: usize = #budget;

        #stream_items
        #streams_impl

        #[doc = #serve_doc]
        #[track_caller]
        pub fn serve<H, P>(mut h: H, p: &mut P) -> Serve<'_, H, P>
        where
            #bounds,
            #encoding
        {
            check_catalog(::ridl_rt::port::Attached::catalog(&h));
            let state = #register;
            Serve {
                handler: h,
                provider: p,
                buf: <super::#iface as ::ridl_rt::contract::Sizes<
                    H::Encoding,
                >>::CLAIM_BUFFER,
                state,
                #streams_init
            }
        }

        #[doc = #future_doc]
        #[must_use = "claims are served only while the future is polled"]
        pub struct Serve<'a, #bounds>
        where
            #buffer_bound
        {
            handler: H,
            provider: &'a mut P,
            buf: <super::#iface as ::ridl_rt::contract::Sizes<
                H::Encoding,
            >>::ClaimBuffer,
            state: ServeState,
            #streams_field
        }

        #[derive(Clone, Copy)]
        enum ServeState {
            Refused(::ridl_rt::port::ServeError),
            Serving,
            Done,
        }

        /// `Unpin` whatever `H` is: nothing in the future is pinned, and a
        /// frame loop that stores it in its own state polls it through
        /// `Pin::new`.
        impl<#bounds> ::core::marker::Unpin for Serve<'_, H, P>
        where
            #encoding
        {}

        impl<#bounds> ::core::future::Future for Serve<'_, H, P>
        where
            #encoding
        {
            type Output = ::core::result::Result<
                ::core::convert::Infallible,
                ::ridl_rt::error::ProviderError,
            >;

            fn poll(
                self: ::core::pin::Pin<&mut Self>,
                cx: &mut ::core::task::Context<'_>,
            ) -> ::core::task::Poll<Self::Output> {
                let this = self.get_mut();
                match this.state {
                    ServeState::Done => panic!("`Serve` polled after completion"),
                    ServeState::Refused(error) => {
                        this.state = ServeState::Done;
                        ::core::task::Poll::Ready(Err(::ridl_rt::error::ProviderError::Serve(error)))
                    }
                    ServeState::Serving => {
                        #wake
                        let mut budget = SERVE_BUDGET;
                        #drive_call
                        match dispatch(
                            &mut this.handler,
                            &mut *this.provider,
                            ::core::convert::AsMut::as_mut(&mut this.buf),
                            &mut budget,
                            #streams_arg
                        ) {
                            Ok(_) => {
                                // The poll stopped at the bound, so claims
                                // may still be waiting. A claim that was
                                // already waiting is not a change the
                                // registered interest wakes for (`Wakeable`),
                                // so the future wakes itself to be polled
                                // again.
                                if #wake_condition {
                                    cx.waker().wake_by_ref();
                                }
                                ::core::task::Poll::Pending
                            }
                            Err(error) => {
                                this.state = ServeState::Done;
                                ::core::task::Poll::Ready(Err(
                                    ::ridl_rt::error::ProviderError::Claim(error),
                                ))
                            }
                        }
                    }
                }
            }
        }

        #serve_drop
    }
}

/// The items of an interface with a stream member that `serve` and
/// `dispatch` share: the slots the sources are kept in, `Streams` and
/// `StreamSlot`, with `ElementBuffer`, the alias that names an element's
/// buffer in the handler's encoding and keeps the slot types short enough
/// for clippy's `type_complexity`, and the step that drives one slot, `drive_stream`, with its
/// helper `stop_stream`. Nothing for an interface without one.
///
/// They are internals and carry no doc; what they do:
///
/// `StreamSlot` is one running stream: the claim it answers, the source the
/// provider returned, the element buffer the source's elements are encoded
/// into (`Payload::BUFFER`), and `held`, the range of that buffer an element that found the window full
/// still occupies. The encoded bytes are a subslice of the buffer and not
/// always a prefix (a FlatBuffers builder fills it from its end), so the
/// range is kept and not a length.
///
/// `Streams` holds one optional slot per stream member, named by the
/// member's method. A slot is boxed: the start of a stream allocates it, and
/// its end or the drop of `Serve` frees it, so an idle slot is one pointer in
/// the server object. It also holds `__started`, set by `dispatch` when it starts a
/// stream and taken by the poll of `Serve`, which then wakes itself so that
/// the new source is polled. The flag's name starts with an underscore, which
/// no ridl identifier can, so no member's slot is named like it.
///
/// `drive_stream` drives one slot through one poll of `Serve`, and answers
/// whether the future must wake itself: true when the source gave an
/// element the window took, because the source may have the next one ready
/// and stored no waker, and when the budget was spent before the source was
/// polled. An element the window had no room for is pushed again first,
/// after the interest in the stream was registered, and the source is not
/// polled until it is taken, so an element is never dropped and never asked
/// for twice. Otherwise the source is polled once, which spends one unit of
/// the budget: `Pending` leaves the source's own registration of the waker to
/// wake the future, `Ready(None)` ends the stream with `end_claim`,
/// `Ready(Some(Err(Interrupted)))` stops it with `abort_claim` and
/// `Transport::Interrupted`, and an element is encoded, checked as the
/// receiver will check it (ridl §10.2), and pushed. An element that fails its
/// check stops the stream with `abort_claim` and the outcome the receiver
/// would give it, and is not pushed (ridl §12.4).
///
/// `stop_stream` answers a push the port refused: `PushError::Failed` means
/// the caller refused the stream or stopped reading it, and `end_claim`
/// settles the claim with that outcome, so that the claim, and the caller's
/// call slot, are not held; `PushError::TooLarge` means the element is above
/// the member's limit, and the stream is stopped with
/// `Transport::Interrupted`, which the caller reads as an interruption; any
/// other refusal
/// leaves nothing to settle. Either way the caller drops the slot, and the
/// source with it.
fn stream_items(streams: &[&Call], nested_streams: &[&Nested]) -> TokenStream {
    if streams.is_empty() && nested_streams.is_empty() {
        return TokenStream::new();
    }
    let port = ident("H");
    let mut elements: Vec<&str> = streams
        .iter()
        .filter(|call| !call.raw_stream())
        .map(|call| {
            call.input
                .unwrap_or_else(|| call.reply_type.unwrap_or(call.arg_type))
        })
        .collect();
    for call in streams.iter().filter(|call| call.duplex()) {
        let reply = call.reply_type.unwrap();
        if !elements.contains(&reply) {
            elements.push(reply);
        }
    }
    let element_bounds = elements.iter().map(|name| {
        let path = ty(name);
        quote! { #path: ::ridl_rt::payload::Payload<#port::Encoding>, }
    });
    let slots = streams.iter().map(|call| {
        let method = &call.member.method;
        let source = ident(call.member.camel);
        if call.upload() { let slot=super::upload::slot_type(call); return quote! { pub(super) #method: #slot, }; }
        if call.raw_stream() {
            let limit = Literal::usize_unsuffixed(call.limit);
            quote! { pub(super) #method: __RidlSlot<ByteStreamSlot<P::#source, #limit>>, }
        } else {
            let path = ty(call.reply_type.unwrap_or(call.arg_type));
            quote! { pub(super) #method: __RidlSlot<StreamSlot<P::#source, ElementBuffer<H, #path>>>, }
        }
    });
    let failures = encode_failure_arms("a stream element", "its buffer");
    let input_calls: Vec<&Call> = streams
        .iter()
        .copied()
        .filter(|call| call.upload())
        .collect();
    let input_items = super::upload::slot_items(&input_calls);
    let has_reply_elements = streams
        .iter()
        .any(|call| (call.duplex() || !call.upload()) && (!call.raw_stream() || call.duplex()));
    let element_types = has_reply_elements.then(|| {
        quote! {
            type ElementBuffer<H, T> = <T as ::ridl_rt::payload::Payload<
                <H as ::ridl_rt::port::Encoded>::Encoding,
            >>::Buffer;

            struct StreamSlot<S, B> {
                claim: ::ridl_rt::port::ClaimId,
                source: S,
                buffer: B,
                held: ::core::option::Option<(usize, usize)>,
            }

        }
    });
    let element_driver = has_reply_elements.then(|| quote! {
        fn drive_stream<H, T, S>(
            h: &mut H,
            slot: &mut __RidlSlot<StreamSlot<S, ElementBuffer<H, T>>>,
            cx: &mut ::core::task::Context<'_>,
            budget: &mut usize,
        ) -> bool
        where
            H: ::ridl_rt::port::Encoded
                + ::ridl_rt::port::StreamHandler
                + ::ridl_rt::port::Wakeable,
            T: ::ridl_rt::payload::Payload<H::Encoding>,
            S: ::ridl_rt::face::Source<Item = T>,
        {
            let Some(stream) = slot.as_mut() else {
                return false;
            };
            let claim = stream.claim;
            let interest = ::ridl_rt::port::Interest::ClaimStream(
                claim,
                ::ridl_rt::port::REPLY_STREAM,
            );
            if let Some((start, end)) = stream.held {
                h.wake_on(interest, cx.waker());
                let bytes = &::core::convert::AsRef::<[u8]>::as_ref(&stream.buffer)[start..end];
                match h.push_claim(claim, ::ridl_rt::port::REPLY_STREAM, bytes) {
                    Ok(taken) if taken == bytes.len() => stream.held = None,
                    Ok(_) => return false,
                    Err(error) => {
                        stop_stream(h, claim, error);
                        *slot = None;
                        return false;
                    }
                }
            }
            if *budget == 0 {
                return true;
            }
            *budget -= 1;
            let element = match stream.source.poll_next(cx) {
                ::core::task::Poll::Pending => return false,
                ::core::task::Poll::Ready(None) => {
                    let _ = h.end_claim(claim, ::ridl_rt::port::REPLY_STREAM);
                    *slot = None;
                    return false;
                }
                ::core::task::Poll::Ready(Some(Err(::ridl_rt::face::Interrupted))) => {
                    let _ = h.abort_claim(
                        claim,
                        ::ridl_rt::port::REPLY_STREAM,
                        ::ridl_rt::error::CallError::Transport(
                            ::ridl_rt::error::Transport::Interrupted,
                        ),
                    );
                    *slot = None;
                    return false;
                }
                ::core::task::Poll::Ready(Some(Ok(element))) => element,
            };
            let buf: &mut [u8] = ::core::convert::AsMut::as_mut(&mut stream.buffer);
            let base = buf.as_ptr() as usize;
            let checked = match ::ridl_rt::payload::Ref::<T, H::Encoding>::encode(&element, buf) {
                Ok(encoded) => {
                    let bytes = encoded.bytes();
                    match ::ridl_rt::payload::Ref::<T, H::Encoding>::verify(bytes) {
                        Ok(_) => {
                            let start = bytes.as_ptr() as usize - base;
                            Ok((start, start + bytes.len()))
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
                Err(::ridl_rt::payload::EncodeError::Contract(violation)) => {
                    Err(::ridl_rt::error::CallError::Contract(
                        ::ridl_rt::error::Contract::InvalidValue(violation),
                    ))
                }
                #failures
            };
            let (start, end) = match checked {
                Ok(range) => range,
                Err(error) => {
                    let _ = h.abort_claim(claim, ::ridl_rt::port::REPLY_STREAM, error);
                    *slot = None;
                    return false;
                }
            };
            h.wake_on(interest, cx.waker());
            let bytes = &::core::convert::AsRef::<[u8]>::as_ref(&stream.buffer)[start..end];
            match h.push_claim(claim, ::ridl_rt::port::REPLY_STREAM, bytes) {
                Ok(taken) if taken == bytes.len() => true,
                Ok(_) => {
                    stream.held = Some((start, end));
                    false
                }
                Err(error) => {
                    stop_stream(h, claim, error);
                    *slot = None;
                    false
                }
            }
        }

    });
    let byte_items = streams
        .iter()
        .any(|call| !call.upload() && call.raw_stream())
        .then(byte_stream_items);
    let stop = streams
        .iter()
        .any(|call| !call.upload() || call.duplex())
        .then(|| {
            quote! {
                fn stop_stream<H: ::ridl_rt::port::StreamHandler>(
                    h: &mut H,
                    claim: ::ridl_rt::port::ClaimId,
                    error: ::ridl_rt::port::PushError,
                ) {
                    match error {
                        ::ridl_rt::port::PushError::Failed(_) => {
                            let _ = h.end_claim(claim, ::ridl_rt::port::REPLY_STREAM);
                        }
                        ::ridl_rt::port::PushError::TooLarge { .. } => {
                            let _ = h.abort_claim(
                                claim,
                                ::ridl_rt::port::REPLY_STREAM,
                                ::ridl_rt::error::CallError::Transport(
                                    ::ridl_rt::error::Transport::Interrupted,
                                ),
                            );
                        }
                        _ => {}
                    }
                }
            }
        });
    // An instance of a nested member keeps its `Streams` in a field of the
    // member's name: an array of one for each instance of the indexed form.
    // The type is the nested interface's, named through its `__RidlFace`,
    // which states the bounds of its payload types once; the handler is
    // bound as that trait asks.
    let nested_fields = nested_streams.iter().map(|member| {
        let field = &member.method;
        let ty = member.type_path(1);
        let module = member.module_path(1);
        let assoc = ident(member.camel);
        let one = quote! {
            <#ty as #module::__ridl_face::__RidlFace<H::Encoding>>::Streams<H, P::#assoc>
        };
        match member.count {
            Some(count) => {
                let count = Literal::usize_unsuffixed(count);
                quote! { pub(super) #field: [#one; #count], }
            }
            None => quote! { pub(super) #field: #one, },
        }
    });
    let nested_handler = (!nested_streams.is_empty()).then(|| {
        quote! {
            H: ::ridl_rt::port::Handler
                + ::ridl_rt::port::Wakeable
                + ::ridl_rt::port::StreamHandler,
        }
    });
    let nested_bound = nested_bounds(nested_streams.iter().copied(), &quote! { H::Encoding }, 1);
    // `Streams` is `pub` in a `pub(crate)` module, because the associated type
    // of the interface's `__RidlFace` names it, and an associated type cannot
    // name a type that is private to the module. The items it names, written
    // beside the face module's own, are reached through `super::`, so each
    // path that starts with `super::` is one level deeper in the module.
    let streams_struct = deepen(quote! {
        pub struct Streams<H, P>
        where
            H: ::ridl_rt::port::Encoded,
            #nested_handler
            P: Provider,
            #(#element_bounds)*
            #nested_bound
        {
            pub(super) __started: bool,
            pub(super) __port: ::core::marker::PhantomData<H>,
            #(#slots)*
            #(#nested_fields)*
        }
    });
    // Each slot of a stream, of an upload and of the reply of a duplex call is
    // one of these: the start of the stream allocates it, and its end or the
    // drop of `Serve` frees it. The alias also keeps the slot types short
    // enough for clippy's `type_complexity`.
    //
    // `__ridl_boxed` builds every slot. A slot holds its buffer inline, so the
    // expression that builds one needs a stack frame of about that buffer. It
    // is never inlined, so that the frame exists only while a stream or an
    // upload starts, and not in each poll of `Serve`.
    let slot_alias = (!streams.is_empty()).then(|| {
        quote! {
            type __RidlSlot<S> = ::core::option::Option<::std::boxed::Box<S>>;

            #[inline(never)]
            fn __ridl_boxed<S>(make: impl ::core::ops::FnOnce() -> S) -> ::std::boxed::Box<S> {
                ::std::boxed::Box::new(make())
            }
        }
    });
    quote! {
        #slot_alias
        #input_items
        #element_types
        #byte_items
        pub(crate) mod __ridl_streams {
            use super::*;
            #streams_struct
        }
        use __ridl_streams::Streams;
        #element_driver
        #stop
    }
}

/// Byte sources are read within the shared claim budget. One staged chunk
/// and up to three carried bytes remain in the slot's buffer while a push is
/// blocked.
fn byte_stream_items() -> TokenStream {
    quote! {
        struct ByteStreamSlot<S, const N: usize> {
            claim: ::ridl_rt::port::ClaimId,
            source: S,
            buffer: [u8; N],
            len: usize,
            held: Option<usize>,
            terminal: Option<Result<(), ::ridl_rt::error::CallError>>,
        }

        fn drive_bytes<H, S, const N: usize, const TEXT: bool>(
            h: &mut H,
            slot: &mut __RidlSlot<ByteStreamSlot<S, N>>,
            cx: &mut ::core::task::Context<'_>,
            budget: &mut usize,
        ) -> bool
        where
            H: ::ridl_rt::port::Encoded + ::ridl_rt::port::StreamHandler + ::ridl_rt::port::Wakeable,
            S: ::ridl_rt::face::ByteSource,
        {
            let Some(stream) = slot.as_mut() else { return false; };
            let claim = stream.claim;
            let interest = ::ridl_rt::port::Interest::ClaimStream(claim, ::ridl_rt::port::REPLY_STREAM);
            let mut pending = false;
            let mut polled = false;
            loop {
                if let Some(end) = stream.held {
                    h.wake_on(interest, cx.waker());
                    match h.push_claim(claim, ::ridl_rt::port::REPLY_STREAM, &stream.buffer[..end]) {
                        Ok(taken) if taken == end => {
                            stream.buffer.copy_within(end..stream.len, 0);
                            stream.len -= end;
                            stream.held = None;
                        }
                        Ok(_) => return false,
                        Err(error) => { stop_stream(h, claim, error); *slot = None; return false; }
                    }
                    if pending { return false; }
                }
                if let (0, Some(terminal)) = (stream.len, stream.terminal) {
                    match terminal {
                        Ok(()) => { let _ = h.end_claim(claim, ::ridl_rt::port::REPLY_STREAM); }
                        Err(error) => { let _ = h.abort_claim(claim, ::ridl_rt::port::REPLY_STREAM, error); }
                    }
                    *slot = None;
                    return false;
                }
                if stream.len == N || pending || stream.terminal.is_some() {
                    let mut end = stream.len;
                    let text_error = if TEXT {
                        ::core::str::from_utf8(&stream.buffer[..stream.len]).err()
                    } else { None };
                    if let Some(error) = text_error {
                            end = error.valid_up_to();
                            if error.error_len().is_some() || stream.terminal.is_some() {
                                stream.terminal = Some(Err(::ridl_rt::error::CallError::Contract(
                                    ::ridl_rt::error::Contract::InvalidValue(::ridl_rt::payload::Violation {
                                        type_name: Some("string"), rule: ::ridl_rt::payload::Rule::Utf8,
                                    }),
                                )));
                                // Keep the valid prefix to send before refusing the suffix.
                                stream.len = end;
                            }
                    }
                    if end != 0 { stream.held = Some(end); continue; }
                    if stream.terminal.is_some() { continue; }
                    if pending { return false; }
                }
                // polled limits each call to one source poll; the debit shares the budget across claims.
                if polled || *budget == 0 { return true; }
                *budget -= 1;
                polled = true;
                match stream.source.poll_read(cx, &mut stream.buffer[stream.len..]) {
                    ::core::task::Poll::Pending => pending = true,
                    ::core::task::Poll::Ready(Ok(0)) => stream.terminal = Some(Ok(())),
                    ::core::task::Poll::Ready(Ok(n)) => stream.len += n,
                    ::core::task::Poll::Ready(Err(::ridl_rt::face::Interrupted)) => {
                        let _ = h.abort_claim(claim, ::ridl_rt::port::REPLY_STREAM,
                            ::ridl_rt::error::CallError::Transport(::ridl_rt::error::Transport::Interrupted));
                        *slot = None;
                        return false;
                    }
                }
            }
        }
    }
}

/// `tokens` with one more level of `super::` in each path that starts with
/// it: the items a module's child names through its parent keep their paths
/// when they are written in the parent.
fn deepen(tokens: TokenStream) -> TokenStream {
    let mut out: Vec<TokenTree> = Vec::new();
    for tree in tokens {
        match tree {
            // The visibility `pub(super)` names the module the field is in.
            TokenTree::Group(group)
                if group.delimiter() == Delimiter::Parenthesis
                    && matches!(out.last(), Some(TokenTree::Ident(last)) if last == "pub") =>
            {
                out.push(TokenTree::Group(group));
            }
            TokenTree::Group(group) => {
                let mut deeper = Group::new(group.delimiter(), deepen(group.stream()));
                deeper.set_span(group.span());
                out.push(TokenTree::Group(deeper));
            }
            TokenTree::Ident(ident) if ident == "super" => {
                // Only the first segment of a path gets the extra level.
                let separator = |tree: Option<&TokenTree>| matches!(tree, Some(TokenTree::Punct(p)) if p.as_char() == ':');
                let continues =
                    out.len() >= 2 && separator(out.last()) && separator(out.get(out.len() - 2));
                if !continues {
                    out.extend(quote! { super:: });
                }
                out.push(TokenTree::Ident(ident));
            }
            other => out.push(other),
        }
    }
    out.into_iter().collect()
}

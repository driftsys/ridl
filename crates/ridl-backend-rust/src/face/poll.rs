//! The internal poll face the futures are built over. `pub(crate)`: the
//! public surface is the futures (the async face design, note F-12).
//!
//! The emitter of `send_<name>`, `poll_<name>_ack`, `poll_<name>_reply` and
//! `poll_next_event`. The face as a whole is described in the documentation
//! of the parent module, `face.rs`.

use super::{
    Call, Member, Nested, buffer_prologue, correlation_type, encode_into, encoding_bounds,
    face_trait_path, ident, nested_bounds, nested_events, payload_buffer, read_fn, send_fn, ty,
};
use proc_macro2::{Ident, TokenStream};
use quote::quote;

/// The send, the outcome read of each call, and the event read, as functions
/// over a bare port, so a future that holds `&mut P` can call them.
pub(super) fn plumbing(
    iface: &Ident,
    payloads: &[&str],
    events: &[(Member, &str)],
    commands: &[Call],
    queries: &[Call],
    streams: &[Call],
    nested: &[Nested],
) -> Vec<TokenStream> {
    // Each function here is generic over the port, and reads the encoding of
    // the bytes it writes or checks from it, so each carries the face's
    // `where` clause over its own port parameter.
    let port = ident("P");
    let encoding = encoding_bounds(&port, iface, payloads);
    let mut items = Vec::new();
    for call in commands {
        items.push(send(
            call,
            quote! { ::ridl_rt::contract::Command },
            quote! { command },
            &encoding,
        ));
        items.push(poll_ack(call, &encoding));
    }
    for call in queries {
        items.push(send(
            call,
            quote! { ::ridl_rt::contract::Query },
            quote! { query },
            &encoding,
        ));
        items.push(poll_reply(call, &encoding));
    }
    // A streamed query is sent as a query; its future pulls the reply stream
    // itself, so it has no reply read here.
    for call in streams {
        items.push(send(
            call,
            quote! { ::ridl_rt::contract::Query },
            quote! { query },
            &encoding,
        ));
    }
    if !events.is_empty() || nested_events(nested) {
        let mut encoding = encoding;
        encoding.extend(nested_bounds(nested, &quote! { P::Encoding }, 1));
        items.push(poll_next_event(
            iface,
            &encoding,
            !events.is_empty(),
            nested,
        ));
    }
    items
}

/// One call's send: evaluate `require`, encode the argument, hand it to the
/// `Caller` port once.
fn send(
    call: &Call,
    contract_trait: TokenStream,
    port_method: TokenStream,
    encoding: &TokenStream,
) -> TokenStream {
    let member = &call.member;
    let ordinal = &member.ordinal;
    let descriptor = &member.descriptor;
    let correlation = correlation_type(call);
    let name = send_fn(call);
    let arg = &call.arg;
    let path = ty(call.arg_type);
    let port = ident("P");
    let buffer = buffer_prologue(payload_buffer(call.arg_type, &port));
    let encode = encode_into(
        call.arg_type,
        quote! { __arg },
        quote! { buf },
        "the argument buffer",
        &port,
        quote! {
            ::core::result::Result::Err(::ridl_rt::port::SendError::Contract(
                ::ridl_rt::error::Contract::InvalidValue(__violation),
            ))
        },
    );
    // The send is an internal, so it carries no doc. It sends the call once
    // and returns the correlation of its outcome, or the send's failure. A
    // `require` clause that fails is
    // `SendError::Contract(Contract::PreconditionFailed)` and nothing is
    // sent. `Client::<method>` calls it when the method runs, and the call's
    // future calls it again on each poll while the port answers
    // `SendError::Busy`; both pass the interface number the face holds.
    //
    // The port parameter and the rebinding carry emitter-owned names, so a
    // ridl parameter named `port`, `buf` or `bytes` collides with nothing in
    // this body (see `call_method`).
    quote! {
        pub(crate) fn #name<P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller>(
            __port: &mut P,
            __iface: ::ridl_rt::contract::InterfaceNo,
            #arg: &#path,
        ) -> ::core::result::Result<#correlation, ::ridl_rt::port::SendError>
        where
            #encoding
        {
            let __arg = #arg;
            <#descriptor as #contract_trait>::require(__arg).map_err(|()| {
                ::ridl_rt::port::SendError::Contract(
                    ::ridl_rt::error::Contract::PreconditionFailed,
                )
            })?;
            #buffer
            #encode
            __port
                .#port_method(__iface, #ordinal, bytes, ::core::option::Option::None)
                .map(#correlation)
        }
    }
}

/// One command's acknowledgment read.
fn poll_ack(call: &Call, encoding: &TokenStream) -> TokenStream {
    let correlation = correlation_type(call);
    let name = read_fn(call);
    // Reads the command's delivery acknowledgment: `Some` once it is known,
    // `None` while it is not. It does not wait; the call's future polls it.
    // An internal: no doc.
    quote! {
        pub(crate) fn #name<P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller>(
            port: &mut P,
            correlation: #correlation,
        ) -> ::core::option::Option<
            ::core::result::Result<(), ::ridl_rt::error::CallError>,
        >
        where
            #encoding
        {
            port.ack(correlation.0)
        }
    }
}

/// One query's reply read, with the reply's own check.
fn poll_reply(call: &Call, encoding: &TokenStream) -> TokenStream {
    let reply = call.reply_type.unwrap_or(call.arg_type);
    let correlation = correlation_type(call);
    let name = read_fn(call);
    let path = ty(reply);
    let port = ident("P");
    let buffer = buffer_prologue(payload_buffer(reply, &port));
    // Reads the query's reply: `Ok(Some)` once it is known, `Ok(None)` while
    // it is not, and the port's own failure when the read itself fails. It
    // does not wait; the call's future polls it. An internal: no doc.
    quote! {
        pub(crate) fn #name<P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller>(
            port: &mut P,
            correlation: #correlation,
        ) -> ::core::result::Result<
            ::core::option::Option<
                ::core::result::Result<#path, ::ridl_rt::error::CallError>,
            >,
            ::ridl_rt::port::ReadError,
        >
        where
            #encoding
        {
            #buffer
            match port.reply(correlation.0, buf)? {
                None => Ok(None),
                Some(Err(error)) => Ok(Some(Err(error))),
                Some(Ok(len)) => Ok(Some(
                    match ::ridl_rt::payload::Ref::<
                        #path,
                        P::Encoding,
                    >::verify(&buf[..len]) {
                        Ok(checked) => Ok(checked.decode()),
                        Err(::ridl_rt::payload::VerifyError::Contract(violation)) => {
                            Err(::ridl_rt::error::CallError::Contract(
                                ::ridl_rt::error::Contract::InvalidValue(violation),
                            ))
                        }
                        Err(_) => Err(::ridl_rt::error::CallError::Transport(
                            ::ridl_rt::error::Transport::Corrupt,
                        )),
                    },
                )),
            }
        }
    }
}

/// The event read `NextEvent` polls: one occurrence of any subscribed event,
/// decoded through the module's [`decode_event`] routine when it carries the
/// number `iface`, and through the nested module's routine when it carries
/// the number of an instance of a nested member, wrapped in the member's
/// variant with the instance's index. `own` is whether the interface
/// declares an event of its own.
fn poll_next_event(
    iface: &Ident,
    encoding: &TokenStream,
    own: bool,
    nested: &[Nested],
) -> TokenStream {
    let buffer = buffer_prologue(quote! {
        <super::#iface as ::ridl_rt::contract::Sizes<P::Encoding>>::EVENT_BUFFER
    });
    let module_trait = face_trait_path(iface, quote! { P::Encoding });
    let own_route = own.then(|| {
        quote! {
            if occurrence.iface == iface {
                return #module_trait::decode_event(&occurrence, &buf[..occurrence.len]).map(Some);
            }
        }
    });
    let nested_routes = nested.iter().filter(|member| member.event).map(|member| {
        let ty = member.type_path(1);
        let module = member.module_path(1);
        let variant = ident(member.camel);
        let rows = member.rows_literal();
        let nested = quote! { <super::#iface as ::ridl_rt::contract::Interface>::NESTED };
        let decode = quote! {
            <#ty as #module::__ridl_face::__RidlFace<P::Encoding>>::decode_event(
                &occurrence,
                &buf[..occurrence.len],
            )
        };
        if member.count.is_some() {
            quote! {
                for (index, row) in #rows.into_iter().enumerate() {
                    if occurrence.iface == #nested[row].number {
                        return #decode.map(|event| Some(Event::#variant(index, event)));
                    }
                }
            }
        } else {
            let row = proc_macro2::Literal::usize_unsuffixed(
                member.rows.first().copied().unwrap_or_default(),
            );
            quote! {
                if occurrence.iface == #nested[#row].number {
                    return #decode.map(|event| Some(Event::#variant(event)));
                }
            }
        }
    });
    // With no event of its own, the interface routes nothing under its own
    // number, and the parameter is named so that it draws no
    // `unused_variables` lint.
    let number = if own { ident("iface") } else { ident("_iface") };
    let route = if nested_events(nested) {
        quote! {
            #own_route
            #(#nested_routes)*
            Err(::ridl_rt::port::ReadError::Contract(
                ::ridl_rt::error::Contract::UnknownInteraction,
            ))
        }
    } else {
        quote! {
            if occurrence.iface != iface {
                return Err(::ridl_rt::port::ReadError::Contract(
                    ::ridl_rt::error::Contract::UnknownInteraction,
                ));
            }
            #module_trait::decode_event(&occurrence, &buf[..occurrence.len]).map(Some)
        }
    };
    // Reads the next occurrence of any subscribed event of the interface
    // under number `iface`, or of an instance of a nested member, routed to
    // its variant: `Ok(None)` when none is waiting. It does not wait;
    // `NextEvent` polls it. An occurrence of another interface number is
    // reported as `Contract::UnknownInteraction`, for the reason the
    // `Client`'s `ridl_rt::face::Events::next_event` gives. An internal: no
    // doc.
    quote! {
        pub(crate) fn poll_next_event<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::EventSource,
        >(
            port: &mut P,
            #number: ::ridl_rt::contract::InterfaceNo,
        ) -> ::core::result::Result<
            ::core::option::Option<Event>,
            ::ridl_rt::port::ReadError,
        >
        where
            #encoding
        {
            #buffer
            let Some(occurrence) = port.next(buf)? else {
                return Ok(None);
            };
            #route
        }
    }
}

/// The body of the module's `decode_event` routine: the occurrence's payload,
/// `bytes`, verified and decoded in encoding `E` as the variant its ordinal
/// names, or `Contract::UnknownInteraction` for an ordinal that names no
/// event. The caller has checked the occurrence's interface number.
pub(super) fn decode_event(events: &[(Member, &str)]) -> TokenStream {
    let arms = events.iter().map(|(member, payload)| {
        let ordinal = &member.ordinal;
        let variant = ident(member.camel);
        let path = ty(payload);
        quote! {
            #ordinal => Ok(Event::#variant(::ridl_rt::sample::Occurrence {
                payload: match ::ridl_rt::payload::Ref::<#path, E>::verify(bytes) {
                    Ok(checked) => Ok(checked.decode()),
                    Err(::ridl_rt::payload::VerifyError::Contract(violation)) => {
                        Err(::ridl_rt::sample::Detection::InvalidValue(violation))
                    }
                    Err(_) => Err(::ridl_rt::sample::Detection::Corrupt),
                },
                envelope: occurrence.envelope,
            }))
        }
    });
    quote! {
        fn decode_event(
            occurrence: &::ridl_rt::port::RawOccurrence,
            bytes: &[u8],
        ) -> ::core::result::Result<Event, ::ridl_rt::port::ReadError> {
            match occurrence.ord {
                #(#arms,)*
                _ => Err(::ridl_rt::port::ReadError::Contract(
                    ::ridl_rt::error::Contract::UnknownInteraction,
                )),
            }
        }
    }
}

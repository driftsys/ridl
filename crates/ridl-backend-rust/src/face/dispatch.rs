//! Dispatch: the emitter of `dispatch`, the internal one-pass step that
//! routes a claim, checks the argument bytes, evaluates `require`, calls the
//! provider, evaluates a query's `ensure`, and settles. The face as a whole is
//! described in the documentation of the parent module, `face.rs`.

use super::{
    Call, Nested, allow_deprecated, decode_args, encode_into_settled, encoding_bounds,
    face_trait_path, ident, interface_number, nested_bounds, stream_buffer,
};
use proc_macro2::{Ident, Literal, TokenStream};
use quote::quote;

/// Whether the per-claim step of `dispatch` is the module's `dispatch_claim`
/// routine: when the interface has a command or a query and no stream member
/// and no upload. A stream member or an upload keeps its source in the
/// `Streams` slots, so the per-claim match of such an interface is the `claim`
/// method of `Streams`, which has the slots, and not `dispatch_claim`.
pub(super) fn splits_claims(commands: &[Call], queries: &[Call], streams: &[Call]) -> bool {
    (!commands.is_empty() || !queries.is_empty())
        && streams.is_empty()
        && !commands.iter().chain(queries).any(Call::upload)
}

/// The module's `dispatch_claim` routine: the per-claim match of `dispatch`,
/// for an interface [`splits_claims`] accepts. It settles `claim`, whose
/// interface number the caller has checked, by its ordinal, with the
/// argument bytes in `buf`, and returns the settlement's result.
pub(super) fn dispatch_claim(commands: &[Call], queries: &[Call]) -> TokenStream {
    let arms = claim_arms(commands, queries, &[]);
    // `dispatch_claim` calls every `Provider` method, so it allows the lint
    // when one of them is deprecated.
    let allow = allow_deprecated(commands.iter().chain(queries).map(|call| &call.member));
    quote! {
        #allow
        fn dispatch_claim<H, Pr: Provider>(
            h: &mut H,
            p: &mut Pr,
            claim: &::ridl_rt::port::Claim,
            buf: &mut [u8],
        ) -> ::core::result::Result<(), ::ridl_rt::port::SettleError>
        where
            H: ::ridl_rt::port::Handler + ::ridl_rt::port::Encoded<Encoding = E>,
        {
            match claim.ord {
                #arms
                _ => h.settle(
                    claim.id,
                    Err(::ridl_rt::error::CallError::Contract(
                        ::ridl_rt::error::Contract::UnknownInteraction,
                    )),
                ),
            }
        }
    }
}

/// Emits `dispatch`. Each arm binds the claim's decoded argument as `__arg`
/// and never under the ridl parameter's name, so no ridl parameter name is
/// bound in the body. Before issue #570 a parameter named like one of the body's own
/// parameters (`h`, `p`, `buf`) or locals (`claim`, `accepted`, `reply`)
/// shadowed them or was shadowed by them. A ridl identifier cannot start with an
/// underscore (`ridl check` refuses one), so `__arg` cannot be a parameter's
/// name, as in the call method and the call futures.
pub(super) fn dispatch(
    iface: &Ident,
    payloads: &[&str],
    commands: &[Call],
    queries: &[Call],
    streams: &[Call],
    nested: &[Nested],
) -> TokenStream {
    let number = interface_number(iface);
    // The handler port states the encoding of the argument bytes this step
    // checks and of the reply bytes it writes.
    let port = ident("H");
    let mut encoding = encoding_bounds(&port, iface, payloads);
    let mut payload_bound = encoding.clone();
    let callable: Vec<&Nested> = nested.iter().filter(|member| member.call).collect();
    // The nested members whose interface has a stream member or an upload keep
    // their running streams in the `Streams` this step is handed.
    let nested_streams = nested.iter().any(|member| member.stream);
    payload_bound.extend(nested_bounds(
        nested.iter().filter(|member| member.stream),
        &quote! { H::Encoding },
        1,
    ));
    encoding.extend(nested_bounds(
        callable.iter().copied(),
        &quote! { H::Encoding },
        1,
    ));
    let split = splits_claims(commands, queries, streams);
    // An interface with a stream member hands `dispatch` the slots its
    // sources are kept in, and `Streams::claim` holds the per-claim match;
    // any other keeps the four parameters.
    let has_streams = !streams.is_empty() || commands.iter().chain(queries).any(Call::upload);
    let any_streams = has_streams || nested_streams;
    let per_claim = if split {
        let module_trait = face_trait_path(iface, quote! { H::Encoding });
        quote! { #module_trait::dispatch_claim(h, p, &claim, buf) }
    } else if has_streams {
        quote! { streams.claim(h, p, &claim, buf) }
    } else {
        let arms = claim_arms(commands, queries, streams);
        quote! {
            match claim.ord {
                #arms
                _ => h.settle(
                    claim.id,
                    Err(::ridl_rt::error::CallError::Contract(
                        ::ridl_rt::error::Contract::UnknownInteraction,
                    )),
                ),
            }
        }
    };
    // The step `serve` calls on each poll. It is an internal and carries
    // no doc; what it does, with `<Iface>` for the interface descriptor:
    //
    // Settles the claims of interface `<Iface>` that are waiting, up to
    // `budget` of them, and returns how many were settled or kept as a
    // running stream, or the handler port's failure. It is the one-pass step `serve` calls on each poll.
    //
    // It does not wait: it makes one pass over the claims the handler already
    // has and returns. `budget` is decreased by one for each claim taken from
    // `Handler::next_claim`, whether or not its settlement is accepted —
    // except an oversized claim whose settlement the handler refused, below —
    // and the pass stops when it reaches 0 without asking for another claim.
    // With a buffer of at least `<<Iface> as
    // Sizes<H::Encoding>>::MAX_BUFFER_SIZE` bytes, `Ok` with `budget` above 0
    // means the handler has no claim waiting, or refused the settlement of an
    // oversized claim that stays waiting; `Ok` with `budget` at 0 means claims
    // may still be waiting; `Err` means `Handler::next_claim` failed, and
    // every claim settled before the failure stays settled.
    // `ReadError::ShortClaim` is not a failure: the claim's arguments do not
    // fit `<<Iface> as Sizes<H::Encoding>>::MAX_BUFFER_SIZE`, the interface's
    // largest argument or reply payload, so they are larger than any valid
    // encoding of this interface's members, and the claim is settled
    // `Transport::Corrupt` by its id without being read, whichever interface
    // or member it names — a claim naming another interface may be validly
    // larger, and is settled `Corrupt` too, because this step cannot read it;
    // it counts toward `budget`, and the pass continues. When the handler
    // refuses that settlement the pass ends at once, returning the count so
    // far with the budget unspent, as if no claim were waiting, because the
    // runtime keeps the unsettled claim the next one; the claims behind it
    // wait until the handler can settle it (driftsys/ridl#569).
    //
    // `buf` must be at least `<<Iface> as
    // Sizes<H::Encoding>>::MAX_BUFFER_SIZE` bytes, because a reply is encoded
    // into the same buffer as the arguments. A shorter buffer returns `Ok(0)`
    // without consuming a claim or changing `budget`.
    //
    // A claim under the number of an instance of a nested member is settled
    // by the nested interface's own per-claim step, with the provider the
    // member's accessor returns (`route_claim`). When the nested interface
    // has a stream member or an upload, the step is `streams_claim` of the
    // instance's own `Streams`, which keeps the source of a stream it starts.
    //
    // Every claim that is taken is settled, including one whose interface
    // number or ordinal this interface does not recognise, which settles
    // `Contract::UnknownInteraction`. The one exception is a query whose
    // reply is a stream and whose source was kept: `serve` settles it when it
    // ends or stops the stream, and the pass counts it with the settled
    // claims although `Handler::settle` was not called for it. Every other
    // claim is counted only once `Handler::settle` has accepted it. When the
    // handler refuses a query's reply as `SettleError::TooLarge`, the claim
    // is settled again with `Transport::Corrupt`, because the claim stays
    // settleable and no other code settles it (driftsys/ridl#1260). Any
    // other `SettleError` is left to the handler, which already owns that
    // claim's settlement. The pass continues with the next claim, except
    // for an oversized claim, whose refused settlement ends the pass as
    // stated above.
    //
    // A command is settled `Ok(&[])` once its arguments and its `require`
    // clauses pass and **before** the application's method runs, because a
    // command's acknowledgment is a delivery acknowledgment and not a
    // completion one (ridl §6.1, and `Handler`'s own contract). A query is
    // settled after the application returns, because its settlement carries
    // the reply.

    let route = route_claim(
        iface,
        &number,
        own_calls(commands, queries, streams).then_some(per_claim),
        &callable,
    );
    let stream_bound = commands
        .iter()
        .any(Call::upload)
        .then(|| quote! { + ::ridl_rt::port::StreamHandler });
    // The `Streams` of a nested interface asks of the handler the extension
    // of streams and the wake of its waker.
    let dispatch_bound = if nested_streams {
        quote! {
            + ::ridl_rt::port::StreamHandler
            + ::ridl_rt::port::Wakeable
        }
    } else {
        stream_bound.clone().unwrap_or_default()
    };
    let streams_param = any_streams.then(|| quote! { streams: &mut Streams<H, P>, });
    let claim_method = has_streams.then(|| {
        // `claim` calls every `Provider` method of the interface's own
        // calls, so it allows the lint when one of them is deprecated.
        let allow = allow_deprecated(
            commands
                .iter()
                .chain(queries)
                .chain(streams)
                .map(|call| &call.member),
        );
        let arms = claim_arms(commands, queries, streams);
        quote! {
            impl<H, P> Streams<H, P>
            where
                H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler #dispatch_bound,
                P: Provider,
                #payload_bound
            {
                // The per-claim match: it settles `claim`, whose interface
                // number the caller has checked, with the argument bytes in
                // `buf`, or keeps a started stream in its slot.
                #allow
                pub(crate) fn claim(
                    &mut self,
                    h: &mut H,
                    p: &mut P,
                    claim: &::ridl_rt::port::Claim,
                    buf: &mut [u8],
                ) -> ::core::result::Result<(), ::ridl_rt::port::SettleError> {
                    let streams = self;
                    match claim.ord {
                        #arms
                        _ => h.settle(
                            claim.id,
                            Err(::ridl_rt::error::CallError::Contract(
                                ::ridl_rt::error::Contract::UnknownInteraction,
                            )),
                        ),
                    }
                }
            }
        }
    });
    quote! {
        #claim_method

        pub(crate) fn dispatch<H, P>(
            h: &mut H,
            p: &mut P,
            buf: &mut [u8],
            budget: &mut usize,
            #streams_param
        ) -> ::core::result::Result<usize, ::ridl_rt::port::ReadError>
        where
            H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler #dispatch_bound,
            P: Provider,
            #encoding
        {
            if buf.len()
                < <super::#iface as ::ridl_rt::contract::Sizes<
                    H::Encoding,
                >>::MAX_BUFFER_SIZE
            {
                return Ok(0);
            }
            let mut settled = 0usize;
            while *budget > 0 {
                let settlement = match h.next_claim(buf) {
                    Ok(None) => break,
                    // The claim's arguments do not fit `MAX_BUFFER_SIZE`, the
                    // interface's largest argument or reply payload, so they
                    // are larger than any valid encoding of this interface's
                    // members and not a well-formed one: the claim is settled
                    // `Transport::Corrupt` without being read, as argument
                    // bytes that fail the structure check are, whichever
                    // interface or member it names — a claim naming another
                    // interface may be validly larger, and is settled the
                    // same, because this step cannot read it
                    // (driftsys/ridl#569). A
                    // refused settlement ends the pass with the budget
                    // unspent, as if no claim were waiting: the runtime
                    // keeps the unsettled claim the next one, so taking it
                    // again would spend the whole budget on it, and `serve`
                    // waits for the next claim wake instead.
                    Err(::ridl_rt::port::ReadError::ShortClaim { claim, .. }) => {
                        let settlement = h.settle(
                            claim,
                            Err(::ridl_rt::error::CallError::Transport(
                                ::ridl_rt::error::Transport::Corrupt,
                            )),
                        );
                        if settlement.is_err() {
                            return Ok(settled);
                        }
                        settlement
                    }
                    Err(error) => return Err(error),
                    Ok(Some(claim)) => #route,
                };
                *budget -= 1;
                if settlement.is_ok() {
                    settled += 1;
                }
            }
            Ok(settled)
        }
    }
}

/// Whether the interface has a command, a query or a stream member of its
/// own, which `dispatch` serves under the interface's own number.
fn own_calls(commands: &[Call], queries: &[Call], streams: &[Call]) -> bool {
    !commands.is_empty() || !queries.is_empty() || !streams.is_empty()
}

/// What `dispatch` does with one claim it took, by the claim's interface
/// number: `own`, the per-claim step of the interface's own calls, under the
/// interface's number when it has any; for each instance of a member of
/// `nested`, the nested interface's own per-claim step, with the provider the
/// member's accessor returns, under the instance's number, or, when the nested
/// interface has a stream member or an upload, the claim step of the instance's
/// own `Streams`; and
/// `Contract::UnknownInteraction` for any other number. An indexed member's
/// index is the position of the claim's number among the member's instance
/// numbers, so the accessor is called only with an index below the count.
fn route_claim(
    iface: &Ident,
    number: &TokenStream,
    own: Option<TokenStream>,
    nested: &[&Nested],
) -> TokenStream {
    let unknown = quote! {
        h.settle(
            claim.id,
            Err(::ridl_rt::error::CallError::Contract(
                ::ridl_rt::error::Contract::UnknownInteraction,
            )),
        )
    };
    if nested.is_empty() {
        let own = own.unwrap_or_default();
        return quote! {
            {
                if claim.iface != #number {
                    #unknown
                } else {
                    #own
                }
            }
        };
    }
    let instances = quote! { <super::#iface as ::ridl_rt::contract::Interface>::NESTED };
    let mut route = quote! { { #unknown } };
    for member in nested.iter().rev() {
        let method = &member.method;
        let ty = member.type_path(1);
        let module = member.module_path(1);
        let assoc = ident(member.camel);
        let face = quote! { <#ty as #module::__ridl_face::__RidlFace<H::Encoding>> };
        route = match member.count {
            Some(_) => {
                let rows = member.rows_literal();
                // An instance of a nested interface with a stream settles
                // through its own `Streams`, which keeps the source it starts;
                // any other through the nested interface's per-claim step.
                let step = if member.stream {
                    quote! {
                        #face::streams_claim::<H, P::#assoc>(
                            &mut streams.#method[index],
                            h,
                            <P as Provider>::#method(p, index),
                            &claim,
                            buf,
                        )
                    }
                } else {
                    quote! {
                        #face::dispatch_claim(h, <P as Provider>::#method(p, index), &claim, buf)
                    }
                };
                quote! {
                    if let ::core::option::Option::Some(index) = #rows
                        .iter()
                        .position(|&row| #instances[row].number == claim.iface)
                    {
                        #step
                    } else #route
                }
            }
            None => {
                let row =
                    Literal::usize_unsuffixed(member.rows.first().copied().unwrap_or_default());
                let step = if member.stream {
                    quote! {
                        #face::streams_claim::<H, P::#assoc>(
                            &mut streams.#method,
                            h,
                            <P as Provider>::#method(p),
                            &claim,
                            buf,
                        )
                    }
                } else {
                    quote! {
                        #face::dispatch_claim(h, <P as Provider>::#method(p), &claim, buf)
                    }
                };
                quote! {
                    if claim.iface == #instances[#row].number {
                        #step
                    } else #route
                }
            }
        };
    }
    match own {
        Some(own) => quote! {
            {
                if claim.iface == #number {
                    #own
                } else #route
            }
        },
        None => quote! { { #route } },
    }
}

/// The arms of the per-claim match, one per command, query and stream member,
/// each over the handler port `H`, the provider `p`, the claim `claim` and the
/// argument buffer `buf`.
fn claim_arms(commands: &[Call], queries: &[Call], streams: &[Call]) -> TokenStream {
    let port = ident("H");
    let command_arms = commands.iter().map(|call| {
        if call.upload() {
            return super::upload::dispatch(call);
        }
        let member = &call.member;
        let ordinal = &member.ordinal;
        let method = &member.method;
        let descriptor = &member.descriptor;
        let decode = decode_args(call.arg_type, &port);
        quote! {
            #ordinal => {
                let decoded = #decode;
                match decoded {
                    Err(error) => h.settle(claim.id, Err(error)),
                    Ok(__arg) => {
                        match <#descriptor as ::ridl_rt::contract::Command>::require(&__arg) {
                            Err(()) => h.settle(
                                claim.id,
                                Err(::ridl_rt::error::CallError::Contract(
                                    ::ridl_rt::error::Contract::PreconditionFailed,
                                )),
                            ),
                            Ok(()) => {
                                // A command's acknowledgment is a delivery
                                // acknowledgment, not a completion one (ridl
                                // §6.1), so the claim is settled once the
                                // arguments and `require` pass and before the
                                // application's method runs (`Handler`).
                                let accepted = h.settle(claim.id, Ok(&[]));
                                Provider::#method(&mut *p, &__arg);
                                accepted
                            }
                        }
                    }
                }
            }
        }
    });

    let query_arms = queries.iter().map(|call| {
        if call.upload() {
            return super::upload_query::dispatch(call);
        }
        let member = &call.member;
        let ordinal = &member.ordinal;
        let method = &member.method;
        let descriptor = &member.descriptor;
        let decode = decode_args(call.arg_type, &port);
        let encode = encode_into_settled(
            call.reply_type.unwrap_or(call.arg_type),
            quote! { &reply },
            quote! { buf },
            "the dispatch buffer",
            &port,
            super::settle_reply(quote! { claim.id }),
            quote! {
                h.settle(
                    claim.id,
                    Err(::ridl_rt::error::CallError::Contract(
                        ::ridl_rt::error::Contract::InvalidValue(__violation),
                    )),
                )
            },
        );
        quote! {
            #ordinal => {
                let decoded = #decode;
                match decoded {
                    Err(error) => h.settle(claim.id, Err(error)),
                    Ok(__arg) => {
                        match <#descriptor as ::ridl_rt::contract::Query>::require(&__arg) {
                            Err(()) => h.settle(
                                claim.id,
                                Err(::ridl_rt::error::CallError::Contract(
                                    ::ridl_rt::error::Contract::PreconditionFailed,
                                )),
                            ),
                            Ok(()) => {
                                let reply = Provider::#method(&mut *p, &__arg);
                                match <#descriptor as ::ridl_rt::contract::Query>::ensure(
                                    &__arg,
                                    &reply,
                                ) {
                                    Err(()) => h.settle(
                                        claim.id,
                                        Err(::ridl_rt::error::CallError::Contract(
                                            ::ridl_rt::error::Contract::ContractBroken,
                                        )),
                                    ),
                                    Ok(()) => #encode,
                                }
                            }
                        }
                    }
                }
            }
        }
    });

    // A query whose reply is a stream: once the arguments and `require`
    // pass, the provider's method is called and its source is kept in the
    // member's slot of `streams`, which `serve` drives on its later polls;
    // nothing is settled here, because the stream's end or stop is the
    // settlement. The face drives one stream per member at a time, so a
    // second call of a member whose slot is held is settled
    // `Transport::Busy`, the outcome of a call refused at admission that the
    // caller may send again later; `require` is evaluated first, so a call
    // that breaks it reads `PreconditionFailed` whatever the slot holds. A
    // slot is freed when `serve` ends or stops its stream, including a
    // caller's forget reported by `StreamHandler::claim_forget`. A newly
    // started source is first checked and driven on the next serve poll.
    // With the provided defaults, a forget is detected by a failed push.
    let stream_arms = streams.iter().map(|call| {
        if call.upload() {
            return super::upload_query::dispatch(call);
        }
        let member = &call.member;
        let ordinal = &member.ordinal;
        let method = &member.method;
        let descriptor = &member.descriptor;
        let decode = decode_args(call.arg_type, &port);
        let buffer = stream_buffer(call, &port);
        let slot = if call.raw_stream() {
            ident("ByteStreamSlot")
        } else {
            ident("StreamSlot")
        };
        let raw_fields = call
            .raw_stream()
            .then(|| quote! { len: 0, terminal: None, });
        quote! {
            #ordinal => {
                let decoded = #decode;
                match decoded {
                    Err(error) => h.settle(claim.id, Err(error)),
                    Ok(__arg) => {
                        match <#descriptor as ::ridl_rt::contract::Query>::require(&__arg) {
                            Err(()) => h.settle(
                                claim.id,
                                Err(::ridl_rt::error::CallError::Contract(
                                    ::ridl_rt::error::Contract::PreconditionFailed,
                                )),
                            ),
                            Ok(()) => {
                                if streams.#method.is_some() {
                                    h.settle(
                                        claim.id,
                                        Err(::ridl_rt::error::CallError::Transport(
                                            ::ridl_rt::error::Transport::Busy,
                                        )),
                                    )
                                } else {
                                    streams.#method = Some(__ridl_boxed(|| #slot {
                                        claim: claim.id,
                                        source: Provider::#method(&mut *p, &__arg),
                                        buffer: #buffer,
                                        held: None,
                                        #raw_fields
                                    }));
                                    streams.__started = true;
                                    Ok(())
                                }
                            }
                        }
                    }
                }
            }
        }
    });

    quote! {
        #(#command_arms)*
        #(#query_arms)*
        #(#stream_arms)*
    }
}

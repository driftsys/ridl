//! The library that generated code links and a runtime implements.
//!
//! `ridl-rt` defines, once, the vocabulary that a package generated from ridl
//! and a runtime agree on: identity, time and the envelope, samples, the
//! payload traits, the interaction descriptors, the ports, and the contract and
//! transport errors. It contains no runtime, but it carries the pure data
//! structures every runtime would otherwise write alone, such as the
//! [`correlate`] call table. A runtime is a separate crate that
//! implements the traits of the `port` module (ADR-0020 decision 6), and
//! generated code calls those traits without naming the runtime.
//!
//! With the `std` feature off — the default — the crate is `no_std` and
//! allocates nothing; it contains no `unsafe` code and has no dependency in any
//! feature combination. The cargo features `flatbuffers`,
//! `proto3` and `podbuf` name the payload encodings. `flatbuffers` enables the
//! [`flatbuffers`] module, the reading and writing a generated
//! `Payload<FlatBuffers>` implementation shares; `proto3` enables the
//! [`proto3`] module, the varint, tag, reader and writer helpers a generated
//! `Payload<Proto3>` implementation shares; `podbuf` enables the [`podbuf`]
//! module, the preamble, descriptor, load and writer helpers a generated
//! `Payload<Podbuf>` implementation shares. The `debug` feature adds twin and
//! listener identities without requiring `std`. The `std` feature, off by
//! default, is not an encoding: it links the standard library and enables the
//! [`task`] module — `block_on`, which waits on a future by parking the thread until a deadline,
//! `noop_waker`, and `flag_waker`, whose wake sets a flag the caller reads —
//! for a blocking client built over an async one and for a frame loop that
//! polls a future once per frame, or again in the same frame when the future
//! woke itself. `task` links the standard library and allocates — one `Arc` per
//! call of any of the three functions. [`trace`] also links the standard
//! library, for its hook: a `OnceLock` and an `Error` impl, with no allocation.
//! Every other module stays `no_std` with the feature on.
//!
//! Every public item lives in one of ten modules, or in one of the four that
//! the `flatbuffers`, `proto3`, `podbuf` and `std` features add. Generated code names each
//! item by its full path, for example `ridl_rt::sample::Sample`, and imports
//! none, because several names here — `Duration`, `Handler`, `Kind` — are also
//! names in `core` or in application code. The eighth module, [`face`], holds
//! the traits that generated code implements, rather than calls, and the
//! stream traits an application implements or supplies: the traits that carry
//! the fixed methods of a generated `Client` and `Publisher` —
//! `new`, `next_event`, `commit`, and under `std` `with_timeout` and
//! `set_timeout` — so that a member of an interface may carry one of those
//! names. A consumer of a generated face brings them into scope with
//! `use <crate>::<iface>::prelude::*;` for each interface whose face it uses;
//! each prelude brings the traits that interface's types implement, except
//! the marker traits `Face`, `ProviderFace` and `ConsumerFace`, and
//! rustc reports a prelude as an unused import when the other imported
//! preludes already bring every item it would add.
//!
//! The ninth module, [`trace`], holds `TraceContext`, the optional trace context
//! that a call or an event carries across a port. With the `std` feature it also
//! holds `Propagation`, `AlreadySet`, `set_propagation` and `propagation`, the
//! application's hook for that context.
//!
//! The tenth module, [`attach`], holds the table of the interfaces a component
//! of a system provides and requires, the `Component` trait that generated
//! code implements to carry it, and the `PortSource` trait and the marker
//! traits through which a component binds its faces.
//!
//! # Where to start
//!
//! Most of this crate is called by generated code, not by an application. An
//! application implements one generated `Provider` trait and calls generated
//! `Client` and `Publisher` methods; those methods call the ports here. So the
//! shortest path in is to read one interaction kind at a time, from the
//! generated side:
//!
//! | To do this                       | The generated face gives you | Over this port                                |
//! | -------------------------------- | ---------------------------- | --------------------------------------------- |
//! | Read a signal                    | `Client::<name>`             | [`port::SignalReader`], returning [`sample::Sample`] |
//! | Publish a signal                 | `Publisher::<name>`, `commit` | [`port::SignalWriter`]                        |
//! | Receive an event                 | `Client::subscribe_<name>`, `Client::next_event` | [`port::EventSource`]     |
//! | Raise an event                   | `Publisher::<name>`          | [`port::EventSink`]; [`port::EventRaiseAt`] for a raise with a given stamp |
//! | Call a command or a query        | `Client::<name>`, returning the call's future | [`port::Caller`]             |
//! | Serve a command or a query       | `Provider`, driven by the generated `serve` | [`port::Handler`]              |
//! | Read a provisioned constant      | nothing yet — call the port  | [`port::FixedReader`]                         |
//!
//! `docs/technotes/ridl-rt-by-example.md` in this repository walks that table
//! from top to bottom against concrete generated code, introducing each type
//! at the point where the generated code first needs it. The library's own
//! as-built description is `docs/design/ridl-rt.md`.
//!
//! Two properties hold everywhere and are worth knowing before reading any
//! individual item. **No port method waits** — every one returns immediately,
//! and a call's outcome is retrieved separately through a
//! [`port::Correlation`]. A face that waits registers its interest with the
//! [`port::Wakeable`] extension, keyed by a [`port::Interest`], and reads the
//! port again when the runtime wakes it; a runtime that serves a generated
//! async client implements that extension. And **no port names a payload
//! type** — ports carry interface numbers, ordinals and bytes, and the
//! generated binding is what encodes and decodes, through [`payload::Ref`].
//!
//! A call made through the generated async client returns a named future,
//! and the runtime keeps the call's outcome until the caller releases it. The
//! future releases it: it calls [`port::Caller::forget`] when it leaves the
//! waiting phase — in the poll that takes the outcome, which is the expired
//! outcome when the port reports it, and on drop while the call is still
//! waiting — so a program over the generated face holds one slot per call in
//! flight and forgets nothing by hand. The future does not end a sent call at
//! its deadline: it hands the deadline to the port with
//! [`port::Caller::expire_at`], and the port decides when the call is lost.
//! A program that sends through [`port::Caller`] directly must call
//! [`port::Caller::forget`] on a correlation once it has read the outcome;
//! otherwise a runtime that bounds how many calls it holds at once refuses
//! every call with [`port::SendError::Busy`] once that bound is reached.
//!
//! # How a runtime presents its ports
//!
//! A runtime crate exposes one handle type per port role it implements — a
//! port role is one port trait — rather than one type implementing them all,
//! and it may also offer an aggregate handle covering the port set one
//! interface's face needs. A generated face is built over one value
//! implementing at least the port traits its interface needs: the role handle
//! itself when the face needs exactly one, and an aggregate — the runtime's,
//! or one the application writes over role handles — when it needs more,
//! because a generated `Client` may be bound over `SignalReader`,
//! `EventSource` and `Caller` at once. Either value reaches the face by value
//! or as a `&mut` borrow of itself, because every port trait is implemented
//! for `&mut P` and the `&self`-only traits also for `&P`. In a runtime whose
//! handles are used from more than one thread, a handle whose port traits all
//! take `&self` is `Send + Sync`, because several threads may read one store
//! at once, and a handle carrying a trait with a `&mut self` method is `Send`
//! and need not be `Sync`, because one thread drives each. No port trait here
//! carries `Send` or `Sync` as a supertrait, so a single-threaded `no_std`
//! runtime whose handles use `Cell` or `RefCell` internally is held to
//! neither; a runtime checks its own handles itself, with a compile-time
//! assertion. ADR-0021 decision 12 records this.

#![no_std]
#![forbid(unsafe_code)]

// The `task` and `trace` modules name the standard library under the `std`
// feature.
#[cfg(feature = "std")]
extern crate std;

pub mod attach;
pub mod contract;
pub mod correlate;
pub mod encoding;
pub mod error;
pub mod face;
#[cfg(feature = "flatbuffers")]
pub mod flatbuffers;
pub mod payload;
#[cfg(feature = "podbuf")]
pub mod podbuf;
pub mod port;
#[cfg(feature = "proto3")]
pub mod proto3;
pub mod sample;
#[cfg(feature = "std")]
pub mod task;
pub mod trace;

/// Pins which enums stay `#[non_exhaustive]`: under R-11 `Transport`,
/// `ReadError`, `WriteError`, `RaiseError`, `SendError`, `SubscribeError`,
/// `ServeError`, `SettleError`, `PushError`, `ClientError` and
/// `ProviderError`, and `contract::StreamForm`, which generated code only
/// constructs. Each
/// `compile_fail` block below matches every variant of one such enum, with
/// no `_` arm. Matching a
/// `#[non_exhaustive]` enum from outside its crate with no `_` arm does not
/// compile, so a block fails until `#[non_exhaustive]` is removed from the
/// enum it names.
///
/// ```compile_fail
/// fn f(x: ridl_rt::error::Transport) {
///     match x {
///         ridl_rt::error::Transport::Timeout => {}
///         ridl_rt::error::Transport::Undelivered => {}
///         ridl_rt::error::Transport::Down => {}
///         ridl_rt::error::Transport::Corrupt => {}
///         ridl_rt::error::Transport::Busy => {}
///         ridl_rt::error::Transport::Interrupted => {}
///     }
/// }
/// ```
///
/// ```compile_fail
/// fn f(x: ridl_rt::port::ReadError) {
///     match x {
///         ridl_rt::port::ReadError::Short { .. } => {}
///         ridl_rt::port::ReadError::ShortClaim { .. } => {}
///         ridl_rt::port::ReadError::TooFewSamples { .. } => {}
///         ridl_rt::port::ReadError::Contract(_) => {}
///         ridl_rt::port::ReadError::Detached => {}
///         ridl_rt::port::ReadError::Borrowed => {}
///     }
/// }
/// ```
///
/// ```compile_fail
/// fn f(x: ridl_rt::port::WriteError) {
///     match x {
///         ridl_rt::port::WriteError::TooLarge { .. } => {}
///         ridl_rt::port::WriteError::NotOwner => {}
///         ridl_rt::port::WriteError::Contract(_) => {}
///         ridl_rt::port::WriteError::Detached => {}
///     }
/// }
/// ```
///
/// ```compile_fail
/// fn f(x: ridl_rt::port::RaiseError) {
///     match x {
///         ridl_rt::port::RaiseError::Busy => {}
///         ridl_rt::port::RaiseError::TooLarge { .. } => {}
///         ridl_rt::port::RaiseError::NotOwner => {}
///         ridl_rt::port::RaiseError::Contract(_) => {}
///         ridl_rt::port::RaiseError::Detached => {}
///     }
/// }
/// ```
///
/// ```compile_fail
/// fn f(x: ridl_rt::port::SendError) {
///     match x {
///         ridl_rt::port::SendError::Busy => {}
///         ridl_rt::port::SendError::TooLarge { .. } => {}
///         ridl_rt::port::SendError::Contract(_) => {}
///         ridl_rt::port::SendError::Detached => {}
///     }
/// }
/// ```
///
/// ```compile_fail
/// fn f(x: ridl_rt::port::SubscribeError) {
///     match x {
///         ridl_rt::port::SubscribeError::Contract(_) => {}
///         ridl_rt::port::SubscribeError::Detached => {}
///     }
/// }
/// ```
///
/// ```compile_fail
/// fn f(x: ridl_rt::port::ServeError) {
///     match x {
///         ridl_rt::port::ServeError::Contract(_) => {}
///         ridl_rt::port::ServeError::NotOwner => {}
///         ridl_rt::port::ServeError::Detached => {}
///     }
/// }
/// ```
///
/// ```compile_fail
/// fn f(x: ridl_rt::port::SettleError) {
///     match x {
///         ridl_rt::port::SettleError::UnknownClaim => {}
///         ridl_rt::port::SettleError::TooLarge { .. } => {}
///         ridl_rt::port::SettleError::Detached => {}
///     }
/// }
/// ```
///
/// ```compile_fail
/// fn f(x: ridl_rt::port::PushError) {
///     match x {
///         ridl_rt::port::PushError::TooLarge { .. } => {}
///         ridl_rt::port::PushError::Ended => {}
///         ridl_rt::port::PushError::Failed(_) => {}
///         ridl_rt::port::PushError::Contract(_) => {}
///         ridl_rt::port::PushError::Detached => {}
///     }
/// }
/// ```
///
/// ```compile_fail
/// fn f(x: ridl_rt::error::ClientError) {
///     match x {
///         ridl_rt::error::ClientError::Send(_) => {}
///         ridl_rt::error::ClientError::Call(_) => {}
///         ridl_rt::error::ClientError::Read(_) => {}
///     }
/// }
/// ```
///
/// ```compile_fail
/// fn f(x: ridl_rt::error::ProviderError) {
///     match x {
///         ridl_rt::error::ProviderError::Serve(_) => {}
///         ridl_rt::error::ProviderError::Claim(_) => {}
///     }
/// }
/// ```
///
/// ```compile_fail
/// fn f(x: ridl_rt::contract::StreamForm) {
///     match x {
///         ridl_rt::contract::StreamForm::Elements => {}
///         ridl_rt::contract::StreamForm::Bytes => {}
///         ridl_rt::contract::StreamForm::Text => {}
///     }
/// }
/// ```
///
/// The same twelve matches, each with a `_` arm, compile: every path and every
/// variant name above resolves, so a block above fails only because it names
/// no `_` arm against a `#[non_exhaustive]` enum.
///
/// ```
/// fn read_error(x: ridl_rt::port::ReadError) {
///     match x {
///         ridl_rt::port::ReadError::Short { .. } => {}
///         ridl_rt::port::ReadError::ShortClaim { .. } => {}
///         ridl_rt::port::ReadError::TooFewSamples { .. } => {}
///         ridl_rt::port::ReadError::Contract(_) => {}
///         ridl_rt::port::ReadError::Detached => {}
///         ridl_rt::port::ReadError::Borrowed => {}
///         _ => {}
///     }
/// }
/// fn write_error(x: ridl_rt::port::WriteError) {
///     match x {
///         ridl_rt::port::WriteError::TooLarge { .. } => {}
///         ridl_rt::port::WriteError::NotOwner => {}
///         ridl_rt::port::WriteError::Contract(_) => {}
///         ridl_rt::port::WriteError::Detached => {}
///         _ => {}
///     }
/// }
/// fn raise_error(x: ridl_rt::port::RaiseError) {
///     match x {
///         ridl_rt::port::RaiseError::Busy => {}
///         ridl_rt::port::RaiseError::TooLarge { .. } => {}
///         ridl_rt::port::RaiseError::NotOwner => {}
///         ridl_rt::port::RaiseError::Contract(_) => {}
///         ridl_rt::port::RaiseError::Detached => {}
///         _ => {}
///     }
/// }
/// fn send_error(x: ridl_rt::port::SendError) {
///     match x {
///         ridl_rt::port::SendError::Busy => {}
///         ridl_rt::port::SendError::TooLarge { .. } => {}
///         ridl_rt::port::SendError::Contract(_) => {}
///         ridl_rt::port::SendError::Detached => {}
///         _ => {}
///     }
/// }
/// fn subscribe_error(x: ridl_rt::port::SubscribeError) {
///     match x {
///         ridl_rt::port::SubscribeError::Contract(_) => {}
///         ridl_rt::port::SubscribeError::Detached => {}
///         _ => {}
///     }
/// }
/// fn serve_error(x: ridl_rt::port::ServeError) {
///     match x {
///         ridl_rt::port::ServeError::Contract(_) => {}
///         ridl_rt::port::ServeError::NotOwner => {}
///         ridl_rt::port::ServeError::Detached => {}
///         _ => {}
///     }
/// }
/// fn settle_error(x: ridl_rt::port::SettleError) {
///     match x {
///         ridl_rt::port::SettleError::UnknownClaim => {}
///         ridl_rt::port::SettleError::TooLarge { .. } => {}
///         ridl_rt::port::SettleError::Detached => {}
///         _ => {}
///     }
/// }
/// fn push_error(x: ridl_rt::port::PushError) {
///     match x {
///         ridl_rt::port::PushError::TooLarge { .. } => {}
///         ridl_rt::port::PushError::Ended => {}
///         ridl_rt::port::PushError::Failed(_) => {}
///         ridl_rt::port::PushError::Contract(_) => {}
///         ridl_rt::port::PushError::Detached => {}
///         _ => {}
///     }
/// }
/// fn transport(x: ridl_rt::error::Transport) {
///     match x {
///         ridl_rt::error::Transport::Timeout => {}
///         ridl_rt::error::Transport::Undelivered => {}
///         ridl_rt::error::Transport::Down => {}
///         ridl_rt::error::Transport::Corrupt => {}
///         ridl_rt::error::Transport::Busy => {}
///         ridl_rt::error::Transport::Interrupted => {}
///         _ => {}
///     }
/// }
/// fn client_error(x: ridl_rt::error::ClientError) {
///     match x {
///         ridl_rt::error::ClientError::Send(_) => {}
///         ridl_rt::error::ClientError::Call(_) => {}
///         ridl_rt::error::ClientError::Read(_) => {}
///         _ => {}
///     }
/// }
/// fn provider_error(x: ridl_rt::error::ProviderError) {
///     match x {
///         ridl_rt::error::ProviderError::Serve(_) => {}
///         ridl_rt::error::ProviderError::Claim(_) => {}
///         _ => {}
///     }
/// }
/// fn stream_form(x: ridl_rt::contract::StreamForm) {
///     match x {
///         ridl_rt::contract::StreamForm::Elements => {}
///         ridl_rt::contract::StreamForm::Bytes => {}
///         ridl_rt::contract::StreamForm::Text => {}
///         _ => {}
///     }
/// }
/// ```
///
/// `Contract` and `CallError` stay exhaustive under R-11: a match naming
/// every variant, with no `_` arm, compiles.
///
/// ```
/// fn contract(x: ridl_rt::error::Contract) {
///     match x {
///         ridl_rt::error::Contract::InvalidValue(_) => {}
///         ridl_rt::error::Contract::PreconditionFailed => {}
///         ridl_rt::error::Contract::ContractBroken => {}
///         ridl_rt::error::Contract::UnknownInteraction => {}
///     }
/// }
/// fn call_error(x: ridl_rt::error::CallError) {
///     match x {
///         ridl_rt::error::CallError::Contract(_) => {}
///         ridl_rt::error::CallError::Transport(_) => {}
///     }
/// }
/// ```
///
/// `port::Interest` is exhaustive too, because a runtime must handle every key
/// (ADR-0021 decision 13): a match naming every key, with no `_` arm, compiles.
///
/// ```
/// fn interest(x: ridl_rt::port::Interest) {
///     match x {
///         ridl_rt::port::Interest::Outcome(_) => {}
///         ridl_rt::port::Interest::Slot => {}
///         ridl_rt::port::Interest::Event(_) => {}
///         ridl_rt::port::Interest::Claim(_) => {}
///         ridl_rt::port::Interest::Stream(_, _) => {}
///         ridl_rt::port::Interest::ClaimStream(_, _) => {}
///     }
/// }
/// ```
///
/// `sample::Continuity` is exhaustive too, because a caller is meant to handle
/// every case it names (`docs/design/ridl-rt.md`): a match naming every
/// variant, with no `_` arm, compiles.
///
/// ```
/// fn continuity(x: ridl_rt::sample::Continuity) {
///     match x {
///         ridl_rt::sample::Continuity::First => {}
///         ridl_rt::sample::Continuity::Next => {}
///         ridl_rt::sample::Continuity::Lost { .. } => {}
///         ridl_rt::sample::Continuity::NotNewer { .. } => {}
///     }
/// }
/// ```
#[cfg(doctest)]
mod exhaustiveness {}

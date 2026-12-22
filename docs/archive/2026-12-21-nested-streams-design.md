# Rust face: streams and uploads of a nested interface — design

Issue: driftsys/ridl#1516. Depends on the first stage of driftsys/ridl#1512
(merged).

## Intent

The Rust face of a nested interface member (ADR-0037, option C: the face carries
its interface number by value, and an instance is reached by a run-time index)
generates command, query, signal, event and `fixed` members. A stream member (a
query whose reply is a stream of named elements, bytes or text) and an upload (a
call with a stream argument) of a nested interface are refused with RIDL-168.
This change generates them in the Rust face, so a nested interface may declare
them.

## Approaches

There is one sensible approach: a stream call travels on the same port. The
caller names the interface number and the ordinal once, when it sends the call;
each later stream operation names the call or the claim. A separate stream port
per instance was rejected: it would change the runtime contract for no gain.

## Scope (owner, 2026-12-21)

Rust only. The TypeScript output keeps refusing a stream member or an upload of
a nested interface.

## Design

1. **Client side.** The generated stream and upload paths already send under the
   face's `iface` field. Two things are missing: the borrowed port of a view,
   `ridl_rt::port::Borrowed`, does not implement `StreamCaller`, and the outer
   `Client`'s bounds do not ask for `StreamCaller` when only a nested interface
   needs it. Add both.
2. **Serve side.** A running stream keeps its source in a slot of the `Streams`
   struct, one slot per member. One struct shared by all instances would answer
   `Busy` to a second instance, so the outer face holds one `Streams` of the
   nested interface per instance. The nested module offers the steps the outer
   `serve` needs as methods of its `Streams`: answer one claim, drive the slots,
   and stop them when the future is dropped.
3. **Refusals.** Remove the stream part of `nested_refusal` in
   `crates/ridl-backend-rust/src/face.rs`. Split `nested_stream_refusals` in
   `crates/ridlc/src/design_lints/nested.rs` so that it applies only when
   `--emit typescript` is requested. Update the RIDL-168 text in
   `crates/ridl-core/src/diag.rs`, the module doc of the Rust face, and the docs
   that say a nested interface has no stream (`docs/design/interaction-face.md`,
   ADR-0038 only if it states the refusal as current behaviour rather than as a
   dated record).
4. **Runtimes.** `ridl-loopback` and `ridl-transport-ws` key a stream by its
   call or claim, not by interface number, and each call records the number it
   was sent under. No runtime change is expected; the tests below check it.

## Done when

- A nested interface with a stream query (named elements, bytes and text forms)
  and an upload generates under the gates of the nested corpus crate
  (`crates/ridlc/tests/corpus/nested-face`, linted by `just demo`).
- The Rust refusal of these kinds is removed; `--emit typescript` still refuses
  them, and a test shows both.
- A loopback test runs a stream and an upload on two instances of one outer face
  at the same time, with no chunk of one instance reaching the other.

## Non-goals

- Stream positions still refused for every interface (driftsys/ridl#943) stay
  refused.
- TypeScript streams of a nested interface: a new issue, filed when this lands.

## Left to the builder

- Which existing stream tests to parametrize over an instance number rather than
  duplicate.

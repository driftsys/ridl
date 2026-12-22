# Streams of nested interface members in the TypeScript client

Issue: driftsys/ridl#1552.

## Today

`ridl build --emit typescript` refuses, with RIDL-168, a nested member whose
interface has a stream member or an upload. The Rust output generates them
(driftsys/ridl#1516). With the refusal switched off, the TypeScript backend
already writes correct code: a client class sends each stream call under its own
interface number, the ports of a class include those of its nested views, and
the table of a nested interface holds its stream entries.

## Design

- Remove `design_lints::nested_stream_refusals` and its call. The backend
  changes only where a test shows a defect.
- A Deno test runs one stream query and one upload on two instances at the same
  time and checks the interface number of each, for a nested interface of the
  same package and of another package.
- RIDL-168 keeps its two other cases: an interface that the Rust emitter skips,
  and a package with no codec module.
- The stream positions refused for every interface (driftsys/ridl#943) stay
  refused. A nested interface with such a member behaves as it does when it is
  not nested.

## Alternatives considered

- Keep the refusal until a runtime test exists over a real server. The fake port
  shows the interface number of each call, which is the only part that nesting
  changes, so a server adds nothing.

## Done when

`--emit typescript` accepts a nested interface with a stream query and an
upload, the tests above pass, and no shipped record says otherwise.

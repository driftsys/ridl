# Per-instance commit for nested interface members — design

Tracks driftsys/ridl#1518. Follows stage 1 of the Rust face of nested members
(driftsys/ridl#1512, ADR-0038).

## Intent

The ridl language reference (§11 and §14.1) says that an instance of a nested
interface member has its own `commit`. The generated Rust face does not do this
yet: every publisher view of one face borrows the same port through
`ridl_rt::port::Borrowed`, and `SignalWriter::commit` takes no interface number,
so a commit through any view publishes every value staged through the face and
through each of its views. This change makes the code match the reference.

**Done when** committing one instance's view publishes only the values staged
under that instance's interface number, and a loopback test pins it.

## Goals

- A commit through a nested instance's publisher view publishes only the values
  staged under that instance's interface number.
- The outer `Publisher`'s `commit` publishes everything staged on the face: the
  outer interface's own signals and every instance's, in one commit with one
  stamp (owner ruling 2026-12-11, option (a)). A provider can update several
  instances in one coherent publication.
- The outer `Publisher` has this face-wide `commit` whenever the outer interface
  or one of its nested members has a signal. Today it has `commit` only when the
  outer interface has a signal of its own.

## Non-goals

- Nested members under `ridl-rt-timed` (driftsys/ridl#1528).
- Streams and uploads of a nested interface (driftsys/ridl#1516).
- Any output other than `--emit rust` (driftsys/ridl#1522 to #1527).

## Anti-goals

- A breaking change to `ridl-rt` or to runtimes outside this repository for a
  feature only nested members use.
- A commit that drops a staged value. Publishing more than asked is the current
  behaviour; publishing less, or losing a value, is not acceptable.

## Approaches

- **A. A new trait method with a default (chosen, owner 2026-12-11).**
  `SignalWriter` gains
  `fn commit_interface(&mut self, iface: InterfaceNo) { self.commit() }`. The
  default publishes everything, which is today's behaviour, so a runtime that
  does not override it still compiles and loses nothing. The runtimes in this
  repository override it. Additive: no freeze break, no breaking release.
- **B. The same method, required.** The compiler enforces the promise, but it is
  a breaking change of `ridl-rt` (the freeze-break procedure and a breaking
  release note) and breaks every runtime outside this repository. Rejected for
  the cost.
- **C. Buffer in the generated views, no runtime change.** Rejected: a `set`
  error would move to `commit`, which cannot fail; the generated crate would
  need allocated buffers in its no-standard-library configuration; and values
  staged directly on the shared port would still be published by another view's
  commit.

## Design

### `ridl-rt`

- `SignalWriter::commit_interface(&mut self, iface: InterfaceNo)`, provided,
  default body `self.commit()`. Its rustdoc says: it publishes the changes
  staged under `iface`, with the same rules as `commit` (one generation
  increment and one timestamp for the interface, from the runtime's `Clock`),
  and leaves every other staged change staged; a runtime that does not override
  it publishes everything staged, as `commit` does, so a caller that needs the
  narrower behaviour checks its runtime with the conformance test below.
- The forwarding implementations override it and forward: `&mut P` and
  `Borrowed<'_, P>` (`crates/ridl-rt/src/port.rs`). Without the override the
  default would call the forwarded `commit` and publish everything.
- `port.rs` module docs and `docs/design/ridl-rt.md`: one sentence each for the
  new method.

### `ridl-loopback`

- `WriterHandle::commit_interface` publishes only the staged entries whose key
  has interface number `iface`: it moves those entries out of `self.staged` into
  a temporary map and passes that map to the existing `Store::commit`, so the
  generation, timestamp, sequence and check rules are the ones `commit` uses.
  The other staged entries stay staged.
- `Loopback` and `node::Attachment` forward it (the attachment keeps its
  listener rule: a listener commits nothing).

### `ridl-rt-timed`

- `Timed<I, W>` admits writes only for `I::NUMBER`, so everything it stages is
  under one interface. It keeps the default (`commit`), which is correct for it.
  The rustdoc of `Timed` notes this in one sentence. Nested instances under the
  timed bind stay out of scope (driftsys/ridl#1528).

### `ridl-rt-conformance`

- A new contract test in `signals.rs`, added to the `suite!` list:
  `a_commit_of_one_interface_leaves_another_interface_staged`. It stages one
  value under two interface numbers, calls `commit_interface` for the first,
  checks the first reads live and the second still reads as before, then calls
  `commit` and checks the second is published. The suite's existing interface
  number is one; the test uses a second number the factory's runtime accepts
  (the implementer checks what the loopback factory admits and documents the
  requirement on `Factory` if the factory must declare the second interface).

### `ridl-backend-rust`

- A nested instance's publisher view (the nested interface's own `Publisher`
  over `Borrowed`) calls `commit_interface(self.iface)` in its `commit`, in
  place of `commit()`. A top-level `Publisher` has `iface == I::NUMBER`; it
  keeps `commit()`, so its behaviour is unchanged. The implementer decides
  whether one emitted body serves both (for example a crate-visible flag set by
  the nested constructor) or the view emits its own body, and records the call
  in the plan's ledger.
- The outer `Publisher` implements `ridl_rt::face::Publish` (its `commit`, which
  publishes everything) when the outer interface has a signal or any nested
  member's interface has a signal. Its `invalidate_<signal>` methods stay as
  today: one per signal of its own.
- The rustdoc the generator writes (`ViewOf::Publisher` in
  `crates/ridl-backend-rust/src/face.rs`) changes from "the views of one face
  share its commit" to: a commit through a view publishes the values staged
  under that instance; the publisher's `commit` publishes every value staged
  through it and through each of its views.
- Snapshot updates for the nested fixtures, and the generated nested-face corpus
  crate (`just demo`, `just compat-check`).

### Tests

- Loopback: the scenario from #1518 — stage `slots(0).level(10)` and
  `slots(2).level(30)`, commit only the first view: the first reads 10, the
  second reads its earlier value; then the outer `commit` publishes the second.
- The face-wide commit: an outer interface with no signal of its own and a
  nested member with signals gets `commit`, and it publishes every instance in
  one generation per interface with one stamp.
- `ridl-rt`: `Borrowed` and `&mut P` forward `commit_interface` (a recording
  double; the existing `borrowed_port.rs` and `port_forwarding.rs` doubles).
- Each test must fail when its behaviour is reverted (the reviewers mutate).

### Documents

- The language reference §11 (around "The Rust face does not give an instance
  its own `commit` yet") and §14.1: remove the "not yet" sentences.
- ADR-0038: a dated amendment (the views no longer share a commit; the outer
  `commit` is face-wide; `SignalWriter::commit_interface`).
- ADR-0021: a dated amendment for the new provided method (it owns the `ridl-rt`
  0.1 API).
- `docs/book/nested-members.md` and `docs/design/interaction-face.md`: replace
  the shared-commit text.
- `freeze/`: the `runtime-crates` row compares with `cargo semver-checks`; a
  provided trait method is a minor change and must pass. If it does not, stop
  and report: the owner decides on a break.

## Left to the builder

- Whether the view's `commit` body is shared with the top-level `Publisher` or
  emitted separately.
- The exact interface number the conformance test uses, and whether `Factory`
  needs a note.
- Test names, file placement, and how to split the work into tasks.

# Architecture Decision Records

An entry marked `_Proposed._` has that status in its own `## Status`; every
other entry below is Accepted.

- **ADR-0002 — Module system.** `package` / `import` / `as` / `internal`, the
  manifest, lockfile, and resolver. Amended 2026-10-04 by the lint foundation
  design (ADR-0024): §4 gains the `[lints]` table, which both manifest kinds
  accept, and its resolution order. Amended 2026-10-04 by the doc comments
  record (ADR-0026): §4 gains root discovery, so an entry inside a workspace
  member loads the member's workspace. Amended 2026-10-09 by the
  catalog-per-unit design: §1 gains the unit, a manifest and the tree of source
  packages below it, and a source package belongs to one unit (MANI-014); §4
  refuses a `ridl.toml` inside a unit's tree (MANI-013). Amended 2026-10-10 by
  the on-request encodings design (driftsys/ridl#801): §4 gains the
  `[backend.<name>]` tables with the `encodings` key (MANI-015, MANI-016).
  Amended 2026-10-13 by `ridl vendor`: §7 gains the `vendor/` directory at the
  manifest root, its read order, and `ridl vendor` with its `--check` flag
  (MANI-017, MANI-018, MANI-109, MANI-110). Amended 2026-11-18 by ADR-0034
  decision 6: §1 refuses two directories of one unit that give one package name
  (MANI-023).
- **ADR-0004 — Implementation sequencing and stack.** _Proposed._ The build
  order and technology choices (companion to the roadmap). Amended 2026-08-03:
  uxdl retires as an epic (ADR-0012), rsdl runs ahead of rmdl's runtime, rmdl
  splits into a language half and a compute-runtime half, and the V1/V2 split
  becomes V1/V2/V3. Amended 2026-09-12: §1's sequencing and the V1/V2 release
  definitions are superseded by the roadmap's two steps.
- **ADR-0005 — Agent enablement.** _Accepted 2026-11-22._ Enabling AI agents to
  author and evolve RIDL. Amended 2026-10-03 by the workspace-aware MCP tools
  (ADR-0025): the minimum tool table names workspace paths and adds
  `ridl_references` and `ridl_dependencies`, and §7 adds the MCP tool surface as
  a fourth contract surface. Amended 2026-11-11: the skill is `SKILL.md` and
  `RULES.md` only, because a pilot eval did not show that per-language
  references help. Amended 2026-11-19 by ADR-0035: the skill is written by hand,
  the unit an agent writes is a workspace, and the evals run on demand, not in
  CI.
- **ADR-0006 — Walking-skeleton execution.** E0-scoped execution decisions
  (workspace layout, protox, deferred crates.io reservation).
- **ADR-0007 — Epic E1 execution.** E1-scoped execution decisions (ungrammar
  tooling, diagnostic namespaces, corpus layout, `ridl-sem` split, IR exactness,
  scope cuts). Decision 17, added at epic close-out when gardening reconciled
  the plan's data model against the merged code, makes the imports data model
  per-package rather than workspace-flat.
- **ADR-0008 — Epic E2 execution.** E2-scoped execution decisions (general-form
  authority for the interaction surface, IR v2 placement, the TypeScript second
  backend, `ridl diff` placement and its classifier rules, the `RIDL-`
  diagnostic allocations, a later amendment, decision 15, and six close-out
  amendments, decisions 16 to 21). Decision 14 amended 2026-09-30 from
  driftsys/ridl#598: an appended non-optional struct field is breaking unless
  its type is a scalar, enum or enum set that allows the value 0. A type the
  diff cannot resolve is reported as breaking. Decision 14 amended 2026-11-09:
  scalar widening is compatible only for a reached type the consumer exclusively
  sends; received, both-direction and unreached types are breaking. Per-side
  remote contexts report scalar constraint changes at consumer interaction
  paths. Amended 2026-11-18 by ADR-0034: RIDL-142, which decision 21 reserved,
  is minted for a service name that is not one `CamelCase_id`, and RIDL-140 is
  retired. Decision 20 extended 2026-12-23: a duplicate `reserved` entry of an
  interface body or an inline shape draws TYPL-211. Decision 14 amended
  2027-01-01 makes a change of binding in a resolved contract clause breaking.
- **ADR-0009 — Toolchain pin and gate parity.** The pinned Rust toolchain, the
  justfile as the single definition of every gate command, and what happens when
  a tool the gate needs is absent. Not epic-scoped: it binds every contributor.
  Amended 2026-09-12 for the markdownlint-cli retirement (decisions 5, 9, 10,
  and 12, and two accepted consequences); amended 2026-09-14 for the first
  toolchain bump (decisions 1 and 11) and for `ridl-rt`'s edition 2021 (decision
  4).
- **ADR-0010 — CLI conventions.** The exit-code taxonomy (0/1/2) across
  `ridl`/`ridlc`, which clig.dev guidance applies and which does not (the
  `diff(1)`/`grep(1)` precedent for a verdict-carrying exit 1, not clig), and
  the fail-closed rule `ridl fmt` was brought into line with. Not epic-scoped:
  it binds the CLI contract for every future subcommand. Amended 2026-10-04 by
  the lint foundation design (ADR-0024): decision 1 states that a lint raised to
  `deny` exits 1 in `ridl check`, `ridl build`, `ridlc check` and `ridlc build`,
  and that of the other subcommands only the `ridl lsp` and `ridl mcp` servers
  apply lint levels, with no effect on their exit code. Amended 2026-10-04
  (#708): decision 8 and the two passages that repeat it, which gave the version
  as `0.0.0`, now carry an amendment note that states what `--version` prints as
  built. Amended 2026-10-10: decision 1 gained a row for `ridl init` and
  `ridl new`. Amended 2026-12-26 (#1577): exit 2 includes a named file whose
  extension is not `.typl`, `.ridl` or `.rsdl`.

- **ADR-0011 — The provisioned-constant keyword.** ridl's `final` renamed to
  `fixed`, so both ridl and uxdl spell one concept one way; `final` removed from
  the reserved-word registry. Records the rejected candidates, the IR
  field-number invariant, and the diagnostic-code invariant. Not epic-scoped: it
  binds the language surface until superseded, and it supersedes ADR-0008
  decision 5.

- **ADR-0012 — The interaction boundary model.** Retires uxdl as a family member
  and gives ridl a boundary model instead: five interaction families (`dispatch`
  `presentation` `intent` `acquisition` `control`), the four correspondence
  obligations they carry, keyword spellings per family, and extensions that are
  spelling tables plus backends with no grammar, no IR nodes, and no semantics
  of their own. Promotes the attribute registry from an open question to a
  precondition and requires fail-closed diff classification. Not implemented:
  epic E3 is re-cut against it as the boundary-model core, and the domain
  spellings are descoped to E7. Not epic-scoped: it binds the language surface
  until superseded. Amended twice on 2026-08-03: metrology anchoring
  cross-checks the four obligations against the International Vocabulary of
  Metrology with no decision change, and the `.rxdl` profile is given decision
  7's extensions, absorbing both the layer and the domain readings of the
  wildcard. Amended 2026-10-11: the domain spellings are not reserved words — a
  spelling is a keyword only as the first token of an interface member, in a
  profile that implements it (the member-start rule), and the retired uxdl words
  leave the implemented registry.

- **ADR-0013 — Codegen backend scope.** _Proposed._ Classifies a backend by what
  its target can faithfully represent: a **wire** backend (proto3, FlatBuffers,
  and the remaining typl Appendix D targets) emits the typl surface plus an
  interaction identity table and no interaction face, because it cannot express
  ridl §4.4 last-value, §4.5 provenance, or the §3.1 envelope; a **language**
  backend emits source. Also fixes which width layer each class reads, rules
  typl constants out of a wire schema, and makes typl §17.11 a precondition for
  FlatBuffers. Decision 7 adds field absence: `?` is declared once and realised
  per target — structurally where the target can, in-band from a value the range
  does not use where it cannot, never surfaced to consumers. Not epic-scoped: it
  binds every backend the workspace grows. Amended 2026-08-08 when the proto3
  backend shipped, so decision 2's two tiers are no longer unimplemented;
  amended 2026-08-09 when the FlatBuffers backend shipped, closing decision 6's
  precondition by decision; amended 2026-09-12, changing the shape of decision
  1's target list so a language backend need not live in this workspace.
  Decision 2's conflict with ADR-0016 decision 10 over the `service` block is
  resolved by ADR-0018 decision 18: decision 2 holds with its scope made
  explicit, and decision 10 holds unqualified. Amended 2026-10-12: decision 8
  has a language backend emit a constructor that checks a type's range, step and
  length bounds, which a wire backend does not, and settles open item 1 with
  ADR-0018 decision 15. Amended 2026-11-18: decision 8 uses normalised I-Regexp
  patterns with whole-value matching in the checker, Rust output and TypeScript
  output, with the `u` flag in TypeScript.

- **ADR-0014 — IR encodings.** Decision 16 (amended 2026-11-11) requires
  declared live enum values to fit int32, reports TYPL-225 otherwise, and leaves
  enumsets unchanged. Canonical protobuf JSON replaces the `serde` rendering on
  every surface — artifacts, baselines, and goldens — because the rendering that
  shipped is serde's view of the generated Rust structs and no conformant
  protobuf parser can read it. Adds prototext and binary emits, fixes the
  canonical-form policy E4.5 cites — canonical protobuf JSON is canonical,
  binary and prototext are derived, prototext is for inspection (decision 9 as
  amended 2026-09-22; it named binary canonical until a measurement showed that
  binary cannot read back every package the front end admits, and the policy is
  now written out in the IR specification) — and makes the `ridl.std` emit
  filter an exhaustive classification. Supersedes the rendering clause of
  ADR-0004 §4. Not epic-scoped: it binds the artifact every future backend
  consumes. Three amendments came out of implementation: decision 12 retracts
  the infallible serialization return, decision 13 contains the prototext
  reader, and decision 14 moves JSON off `prost-reflect` onto `pbjson`-generated
  impls so the interchange artifact carries no recursion ceiling. Decision 14 is
  further corrected 2026-09-22, in place, on two facts it stated wrongly. The
  descriptor pool now serves prototext alone. Decision 15 (amended 2026-10-04)
  takes the catalog hash over the protobuf binary of a reduced unit, not over
  the canonical JSON, follows a constant's value only when the whole value is a
  name (amended 2026-12-28), states the determinism rule for that binary, and
  pins the corpus package's hash with a golden test in the gate; the 2026-10-09
  amendment makes the hashed input one unit, with interfaces under catalog names
  and reached declarations under full canonical names. A second 2026-10-09
  amendment of decision 15 adds the compatible catalogs: the descriptor and the
  codegen model carry the earlier hashes `ridl diff` judged compatible, recorded
  by `ridl baseline` and emitted by `ridl build`, and a provider accepts an
  `attach` naming one of them (frame specification §6.1). The 2026-10-10
  amendment carries the chain when the catalog hash equals the newest published
  hash. The 2026-11-03 amendment limits that exception: a proved podbuf break
  restarts the affected chain even at an unchanged hash.
  [ADR-0031](ADR-0031-podbuf-projection-rules.md) decision 13 owns the remote
  evidence rule; the [CLI reference](../book/cli-reference.md#ridl-baseline)
  owns the recovery procedure for affected units. The 2026-12-29 amendment to
  decision 15 clarifies when the IR keeps a constant's written reference. The
  catalog hash rule is unchanged. The 2026-12-31 amendment to decision 15 adds a
  hash for each interface, in the codegen model and the catalog descriptor.
  Amended 2026-12-31, decision 15: compatible changes must compose to carry a
  changed catalog's history. Opening an enum or enum set, or lowering the count
  of a nested member, restarts the affected chain when the catalog hash changes.
  A rule-marker comment identifies histories judged for all supported encodings,
  and an unmarked history contributes only its head. Amended 2027-01-01,
  decision 15: a remote struct held inline that became another kind of
  declaration restarts the chain. Decision 15 amended 2027-01-01 follows
  resolved clause names in both hashes and preserves the text rule for earlier
  snapshots. Amended 2027-01-02, decision 15: both artifacts also carry the
  compatible earlier hashes of each interface.

- **ADR-0015 — QoS absorption, RPC bounds, and the interface as the unit.** ridl
  expresses QoS as semantic obligation, never as a transport knob, so it
  _absorbs_ QoS rather than excluding it. `command` and `query` gain the range
  form of the §9 timing annotation — `min` is a call throttle, `max` a response
  bound — warned and given a default response bound (RIDL-112), with a diff
  category of its own because `min`'s direction inverts on an RPC. States the
  coherence rule at the interface grain, makes a provided interface the
  generation unit, and lifts the one-interface restriction on `service` so that
  grain is real: a comma-separated shape list, per-interface ordinals keyed by
  name, flat addressing preserved, five diagnostics (RIDL-144 to RIDL-148), and
  five diff categories. Not epic-scoped: it binds the language surface until
  superseded. Two amendments came out of implementation review rather than
  design: ADR-0014 decision 12 retracts that record's infallible serialization
  return, and decision 24 here requires an interface name to be unique across a
  service's shapes, live or retired, and makes a retargeted slot breaking.
  Amended in place on 2026-09-15 by the lock design (rsdl decision D-7): an
  interface's number comes from its unit's `interfaces.lock`, the list is a set
  with no tombstone, the ordinal spaces are keyed on (unit, interface number),
  RIDL-146 to RIDL-148 are retired, and the five slot categories are replaced by
  `ServiceInterfaceAdded` and `ServiceInterfaceRemoved` (decisions 12, 15, 17,
  18, 19, 20 and 24, each dated); decisions 9 and 10 each gain a further dated
  paragraph following this record's citations into the rsdl reference v0.2.0
  (rewritten 2026-09-13), which renumbered the sections they name and reserved
  two of the codes. Amended again 2026-09-16: decision 9's coherence group is
  corrected to be the provided interface, identified by its number in the unit's
  `interfaces.lock` rather than by the interface name. Amended 2026-11-18 by
  ADR-0034: decisions 12 and 14 name a service with one `CamelCase_id`, decision
  15's `service:` key holds the global name, and decision 16's address is
  `package.Name.member`. Amended 2026-11-28 by ADR-0037: decision 16's address
  gains a path below the interface, and decision 17's allocation rule gains the
  instance case.

- **ADR-0016 — Schema projection and the pinned name transform.** The four
  properties every projection from IR identity to a target's namespace must
  satisfy, with injectivity restated as a checked property of the package
  (RIDL-149) because no case-folding transform can carry it; the pinned
  `snake_case` algorithm — `c_header.rs`'s, reversing the design note's choice
  on measured evidence — public in `ridl-ir`, with both backend copies deleted;
  the check in `ridl-sem`, over interaction members and parameters. Ratifies the
  schema-projection note and corrects three of its statements. Not epic-scoped:
  it binds every backend that projects. Amended 2026-08-08: decision 6's
  totality property extends from numbers to names, recorded as a backend
  obligation in ADR-0017 decision 4 rather than here. Amended 2026-09-20:
  `camel_case` joins the pinned transforms of decision 2, moved into `ridl-ir`
  beside `snake_case` with the backend copy deleted, and union arms join the
  checked namespaces of decision 4, checked under both transforms because the
  two collision sets are incomparable. Amended 2026-09-26 (driftsys/ridl#506):
  `pascal_case`, the composition `camel_case(snake_case(name))`, joins the
  pinned transforms and spells the Rust backend's enum variants (`CHECK_ENGINE`
  becomes `CheckEngine`), and an enum's values join RIDL-149's checked
  namespaces under `pascal_case` alone, because its collision set contains
  `snake_case`'s. Amended 2026-09-29 (the
  [generated-name collision design](../technotes/rust-backend-name-collisions.md)):
  a collision is the language's only when every backend that projects the names
  meets it; every other collision is one target's, and its backend removes it by
  changing a name it chose or by refusing the package with both sources named.
  TYPL-215 covers a tuple's fields; the `snake_case` and `camel_case` collisions
  of driftsys/ridl#449, #453 and #455 are the Rust backend's, and its claim
  tables refuse them at `ridl build`. Amended 2026-09-30 (driftsys/ridl#416):
  the rule reaches the crate module tree, so a type named like its child package
  is written through the hidden `__ridl_package` module and not refused.

- **ADR-0017 — The proto3 projection.** The rules the first wire backend needed
  that no earlier record supplied: how a foreign reference projects, where
  constraint information goes, and totality over names as well as over field
  numbers. Its decision 1 fixes `generate_with` as the API every later wire
  backend inherits. Decisions 1 and 4 bind every backend that projects onto a
  namespaced target and are not proto3-scoped; decision 3 is proto3-scoped. Read
  decision 1 before writing another wire backend. Amended 2026-10-12, adding
  decisions 6 to 8 from the review of the emitted mapping before 0.10 freezes
  it: a named scalar, an enum and an enum set are rooted in
  `message <Name>Box { <type> value = 1; }`, an optional tuple field takes
  `optional`, and a bare `integer` projects to `sint64`. Amended 2026-10-20 on
  decision 7: the proto3 payload codec is built and refuses an optional array
  element and an optional map value, as decision 7 said it would. Amended
  2026-11-04, adding decision 9 from driftsys/ridl#1212: an enum-set append that
  changes the proto3 scalar is `proto3_width_change`, breaking under proto3.
  Amended 2026-11-04 on decision 9 from driftsys/ridl#1211: remote integer
  changes through an import pin are reported at the surviving consumer path.
  Amended 2026-11-10 on decision 4 from driftsys/ridl#1215: struct field getters
  and derived `has_` and `_size` accessors are checked for C++ name collisions
  after the pinned name transform and keyword escaping. Amended 2026-12-23 on
  decision 4 from driftsys/ridl#997: a Rust build with `proto3` refuses the same
  name collisions as the proto backend, with its message unless the Rust backend
  meets another refusal first, as when the generated Rust names collide too.
  Amended 2026-12-23 on decision 4: two fields of one message with one default
  JSON name, a message that names a type by the name of the entry message of one
  of its map fields, and two values of one enum that `protoc` compares as one
  name are refused. Amended 2026-12-23 on decision 9 from driftsys/ridl#1291: an
  append made in the change that opens an enum set is a strict append and draws
  no width line.

- **ADR-0018 — The runtime core, two encodings, and what the backends emit.**
  _Proposed._ Retracts the interaction layer the language backends shipped and
  restores it as a later phase, retires the extern-C face, fixes the payload
  encodings, moves the store and the dispatcher into Epic 11, and resolves the
  service-block conflict between ADR-0013 decision 2 and ADR-0016 decision 10.
  Not epic-scoped: it binds every backend and the runtime. Amended 2026-09-12 on
  decisions 3, 6, 15, 16 and 17, and on the name `ridl-rt`, which now belongs to
  the library rather than to the engine; decisions 3, 6 and 15 rest on ADR-0020,
  and decisions 16 and 17 on the re-scope's other decisions. Amended 2026-10-10
  on decisions 4, 5 and 15: the Rust codec is requested by the manifest's
  `[backend.rust] encodings`, not by a flag, and a build that names no encoding
  emits the domain types only. Amended 2026-10-12 on decision 15: the generated
  face takes its encoding from its port type (`port::Encoded`, `P::Encoding`),
  carries the size and payload bounds as generated `where` clauses, and gains no
  type parameter. Amended 2026-10-20 on decision 4 and open item 3: the proto3
  codec's byte-level conformance is checked against `prost` generated through
  `protox`, not `protoc`, and the generated Rust codec skips and drops unknown
  fields. Amended 2026-10-23 on decision 13: the domain-mediated path ships as
  `ridl_rt::payload::transcode`, and `[backend.rust] transcode = true` makes the
  backend generate `transcode_<s>_to_<d>` functions (MANI-020).

- **ADR-0019 — The FlatBuffers projection.** Seven rules the second wire backend
  needed: a union isolated in a wrapper table, a non-table union arm boxed,
  every typl struct a `table`, a map with no `(key)`, the target's own name
  scopes, `= null` on a field whose enum declares no zero member, and a name
  that reaches a word the validity oracle reserves emitted as it stands. All
  seven are FlatBuffers-scoped; none binds another backend. Amended 2026-09-21,
  adding decision 8, the root rule: every declaration has a root table, and a
  named scalar, an enum, and an enum set are rooted in
  `table <Name>Box { value: … (id: 0); }`. Decision 8 is FlatBuffers-scoped like
  the other seven. Amended 2026-09-29, adding decision 9 from driftsys/ridl#472:
  an optional table field that holds a scalar or an enum takes `= null`, so a
  present 0 survives a round trip through another implementation. Amended
  2026-09-30 from driftsys/ridl#598: decision 3's premise that every struct
  field append is compatible is qualified, and its rule does not change. Amended
  2026-10-12: the `.proto` and `.fbs` mapping both backends emit is reviewed and
  frozen for 0.10; the status lists the review's rulings, and the FlatBuffers
  decisions do not change. Amended 2026-10-20: review rulings 6, 7 and 18 are
  discharged by the proto3 codec, and ruling 14 is out of date since
  driftsys/ridl#713. Amended 2026-11-03, adding decision 10 from
  driftsys/ridl#1120: an append that changes the FlatBuffers integer of an enum
  set is `flatbuffers_width_change`, breaking under FlatBuffers. Amended
  2026-11-04 on decision 10 from driftsys/ridl#1211: remote integer changes
  through an import pin are reported at the surviving consumer path. Amended
  2026-11-11 from driftsys/ridl#1020: every enum is a fixed `int` (int32), so an
  enum append never changes the FlatBuffers integer. Amended 2026-12-23 on
  decision 10 from driftsys/ridl#1291: an append made in the change that opens
  an enum set is a strict append and draws no width line.

- **ADR-0020 — The third payload encoding, the runtime layering, and the codegen
  plugin system.** _Proposed._ `podbuf` joins proto3 and FlatBuffers as a
  payload encoding, and the encoding matrix settles the codec-in-wasm boundary
  as FlatBuffers; `ridl-rt` is one `no_std` crate with one cargo feature per
  encoding (a fourth, non-encoding feature `std` is ADR-0021 decision 8's
  2026-09-26 amendment), with the runtimes and the transports outside it in both
  Rust and TypeScript; and a backend becomes an executable over
  `generate(CodegenRequest) -> CodegenResponse`, fed by a lowering step that
  derives the shared semantics once in the compiler. Not epic-scoped: it binds
  every backend this workspace or the ecosystem grows, and the runtime material
  in every language. Amends ADR-0018 decisions 3, 6 and 15, ADR-0013's target
  list, and ADR-0007 decision 13 — the last of those is the only amendment in
  the set that changes shipped code, because the Rust backend emits `#[repr(C)]`
  on fixed-layout structs today. Amended 2026-09-22: decision 11's parity test
  runs over the in-tree Rust backend rather than TypeScript, since Kotlin now
  precedes TypeScript in the sequence; decisions 8, 9, 10 and 12 are unchanged.
  Amended again the same day, when stage P4 ported the Rust backend: the Rust
  parity test now exists, in `crates/ridlc-gen-rust/tests/parity.rs`, and the
  `ridlc-gen-model` one stays beside it. Amended 2026-10-03: the FlatBuffers
  runtime decision 5 permits `ridl-rt` cannot be planus; the toolchain may
  depend on planus, and `ridl-rt` and every generated package must not. Amended
  2026-10-10 on decisions 5 and 9: `contract` loses `EncodedSizes` and `Unsized`
  and gains `Sizes<E>`, `Payload<E>` gains `Buffer`, `port` gains `Encoded`, a
  generated package enables one `ridl-rt` feature per named encoding, and the
  request carries the `encodings` option. Amended 2026-10-24 on decision 6:
  `ridl-transport-ws` gains the optional `descriptor` feature, off by default,
  which adds `ridl-descriptor` with its default features off
  (driftsys/ridl#985); amended again the same day: the feature has no minimum
  Rust version of its own (driftsys/ridl#1047). Amended 2026-11-12 on decisions
  6 and 7: `@driftsys/ridl-runtime` names the consumer port interfaces `Caller`,
  `SignalReader`, `EventSource` and `StreamCaller`,
  `@driftsys/ridl-transport-ws` implements them and depends on the runtime, and
  the generated TypeScript module holds a client class for each interface with a
  member that has a method (driftsys/ridl#1262). Amended 2026-11-29 on decision
  6: `ridl-rt-timed` is the layer above the port traits for the timing contract
  of signals and events, on the provider side and the consumer side; its `tokio`
  feature is off by default. Amended 2026-11-30: its `tokio` feature also
  depends on `futures-core`.

- **ADR-0021 — The `ridl-rt` 0.1 API: identity, the proof type, the port
  dispositions, and the release policy.** Fixes what the earlier records left
  open once the crate had to compile: `InterfaceNo` scoped by catalog and its
  width, `CatalogHash` as `[u8; 32]` SHA-256, a port checked against one catalog
  at construction, a failed `require`/`ensure` clause carrying no value, the
  driftsys/ridl#308 and #309 dispositions, the sealed `Encoding` and
  private-field `Ref` proof type, and what counts as a breaking `ridl-rt`
  change. Its 2026-09-20 amendment adds decisions 11 and 12: every port trait is
  implemented for `&mut P`, and the `&self`-only traits also for `&P`; and a
  runtime presents one handle per port role, with an aggregate handle for a face
  that needs several, while the crate itself adds no `Send` or `Sync` bound. Its
  2026-09-26 amendment adds decisions 13 to 18: the `Wakeable` port extension
  and its `Interest` keys, `Transport::Busy` crossing the frame, the `correlate`
  module, `ClientError` and `ProviderError`, the E11.19 helpers ratified in
  place, and the one 0.x minor that carries E11.16 to E11.19; it also folds
  decision 8, corrects decision 11, and records open questions 5 and 6. Its
  2026-09-28 amendment adds `task::flag_waker` to decision 8, for a frame loop
  that polls again when the future woke itself; a second amendment the same day
  amends decision 5 in place: `ReadError::ShortClaim` reports the id of a claim
  whose arguments do not fit the buffer, so the generated `serve` settles it
  `Transport::Corrupt` instead of ending (driftsys/ridl#569). Story E11.16's
  re-land (driftsys/ridl#551) amended decision 5 in place (a dropped handler's
  unsettled claim is returned and presented again) and decision 13 in place (one
  waker per kind of key; a same-task registration is a refresh). A third
  2026-09-28 amendment adds decision 19, and a 2026-09-29 amendment adds
  decision 20: `payload::View`, the trait a generated view implements so that
  its `bytes` is a trait method and a field accessor of that name does not meet
  it (driftsys/ridl#587), to be released as 0.5.0. Decision 19 is the `face`
  module, the four traits a generated face implements for its fixed methods
  (`Bind`, `Events`, `Publish`, and `Timeout` under `std`), released as 0.4.0
  because the backend change that needs them breaks the generated API. Binds
  every consumer of `ridl-rt`: the Rust codegen, the two runtimes, and the ridl
  reference finalization pass (story E14.2). The two reference sentences it gave
  that pass for #308 and #309 are in the reference since driftsys/ridl#544,
  which aligned it with the frame specification. A 2026-10-06 amendment adds
  decision 21: `ridl_rt::trace`, whose `TraceContext` is passed as the last
  argument on `Caller::command`, `Caller::query` and `EventSink::raise` and as a
  field on `Claim`, `RawOccurrence` and `ReadError::ShortClaim`, under four
  delivery rules, leaving `Envelope` unchanged (driftsys/ridl#752); a breaking
  change to be released with the workspace as 0.6.0. A 2026-10-07 amendment adds
  decision 22: under the `std` feature, `trace::Propagation`, `AlreadySet`,
  `set_propagation` and `propagation`, the application's hook for the trace
  context, called by no generated code yet (driftsys/ridl#754). Its 2026-10-10
  amendment, on decisions 10, 11, 17 and 19, moves the sizes a generated crate
  holds to the per-encoding table `contract::Sizes<E>`, gives each payload its
  own buffer and adds `port::Encoded`; a breaking change that ships in `ridl-rt`
  0.9.0, the next release; a 2026-11-22 note records that the generated face now
  requires `Encoded` and that this bound and the new type parameter of
  `ridl-loopback` are a second break, shipped in 0.10.0. Its 2026-10-12
  amendment, on decision 11, adds the forwarding impl of `Encoded` for `&P`, a
  breaking change for a crate that implemented `Encoded` for a shared reference
  to a type that itself implements `Encoded` (driftsys/ridl#855). Its 2026-10-20
  amendment, on decisions 8 and 10 and open item 3, records the proto3 codec's
  additive items: the `proto3` module and the `Malformed` variants `Varint`,
  `WireType` and `Duplicate`; the proto3 view is the verified bytes, and a
  proto3 type with no finite size bound is refused, so `Payload` and `Sizes` do
  not change. Its 2026-11-30 amendment, on decision 1, adds the binds of
  `attach::Component`, which a component's start-up code calls to ask a
  `PortSource` for ports, and the traits `Provides`, `Requires`, `Face`,
  `ProviderFace` and `ConsumerFace`; the caller still chooses the source, and
  `ridl-rt` holds no attach, session or retry abstraction. Its other 2026-11-30
  amendment, on decision 11, adds the port trait `EventRaiseAt`, whose
  `raise_at` takes the raise time of an occurrence, and the variant
  `RaiseError::InvalidStamp` it returns for a stamp later than the runtime's
  clock or earlier than the previous stamp of the same event. Its 2026-12-09
  amendment, on decision 11, adds the provided method `Caller::expire_at`, which
  gives the port the deadline of a sent call; the port owns the expired outcome
  (driftsys/ridl#1514). Its 2026-12-10 amendment, decision 24, adds
  `contract::NestedInstance`, `Interface::NESTED`, `InterfaceUse::instance`,
  `port::Borrowed` and `ReadError::Borrowed` for nested interface instances
  (ADR-0038). Its 2026-12-12 amendment of decision 11 adds the provided method
  `SignalWriter::commit_interface`, which publishes the changes staged under one
  interface and leaves the rest staged (driftsys/ridl#1518). Its 2026-12-16
  amendment of decision 11 adds the provided method `SignalReader::tolerance`,
  which reports the tolerance a port applies to the staleness bound of a signal
  (driftsys/ridl#1533). Its 2026-12-19 amendment, decision 24, adds
  `contract::NestedMember` and `contract::Instance<N>`, the typed handle of one
  instance of a nested member (driftsys/ridl#1538). Its 2026-12-22 amendment, on
  decision 8, records that a generated package with a stream member or an upload
  needs an allocator for its server face (driftsys/ridl#1554). Its 2026-12-23
  amendment, on decision 12, records that a participant is not excluded from
  what it sends, also over two separate port values of one attached instance. A
  2027-01-01 amendment of decisions 2, 3, 10 and 11 adds `Interface::HASH`,
  `PortSource::consumer_for` and `port::ScopedPort`, a port restricted to one
  side of one interface.

- **ADR-0022 — The rsdl system in the IR.** Where the lowered rsdl system lives
  and what carries it: a `System` message in `system.proto`, its own artifact
  beside the package IR, named `<pkg.Name>.system.{json,txtpb,binpb}` and
  written by the three IR dump emits. Also which facts of rsdl §13 the IR states
  and which it does not (`tier` and `deprecated` are not lowered; producers are
  stated once for the closure; a `reserved` tombstone has no route; the catalog
  hash is embedded by the driver, never computed by the lowering, since story
  E6.17), that `ridl build` writes every artifact when the only errors are
  RSDL-7xx and still exits 1, and that `ridl diff` lists system changes only
  when both sides are source trees: placement and composition changes with no
  verdict, and a changed locked instance number as breaking (amended
  2026-11-02). A region is the catalog of a unit, not of a source package
  (amended 2026-10-09). The codegen request's deployment section and the
  deployment descriptor file are the two emitters over `System` (decisions 11
  and 12, amended 2026-11-02); the descriptor also lists the instances of nested
  interface members (amended 2026-12-17). Binds the IR every later consumer
  reads, the `ridl build` contract, and `ridl diff`.

- **ADR-0023 — The generated interaction face: entry point, clause translator,
  and call signatures.** Six decisions: four taken while implementing story
  E11.13, the in-process MVP of the face ADR-0018 decision 15 restores, one
  added by the 2026-09-20 amendment, and one by the 2026-09-26 amendment — an
  async `Client` and a blocking `Client` per interface returning `ClientError`,
  `serve` in both forms, and the poll face `pub(crate)`, which supersedes
  decision 4 for the public surface. The Rust backend's contract-clause
  translator renders the boolean operators and the comparisons of the checked
  expression tree (since the 2027-01-01 amendment; one comparison before) and
  refuses every other form in a clause that a generated method evaluates, with a
  `GenerateError` (the book lists the clauses that no method evaluates); the
  face is emitted from a companion entry point (`generate_face`, since the
  2026-10-10 amendment `generate_face_with` with an `encodings` list), while
  `generate` stays exactly what it emitted before this story, following the
  precedent ADR-0017 decision 1 set; a `Provider` method takes its argument by
  reference, superseding the M1 design's by-value example, which cannot compile;
  and a consumer-side send returns a correlation on success and `SendError` on
  failure — the face's internal method since the 2026-09-26 amendment, whose
  decision 6 gives the public call — closing a gap that design left open. The
  2026-09-20 amendment makes that success half the call's own `Copy` correlation
  newtype, one per command and per query, so a query's correlation cannot be
  passed to an `ack`; and its decision 5 has a face hold its port by value, with
  no lifetime parameter. The 2026-09-28 amendment bounds one poll of `serve` to
  32 claims, after which the future wakes itself and is `Pending`; a frame loop
  polls with `ridl_rt::task::flag_waker` to poll again in the same frame. A
  second 2026-09-28 amendment adds decision 7: the face's fixed methods — `new`,
  `next_event`, `commit`, `with_timeout`, `set_timeout` — are methods of the
  four `ridl_rt::face` traits (`Bind`, `Events`, `Publish`, `Timeout`), the
  derived `subscribe_<event>` and `invalidate_<signal>` are methods of two
  traits generated inside each interface module (`Subscribe`, `Invalidate`), and
  the member methods stay inherent, so a member may carry any of those names; a
  generated `prelude` per interface puts the traits in scope with one `use`
  line, and on a real collision the consumer writes the trait's path
  (`<Client<_> as Bind>::new(port)`). The 2026-10-04 amendment adds decision 8:
  `Bind::new` and `serve` compare the port's catalog with the interface's
  `CATALOG` once, at the binding, and panic on a mismatch. A 2026-10-06
  amendment records that the emitted client methods and event raise pass `None`
  as the trace context (driftsys/ridl#752, #754). Binds every later story that
  extends the Rust backend's interaction face, until superseded: E5.1, Epic 10,
  and any later language backend that follows this precedent. Its 2026-10-10
  amendment, on decisions 2, 6 and 7, emits the face only when the manifest's
  `[backend.rust] encodings` names `flatbuffers` and reads every buffer from
  `Payload::BUFFER` or `Sizes<FlatBuffers>`. A 2026-10-12 amendment, on
  decisions 6 and 7, has the face read its encoding from its port: `Client<P>`,
  `blocking::Client<P>`, `Publisher<W>`, `serve` and `Serve` bound their port
  parameter on `port::Encoded`, every impl and function carries the generated
  `where` clause over `P::Encoding`, and the face names no encoding. A
  2026-12-09 amendment, on decision 6, has a sent call resolve only to the
  outcome its port returns: the face keeps the deadline of the unsent phase and
  hands the deadline of a sent call to the port with `Caller::expire_at`
  (driftsys/ridl#1514). The as-built face this record's decisions produced is
  [the interaction-face design record](../design/interaction-face.md).

- **ADR-0024 — The lint registry and levels.** Nineteen decisions: seven agreed
  in the brainstorming session of spec 0, two taken in the design review, seven
  that come partly from the reviewed design (decisions 10, 11 and 12) and partly
  from the stage driver at implementation (the root-scope rule in 10, the source
  of the default level in 12, and 13 to 16; driftsys/ridl#678), and three added
  by the amendment of 2026-10-30, which also changes decision 2 in place (17 to
  19; built by driftsys/ridl#1124). Every Warning and Info catalogue code is a
  lint with a stable kebab-case name, and its catalogue severity is its default
  level unless its row declares `allow` (decisions 1, 8, 12 and 15, as ADR-0026
  amends them); a level (`allow`, `info`, `warn` or `deny`) is set in the
  `[lints]` table of a `ridl.toml`, never on the command line, and a
  `// lint: allow <name> -- <reason>` comment allows a lint on one declaration
  and wins over `[lints]`, with two `info` lints, `unused-lint-directive` and
  `malformed-lint-directive`, for its mistakes (decisions 2, 17 to 19, amended
  2026-10-30); the registry and the one function that applies levels live in
  `ridl-core`, and the entry points that report diagnostics call it —
  `ridl check`, `ridl build`, `ridlc check`, `ridlc build`, the language server
  and the MCP tool `ridl_check` — while `ridl diff`, `ridl test`,
  `ridl baseline`, `ridl lock` and the other MCP tools compile with the
  severities the emit sites chose, so a lint at `deny` never changes whether a
  workspace compiles. Entering at a workspace member loads its workspace and
  reports on the member, so the root's table applies (decision 9, as ADR-0026
  replaces it, #529). A diagnostic takes the levels of the directory that owns
  its file; a file outside the entry point's tree takes the defaults.
  `ridl check --format sarif` writes a SARIF 2.1.0 log with artifact URIs
  relative to the working directory. Amends ADR-0002 §4 and ADR-0010 decision 1
  in place. Amended 2026-10-06 by the workspace design lints record (ADR-0027):
  the default level of a design lint is derived from its precision on the
  evaluation corpus.

- **ADR-0025 — Workspace-aware MCP tools.** Nine decisions: six agreed in the
  brainstorming session of piece 1a, one from the reviewed design, one approved
  amendment, and one that records the contract (driftsys/ridl#668, #677). Each
  tool call loads and checks the workspace from disk behind one `snapshot`
  function and keeps no state, and a real snapshot that takes more than 500 ms
  reopens that; root discovery is the command line's, so a member path loads its
  workspace (ADR-0002 §4, as ADR-0026 amends it, #529); the lookup tools read
  the checked IR and not the language server; `ridl_explain` answers from the
  catalogues and carries no document URL; `ridl_check` has a source mode and a
  path mode; the tools are read-only and offline; unsaved text is applied inside
  the `ridl-core` loader; the review tools count rsdl component uses from the
  lowered system; and the tool names and schemas change only by addition, pinned
  by `tools.json`. Amends ADR-0005 §3 and §7 in place. The as-built description
  is [the MCP workspace tools design record](../design/mcp-workspace-tools.md).
  Amended 2026-10-06 by ADR-0027: a ninth tool, `ridl_metrics`, and the
  dependency edges computed once in `ridlc`. Amended 2026-10-09
  (driftsys/ridl#770): a `.rxdl` or `.rmdl` overlay in a package directory is
  accepted, reported with RIDL-417 and not compiled; a lone `.rxdl` or `.rmdl`
  file in single-file mode is a load error. Amended 2026-12-28
  (driftsys/ridl#1607): for a constant `ridl_references` also reads the syntax
  trees, because the IR names it only where a `matches` clause uses a regex
  constant. Amended 2026-12-30 (driftsys/ridl#1662): the same scan counts enum
  member accesses in contract clauses for an enum target.

- **ADR-0026 — Doc comments.** Ten decisions: six agreed in the brainstorming
  session of spec 2a (design D-1 to D-6), the lint table of the reviewed design,
  and the rulings taken while it was implemented. Every named declaration and
  member is a doc comment carrier, a parameter included, and so is every rsdl
  declaration and body line; a doc comment anywhere else draws TYPL-407. A doc
  is CommonMark, and `[Name]`, ``[`Name`]`` and `[text][Name]` are links that
  resolve in the scope of their file with the rules of a type reference — a
  qualified link reaches any package the current one can depend on without an
  import — and the IR stores each resolved target. The tags are `@see`,
  `@since`, `@deprecated` and `@labels`; the general form's promotion of
  `deprecated` and `labels` to attribute keys is deferred to spec 2b. The doc
  lints are TYPL-401 and TYPL-404 to TYPL-410, `missing-docs` among them, and a
  catalogue row may declare `allow` as its default, which `doc-comment-style`
  does. `ridl_ir::rules` extracts the rules an editor hover shows, in a
  provisional shape. An entry inside a workspace member loads the member's
  workspace for every entry point (#529). Amends ADR-0002 §4, ADR-0024 decisions
  1, 8, 12 and 15 and ADR-0025 decision 2 in place, and replaces ADR-0024
  decision 9. Amended 2026-10-11 by ADR-0028: the §4.7 promotion is declined
  (decision 4), and the codegen model carries the doc links, `see`, `since` and
  the rules, whose shape is no longer provisional (decisions 6 and 9).

- **ADR-0027 — Workspace design lints.** Twelve decisions: the design's D-1 to
  D-9, agreed in the brainstorming session of piece 1b, its placement and code
  rules, and the outcome of the calibration that Sebastien approved
  (driftsys/ridl#694, #707, #712). The design lints run in one pass in `ridlc`
  over the whole checked workspace, before lint levels apply, and the language
  server runs the same pass on unsaved text; the package dependency edges are
  computed once in `ridlc::deps`. A design lint's default level comes from its
  precision on a public corpus ported into `evals/` (ROS 2, MAVLink and COVESA
  VSS subsets): at least 80 % is `warn`, 50 % to 80 % is `info`, below 50 % does
  not ship, and fewer than ten findings caps it at `info`; a threshold is the
  least strict constant that meets the level and is not configurable. Labels are
  double-blind and adjudicated by the maintainer; recall against review rubrics
  written before the checks ran is reported, never gated; a test pins the
  findings per lint per corpus workspace. `ridl_metrics` reports package
  coupling and interface cohesion with no threshold, and an eval task is a
  directory with `task.toml`, `prompt.md` and `rubric.md`. Three lints ship at
  Info — `inconsistent-unit` (TYPL-222), `duplicate-shape` (TYPL-224) and
  `low-cohesion-interface` (RIDL-414); two candidates fell below the floor, and
  their numbers TYPL-223 and RIDL-415 are not reused. Amends ADR-0024 decision 1
  and ADR-0025 decision 9 in place. The as-built description is
  [the design lints design record](../design/design-lints.md).
- **ADR-0029 — Stability policy.** Six decisions: ten surfaces are frozen from
  0.10.0 (the language, the manifest, diagnostics and lints, the CLI, the
  generated Rust crate, the runtime crates, the codegen plugin protocol, the MCP
  tools, the wire format and the minimum Rust version); size and budget values,
  message text, additions, new lints and the unpublished crates are not; the
  gate is `just freeze-check`, with line dumps under `freeze/` and
  `cargo-semver-checks` for the Rust APIs, compared against a baseline git ref
  per surface in `freeze/surfaces.toml`; a break is approved by deleting that
  surface's row and adding it again at the merge commit, and a break lands only
  in a new minor release, never in a patch release, except a security fix (the
  2026-12-25 amendment extends this from 0.10.x to every series); and a table
  says which gate covers which surface. It owns the stability statements of the
  IR specification §6 and §7, ADR-0005 §7, ADR-0008 decision 9, ADR-0010,
  ADR-0021 decision 10 and ADR-0025, which each gain a dated note. The
  2027-01-01 amendment on resolved clauses records the stricter diff verdict and
  the one-time hash change for affected units.

- **ADR-0028 — Documentation in generated code.** Seven decisions: the design's
  D-1 to D-4, agreed in the brainstorming session of spec 2b, and its sections 1
  to 3 with the choices S-1 to S-7. The rules of an item live in the codegen
  `Model`, not in IR v2: `lower` calls `ridl_ir::rules::rules` and writes each
  rule with its structured fields and its `rules::render` line as `text`, which
  every backend places verbatim. Every doc carrier of the `Model`, `Param` and
  `Service` included, carries `links`, `see`, `since` and `rules`, and `Param`
  gains `doc`. The docs state the contract, not what a backend checks. Rust
  renders rustdoc, TypeScript renders TSDoc from the `Model`, and the Kotlin
  plugin is given a KDoc column; only facade items, and the Rust notes left
  where a face or a codec was not emitted, carry docs, and no generated doc
  cites an issue. The general form §4.7 promotion of `labels` and `deprecated`
  is declined: both stay doc tags. Amends ADR-0026 decisions 4, 6 and 9 in
  place. Amended 2026-12-28: the Rust output renders a code block that names no
  language as a `text` block, so that it is no doctest. A comment containing
  tabs uses one `#[doc]` attribute to preserve them. The 2026-12-29 amendment
  extends this form to bidirectional controls that Rust rejects in comments.

- **ADR-0030 — Transfer and bound limits.** _Accepted._ Eleven decisions: one
  transfer is at most 16,384 bytes with a header of up to 128 bytes, so the
  payload ceiling is 16,256 bytes for every encoding and transport; each backend
  caps `MAX_SIZE` at the ceiling while the IR size states stay as computed, so a
  type with no finite bound will generate (withdrawn on 2026-10-30, unbuilt);
  encode will refuse a larger value with a new `EncodeError::TooLarge`, which
  the face will map to the port errors' `TooLarge`, and verify will refuse it
  with `Malformed::TooLarge`; `BUFFER` stays; the `MAX_SIZE` cap and the
  run-time refusal are not built yet (driftsys/ridl#996); TYPL-116
  `bound-above-transfer` warns on a `string` bound above 4,032 characters or a
  `bytes` bound above 16,128 bytes, and RIDL-150 `payload-above-ceiling` on a
  payload above the ceiling, both at `warn` under an amendment of ADR-0029
  decision 2; the `[0..256]` default stays; larger data is a stream
  (driftsys/ridl#996). Amended 2026-10-24 (driftsys/ridl#1045), now fifteen
  decisions: each interaction has its own payload limit, set in a `[limits]`
  table of `ridl.toml` by name, by kind or as a default, never above the ceiling
  (built, with RIDL-151 for a payload above a declared limit and RIDL-152 for an
  entry that names no interaction); the limit is covered by the catalog hash and
  carried in a column of the catalog descriptor (built); the WebSocket message
  limit is at most 16,292 bytes, which an embedder can lower but not raise, and
  a request above its member's limit is answered `corrupt` (built). Amended
  2026-10-28, now eighteen decisions: each kind has a default payload ceiling
  that bounds the longest copy nothing can interrupt: 3,840 bytes for a signal
  and an event, 16,128 bytes for a command and a query, lowered from 16,256, and
  65,280 bytes for a fixed, which is read in place; a `[limits.interaction]`
  entry may raise one member up to 16,128 bytes, recorded in the IR and the
  descriptor; a signal or an event above 3,840 bytes with no entry is the new
  error RIDL-157, and a `[limits]` entry above what its kind allows is MANI-022;
  no `BUFFER` above 16,128 bytes goes on the stack, and a larger fixed is read
  in place; the WebSocket message limit becomes 16,164 bytes, one payload per
  message, and a provider refuses at attach a catalog whose fixed does not fit
  one message; breaking, and not built yet (driftsys/ridl#1108). Amended
  2026-10-30, now twenty-one decisions: one rule for every kind, so a payload
  above its kind's default ceiling or with no finite bound, with no
  `[limits.interaction]` entry, is the error RIDL-157 for a command, a query and
  a fixed too, and the lint RIDL-150 `payload-above-ceiling` is retired, its
  name reserved; TYPL-116 warns only on a bound no kind can carry, a `string`
  above 16,256 characters or `bytes` above 65,280 bytes; the language server
  runs the size checks; `verify` checks structure only, the codec guard
  (`EncodeError::TooLarge`, `PAYLOAD_CEILING`) and the cap on `MAX_SIZE` are
  withdrawn, so a type with no finite bound still has no codec, and the
  transport refuses a payload longer than its interaction's limit, on send and
  on receive, which answers ADR-0031 open item 2 (driftsys/ridl#1128); the
  catalog's limit is the one source of truth for the sender, the binding and the
  receiver, and a binding never refuses an interaction the catalog allows, so
  the refusal at attach is withdrawn; the WebSocket binding keeps messages of
  16,164 bytes and carries a larger payload, today only a fixed, from provider
  to consumer, in blocks, a new frame version whose layout is tracked in
  driftsys/ridl#1129; breaking, built 2026-10-30 (driftsys/ridl#1108,
  driftsys/ridl#1128) except the blocks. Amended 2026-11-01: decision 15 sends
  in blocks only a fixed above what one `publish` carries, 16,137 bytes at the
  16,164-byte message limit, and its blocks are built (driftsys/ridl#1129):
  frame version 2 under `ridl-ws-v2`, blocks of 4,096 bytes, a Rust provider
  that serves version 2 only, and a TypeScript client that offers both versions
  and reassembles within the member's limit. Amended 2026-11-09: a
  `[limits.interaction]` entry may give a member of any kind a limit up to
  65,280 bytes, where it stopped at 16,128 bytes for a member that is not a
  fixed, because a catalog with frames larger than 16,128 bytes must be able to
  declare them explicitly, one member at a time; the default ceilings are
  unchanged; the WebSocket message limit keeps its default of 16,164 bytes and
  may be raised up to 65,316 bytes, a catalog with a signal, an event, a command
  or a query above 16,128 bytes is refused at attach with the default, and only
  a fixed is sent in blocks; a member raised above 16,128 bytes pays for its own
  stack buffer in generated Rust.

- **ADR-0031 — The podbuf projection: the byte layout, verify, and evolution.**
  _Accepted._ The projection record that ADR-0020 decision 4 asks for. Fifteen
  decisions: the target rule (little-endian, head alignment 8, `const` and
  `_Static_assert` checks); a buffer of an 8-byte preamble, a head and a tail,
  with 8-byte descriptors and a `u16` stride; the first-fit placement law with
  optional flags; the value rules and the totality table, with RIDL-153 to
  RIDL-155 for a type too large, an array or map past the descriptor limits and
  a deprecated field with no valid value; the generated names; `verify` as a
  call tree that checks the data present and never the pads; the encoder's duty
  to zero every pad; the evolution rules (an append that reads as 0 is
  compatible, an append that grows a struct held inline is a break, a field
  removal breaks under every encoding); strict and open enums, decided, with the
  typl `open` keyword built 2026-11-01 (podbuf carries an open declaration since
  driftsys/ridl#1168); the `podbuf_inline_append` and `podbuf_width_change` diff
  categories, `strict_enum_append` (breaking for every encoding) and RIDL-156
  `podbuf-padding-order`; and what the backend generates and exposes in the
  codegen model. It lists where it departs from the design it restates, which is
  archived, and carries five open items. Amends ADR-0020 decision 4 and closes
  its open item 1. Amended 2026-10-30 by ADR-0030: `verify` no longer refuses a
  buffer longer than its own `MAX_SIZE`, which closes open item 2, and RIDL-157
  replaces RIDL-150; built 2026-10-30 (driftsys/ridl#1128). Amended 2026-10-31,
  decision 13: `ridl build` and `ridl baseline` judge the catalog history for
  the root manifest's encodings, which closes open item 3 (driftsys/ridl#1095).
  Amended 2026-10-31, decision 7: the C header reads a boxed root, which closes
  open item 4 (driftsys/ridl#1096). Amended 2026-11-02, decisions 10 and 13: old
  and new layouts use their own remote evidence; baselines retain reached remote
  packages separately from local snapshots. A remote declaration held inline
  whose podbuf size grows draws `podbuf_remote_inline_growth`, even for a
  pin-only change. Decision 13 owns the remote evidence rule; the
  [CLI reference](../book/cli-reference.md#ridl-baseline) owns the recovery
  procedure for affected units. A proved podbuf break ends the affected chain
  even at an unchanged hash (driftsys/ridl#1163). Clarified 2026-11-03, decision
  10: the remote-growth rule covers structs, unions, enums, enum sets and scalar
  typedefs. Amended 2026-11-01, decision 7: an importing header names a foreign
  tuple's head by the declaring package's own lowering, whatever order the
  importer reaches that package's declarations in (driftsys/ridl#1150). Amended
  2026-11-09, decision 13: strict appends reached through remote context are
  reported at surviving consumer paths, once per path and remote declaration
  (driftsys/ridl#1229). Amended 2026-11-09, decision 13: catalog history
  requires remote evidence under FlatBuffers and proto3 as well as podbuf
  (driftsys/ridl#1228). Amended 2026-12-31, decision 13: history judges every
  supported encoding regardless of the manifest. Missing or unusable remote
  evidence requires recovery. Amended 2027-01-01, decision 13: a remote struct
  held inline that became another kind of declaration restarts the history.
  Amended 2026-12-23, decisions 12 and 13: an append is compatible only when the
  old and the new declaration are both open, and a remote strict append made
  together with a reorder is reported (driftsys/ridl#1291). Amended 2026-12-23,
  decision 13: a remote enum or enum set that lost `open` is reported as
  `enum_closed` at surviving consumer paths. Amended 2026-12-23, decision 13:
  the remote lines follow a renamed or moved interface to its new path, and a
  remote declaration that changes kind is `kind_changed`. Amended 2026-12-24,
  decision 13: among the changes judged without `--encoding`, a change of a
  remote declaration that the workspace uses is breaking when the same change of
  a local declaration is, except for its visibility, and for the width and the
  constraint of a remote scalar that no interaction reaches. Amended 2026-12-24,
  decision 13: a struct whose only difference is the derived `fixed_layout` flag
  can draw no line; the decision states the condition. Amended 2026-12-29,
  decision 6: both podbuf generators refuse optional array elements in the heads
  they emit. The C header uses a flag bit in each map entry for an optional
  value. The Rust podbuf codec refuses optional map values.

- **ADR-0032 — Byte streams.** Fourteen decisions: the use case is a file or
  document of unknown size, downloaded or uploaded and read or written as I/O;
  no syntax and no kind are added: a bare `bytes` stream element (`<bytes>`) is
  a byte stream whose chunk boundaries are not part of the contract and are
  chosen by the transport, each chunk at most the interaction's limit, and the
  element has no bound, so typl's `[0..256]` default and TYPL-103 do not apply
  in that position; `<string>` is a UTF-8 text stream whose chunks never split a
  code point; a named element type keeps its meaning, a stream of bounded
  messages; metadata (content type, size, digest) is an ordinary typed value, a
  size is a hint and resume is an `offset` parameter; the intended generated
  surface is a reader and a writer per target (Rust `AsyncRead`/`AsyncWrite` or
  `Stream`/`Sink`, TypeScript `ReadableStream`/`WritableStream`, Kotlin
  `Flow`/`InputStream`/`OutputStream`); framing, buffering, backpressure and
  chunk size stay transport concerns; and ADR-0030 decision 11 names both forms
  of a stream. Accepted 2026-10-31 with decisions 9 to 14, which settle its six
  open questions: the stream port is a pull API over caller-supplied buffers
  that `std` wraps in `AsyncRead`/`AsyncWrite`; a byte stream carries no in-band
  typed error and `<bytes> | E` is not added; every stream ends explicitly and a
  stream that stops without its end is a Stratum 3 interruption; invalid UTF-8
  ends a `<string>` stream as `INVALID_VALUE`; `max` on a streamed reply bounds
  its first chunk or its end, and on a query with a stream parameter is measured
  from the end of the upload; and the interaction's limit bounds each chunk, so
  an entry can lower the chunk size, or raise it up to 65,280 bytes (amended
  2026-11-09). Amended 2026-10-31: decision 10's example declares a named result
  union instead of the inline `<A | B>`, which the grammar does not admit. The
  stream port of `ridl-rt` (decisions 9 and 11) is built, and so are frame
  version 3, which carries a query's streamed reply over WebSocket
  ([frame specification §11.1, "Binding version 3"](../specification/frame-specification.md#binding-version-3)),
  and, as amended 2026-11-04, the Rust face over `ridl-loopback` for byte, text
  and named-element reply streams and commands and queries with one parameter
  stream. An upload query has a plain or named-element streamed reply. The
  WebSocket server carries uploads as
  [D-30 records](../design/ridl-transport-ws.md). The TypeScript upload methods
  and their limits are recorded in [D-23](../design/ridl-transport-ws-ts.md).
  The 2026-11-05 amendment records the generated typed reply, upload and duplex
  methods of the client class, whose contracts and codec limits are owned by
  [the codec table record](../design/ts-codec-table.md#stream-functions). Calls
  with two or more parameter streams remain outside the Rust face
  (driftsys/ridl#1224).
- **ADR-0033 — Several systems in one workspace.** _Proposed._ RSDL-601 is
  retired and a workspace may declare any number of systems in any package of
  any unit; each `deployment` selects its system with `for`; `ridl build`,
  `ridlc build` and `ridl diff` take `--system`, which a build needs (or a
  `--deployment`) when the workspace has more than one system, and a missing or
  unknown value is exit 2; `WorkspaceOutput` carries one lowered system per
  system; `ridl diff` compares systems by qualified name and lists a system
  added or removed; one `instances.lock` covers every system; E19.8 may write a
  variant as a second system. A workspace with one system is unchanged.

- **ADR-0034 — Service declaration names.** _Accepted._ A `service` is declared
  with one `CamelCase` name, like an interface, and its global name is its
  package followed by that name (driftsys/ridl#1390). The name is a symbol of
  its package, so a clash is TYPL-009, and every reference to a service — rsdl
  `offers`, `requires`, member and placement lines, imports and doc links —
  resolves as an interface reference does. A member is addressed
  `package.Name.member`. The dotted form is RIDL-142, the code ADR-0008 decision
  21 reserved, with a suggested name as a fix-it; RIDL-140 is retired. The
  `service:` lock key, the implicit component name and every name derived from
  an inline shape follow the global name. Amends ADR-0015 decisions 12, 14, 15
  and 16, and adds dated notes to ADR-0008, ADR-0016, ADR-0022 and ADR-0002.
  Amended 2026-11-29: decision 8 no longer holds for Rust, which emits the
  interaction face and the descriptors for an inline shape too
  (driftsys/ridl#1485); the TypeScript client classes stay for declared
  interfaces only. Amended 2026-12-23: the TypeScript codec module emits them
  for an inline shape too (driftsys/ridl#1486).

- **ADR-0035 — The authoring skill, its gates, its distribution and its evals.**
  _Accepted 2026-11-22._ The `ridl-authoring` skill is `SKILL.md` and
  `RULES.md`, written by hand; three tests keep it consistent with the compiler;
  the editor release and the VS Code extension (which needs VS Code 1.109)
  distribute it; and `cargo xtask eval` compares an agent with and without it,
  scored mechanically and then against a rubric by a judge of the other vendor.
  The release record was made on 2026-11-22 with the judge check waived; the
  judge check is deferred (driftsys/ridl#1440). Amends ADR-0005 §2, §5 and §7
  and adds a dated amendment to ADR-0027.

- **[ADR-0036 — Workspace toolchain pins](ADR-0036-workspace-toolchain-pins.md).**
  _Accepted 2026-11-25._ Records the root release requirement, exclusive
  refusal, shared versions directory, direct per-root editor selection, terminal
  and MCP hand-off to an installed release, signed archives, uninstall and the
  Restricted Mode install prompt (amended 2026-11-25). Amends ADR-0002 §4,
  ADR-0010, ADR-0024's language server reload consequence, ADR-0025 decisions 2,
  5 and 7, and
  [the MCP workspace tools record](../design/mcp-workspace-tools.md); the record
  names the minimum-release extension CI follow-up.

- **[ADR-0037 — Nested interface members](ADR-0037-nested-interface-members.md).**
  _Accepted 2026-11-28._ An interface or an inline service body can declare a
  member that names another interface, `slot0 : Widget` or `slots : [Widget; 5]`
  (driftsys/ridl#1084). Each instance takes its own interface number under the
  key of its outer interface, so the port key does not change; the member takes
  an ordinal in the outer interface and carries no channel. Seven rules draw
  RIDL-159 to RIDL-165, an instance key that equals another lock key is
  RIDL-418, and a nested member that names an interface of another unit is
  RIDL-166. Prefix `--rename` and `--retire` need no new flag. `ridl diff`
  reports a change of a member as one row with its count, and a change to the
  number of one instance, or the loss of an unretired instance number, at that
  instance's path. A nested member is refused with RIDL-167 only by the emits
  that do not generate it (every codegen plugin whose table does not set
  `nested-members = true`; `deployment` accepted it from 2026-12-17,
  `codegen-request` and `typescript` too from 2026-12-17); the IR dumps,
  `codegen-model`, `catalog`, `rust`, `proto`, `flatbuffers` and `podbuf` accept
  it, and the rsdl lowering accepts a system that holds one. Amends ADR-0015
  decisions 16 and 17. Amended 2026-12-10 by ADR-0038: the Scope, the Context,
  decisions 4 and 7, two alternatives and three bullets of the Consequences; the
  IR dumps, `rust`, `catalog` and `codegen-model` accept a nested member, the
  rsdl lowering accepts a system that holds one, RIDL-167 is raised only for the
  emits that do not generate it yet, RIDL-168 refuses a stream member or an
  upload of a nested interface in a `rust` build (amended 2026-12-22,
  driftsys/ridl#1516: the Rust face generates them; amended 2026-12-22,
  driftsys/ridl#1552: so does the TypeScript client), and the Rust face gives a
  view of an instance its own `commit` on a runtime that overrides
  `commit_interface` (driftsys/ridl#1518). Amended 2026-12-17
  (driftsys/ridl#1522): `typescript` accepts a nested member too. Amended
  2026-12-24, decision 8: `ridl diff` compares the used remote declarations, but
  not the interfaces of a remote package.

- **[ADR-0038 — The Rust face and the catalog of nested interface members](ADR-0038-nested-members-rust-face.md).**
  _Accepted 2026-12-10._ `ridl build` of a unit or a system that holds a nested
  member succeeds for the IR dumps, `--emit codegen-model`, `catalog` and `rust`
  (driftsys/ridl#1512), and, amended 2026-12-12, for `proto`, `flatbuffers` and
  `podbuf` (driftsys/ridl#1523, #1524, #1525), which write nothing for the
  member; every codegen plugin whose table does not set `nested-members = true`
  refuses it with RIDL-167 (`deployment` accepted it from 2026-12-17, amended by
  driftsys/ridl#1527: its descriptor lists each instance of a deployed
  interface; `codegen-request` accepts it from 2026-12-17, amended by
  driftsys/ridl#1526, and sends it to a plugin whose table sets the key, with no
  new field and the schema `ridl.codegen.v1`; `typescript` accepts it from
  2026-12-17, amended by driftsys/ridl#1522, and generates an accessor and a
  client view of each instance of a member whose interface has a client class),
  and a stream member or an upload of a nested interface draws RIDL-168, for a
  nested member of a declared interface, in a `typescript` build
  (driftsys/ridl#1552; amended 2026-12-22, driftsys/ridl#1516: a `rust` build
  generates them), as does a nested interface of another package that gets no
  codec module in a `typescript` build with `codec = true` (amended 2026-12-22,
  driftsys/ridl#1540: any other nested interface of another package is
  generated) (amended 2026-12-22, driftsys/ridl#1552: a `typescript` build with
  `codec = true` generates stream members and uploads of a nested interface).
  The codegen model carries a `NestedSlot`. The catalog lists one ordinary
  interface row per instance, with a `nested_in` back reference, in (number,
  name) order with every other row, and the catalog hash does not change. Every
  face holds its interface number by value; an outer client or publisher hands
  out views of an instance over `ridl_rt::port::Borrowed`, which borrow its port
  one call at a time; the `commit` of a view publishes only its instance on a
  port that overrides `commit_interface` (`ridl_rt_timed::Timed` does not), and
  the `commit` of the outer publisher publishes everything staged on the face
  (amended 2026-12-12, driftsys/ridl#1518); events are routed by interface
  number into variants of the outer `Event`; the outer `Provider` composes one
  nested provider for each nested member whose interface has a command or a
  query. `Interface::NESTED` and the attach table list each instance.
  `ridl-rt-timed` times the outer interface and its instances with one `Timed`
  and one `TimedConsumer`, with additive items only (amended 2026-12-16,
  driftsys/ridl#1528). Records the approved break of `ridl-descriptor`'s Rust
  API. Amends the Scope, the Context, decisions 4 and 7, two alternatives and
  the Consequences of ADR-0037, and adds amendment 24 and the 2026-12-12
  amendment of decision 11 to ADR-0021. Amended 2026-12-19 (driftsys/ridl#1538):
  the Rust output emits a marker type for each nested member that implements
  `ridl_rt::contract::NestedMember`. Amended 2026-12-22 (driftsys/ridl#1554):
  each slot of a stream or an upload is boxed, so it holds a buffer only while
  the stream runs; this adds an amendment of decision 8 to ADR-0021. Amended
  2026-12-23 (driftsys/ridl#1486): the TypeScript output generates the nested
  members of an inline service body, with RIDL-168 on the same terms. Amended
  2026-12-25 (driftsys/ridl#1592): a holder covers only the members of a nested
  interface that the interface's own face carries, and `NestedTargetMember`
  gains `streams` for a member with two or more streams.

ADR-0001 and ADR-0003 are not present in this repository; ADR-0003 ("the family
decision") is noted as not-yet-written in the family overview, and ADR-0012
constrains it to four family members rather than five.

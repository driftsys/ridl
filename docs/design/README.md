# Design records

Architecture — interfaces and components — plus detailed design, for a subsystem
whose shape does not fit a single decision record. A design record describes a
crate or component as built; the code and its tests are the source of truth, and
where the record and the code differ, the record is corrected. The binding
choices are in the decision records a design record cites. For requirements, see
[`../specification/`](../specification/); for the decisions behind a design's
choices, see [`../decisions/`](../decisions/).

- **ridl-rt.md** — the `ridl-rt` 0.1 runtime library as built: its modules, the
  identity types, the interaction descriptors, the payload proof type, the
  ports, the correlation table, and the error module. The decisions behind its
  choices are [ADR-0021](../decisions/ADR-0021-ridl-rt-0.1-api-and-release.md).
- **ridl-loopback.md** — the in-process reference runtime as built: the crate
  and its one dependency, the one store behind one lock, the six role handles
  and the aggregate, the three signal extensions, the clock source, the per
  handle sequence counters, and what it cannot report until it has a catalog
  descriptor. The decisions behind its choices are
  [ADR-0020](../decisions/ADR-0020-third-encoding-runtime-layering-and-plugin-system.md)
  decision 6 and
  [ADR-0021](../decisions/ADR-0021-ridl-rt-0.1-api-and-release.md) decisions 5,
  11 and 12, with
  [ADR-0023](../decisions/ADR-0023-interaction-face-generation.md) decision 5
  for the face its handles are passed to.
- **ridl-transport-ws.md** — the WebSocket binding of the frame as built: the
  `no_std` codec of frame specification §11.1, the server side of RFC 6455
  written in the crate with no unconditional dependency but `ridl-rt`, the
  sans-IO session core that serves a backend's observe-and-call ports, the
  blocking `serve` over a connection the embedder accepted, the session sequence
  numbers, the correlation map and its duplicate retention, the tests, and the
  design's decisions D-1 to D-30 with what is not built. The decisions behind
  its choices are
  [ADR-0020](../decisions/ADR-0020-third-encoding-runtime-layering-and-plugin-system.md)
  decision 6 as amended 2026-10-19, and
  [ADR-0021](../decisions/ADR-0021-ridl-rt-0.1-api-and-release.md) for the port
  contracts.
- **ridl-transport-ws-ts.md** — the same binding in TypeScript as built: the
  package `@driftsys/ridl-transport-ws` at `packages/ridl-transport-ws/`, the
  consuming side of a session for Deno and the browser with one dependency,
  `@driftsys/ridl-runtime`, the codec, the consumer's rules it applies without a
  catalog, the two limits the platform sets (no close code on a violation, no
  client liveness timer), the end-to-end tests against the crate's example
  server, the gates, and the design's decisions D-1 to D-23 with what is not
  built. The decisions behind its choices are
  [ADR-0020](../decisions/ADR-0020-third-encoding-runtime-layering-and-plugin-system.md)
  decisions 6 and 7, with decision 6 as amended 2026-10-20, and
  [ADR-0009](../decisions/ADR-0009-toolchain-and-gate-parity.md) for the gates.
- **ts-codec-table.md** — the generated TypeScript codec module
  `<base>.codec.ts` as built: the `encode`/`decode` functions over plain
  objects, the conversion rules per typl kind, the interface tables, the stream
  methods for replies, uploads and duplex calls, the catalog facts and the
  payload type names the wasm codec is loaded with, the `codec` manifest option
  that implies the wasm module, the `ridl_type_id` export, and the known gaps.
  The decisions behind its choices are
  [ADR-0020](../decisions/ADR-0020-third-encoding-runtime-layering-and-plugin-system.md)
  decisions 6 and 7.
- **flatbuffers-codec.md** — the generated `Payload<FlatBuffers>` implementation
  a package carries: where the projection facts both emitters read live, what
  `generate` emits per table, what `encode`, `verify`, `decode` and `MAX_SIZE`
  do and do not promise, determinism, and conformance against an independent
  implementation. The decisions behind its choices are
  [ADR-0019](../decisions/ADR-0019-flatbuffers-projection-rules.md) and
  [ADR-0020](../decisions/ADR-0020-third-encoding-runtime-layering-and-plugin-system.md)
  decisions 2, 5, 6 and 7.
- **proto3-codec.md** — the generated `Payload<Proto3>` implementation a package
  carries, and the refusal of a type with no finite size bound: where the code
  is, what is emitted and when, the wire mapping and how it is held to the
  emitted `.proto`, presence and absence, what the reader accepts and refuses (a
  singular field written twice among them, a deliberate deviation from
  protobuf), determinism, and conformance against `prost` generated through
  `protox`, with the cases and the mutations measured. The decisions behind its
  choices are [ADR-0017](../decisions/ADR-0017-proto3-projection-rules.md),
  [ADR-0018](../decisions/ADR-0018-runtime-core-and-generated-surface.md)
  decisions 3 and 4 and
  [ADR-0021](../decisions/ADR-0021-ridl-rt-0.1-api-and-release.md) decisions 8
  and 10, as amended 2026-10-20.
- **podbuf-codec.md** — the generated `Payload<Podbuf>` implementation and the C
  header as built: where the code is, the layout law computed once in `ridl-ir`,
  what is emitted per type (the head struct, the view, the encoder, `verify` as
  a call tree, `decode`), the `podbuf` module of `ridl-rt`, the `Sizes<Podbuf>`
  table, the conformance tests with the law as the oracle, and the known gaps.
  The decisions behind its choices are
  [ADR-0031](../decisions/ADR-0031-podbuf-projection-rules.md),
  [ADR-0020](../decisions/ADR-0020-third-encoding-runtime-layering-and-plugin-system.md)
  decisions 1, 3, 5, 8 and 9 and
  [ADR-0021](../decisions/ADR-0021-ridl-rt-0.1-api-and-release.md) decisions 7
  and 8.
- **catalog-descriptor.md** — the FlatBuffers catalog descriptor per unit as
  built: the `RDLC` file `--emit catalog` writes, the append-only schema and its
  generated planus accessors, what a catalog contains, the catalog hash and the
  three artifacts that carry it, the size state per payload and encoding,
  verification before access, `ridl describe`, the port's catalog check, and the
  design's decisions D-1 to D-10 with what is not built. The decisions behind
  its choices are [ADR-0014](../decisions/ADR-0014-ir-encodings.md) decision 15,
  [ADR-0020](../decisions/ADR-0020-third-encoding-runtime-layering-and-plugin-system.md)
  decision 5 as amended 2026-10-03, and
  [ADR-0023](../decisions/ADR-0023-interaction-face-generation.md) decision 8.
- **deployment-descriptor.md** — the FlatBuffers deployment descriptor per
  deployment as built: the `RDLD` file `--emit deployment` writes, with the
  catalog descriptors of its closure embedded, what it contains, how a runtime
  identifies an instance by the number `instances.lock` gives it, verification
  before access, and where it differs from the design. The decisions behind it
  are [ADR-0022](../decisions/ADR-0022-rsdl-system-in-the-ir.md) decisions 11
  and 12.
- **codegen-plugins.md** — the backend contract
  `generate(CodegenRequest) → CodegenResponse`, its in-process host over every
  in-tree backend, the process host behind `--plugin` (`ridlc-gen-<language>` on
  `PATH` or by path, the pipe, the timeout, the errors), the reference plugin
  `ridlc-gen-model`, and the parity test with what it does and does not prove —
  as built. The decisions behind its choices are
  [ADR-0020](../decisions/ADR-0020-third-encoding-runtime-layering-and-plugin-system.md)
  decisions 8 to 12, with decision 11 as amended 2026-09-22.
- **interaction-face.md** — the generated interaction face over `ridl-rt`: per
  interface, an async `Client` whose commands and queries return named futures,
  a `Publisher`, a `Provider` trait, and `serve`; and, under the emitted crate's
  `std` feature, a `blocking` module with the same client, and `serve` where
  there is one, as blocking calls with a timeout. The poll face underneath
  (`send_*`, `poll_*_ack`, `poll_*_reply`, `dispatch`) is `pub(crate)`. The
  record covers the two emitter entry points, the descriptors, the clause
  translator, the settlement table, and every remaining placeholder with the
  story that replaces it. The decisions behind its choices are
  [ADR-0023](../decisions/ADR-0023-interaction-face-generation.md), decision 6
  for the call surface.
- **mcp-workspace-tools.md** — the nine read-only tools of `ridl mcp` as built:
  the common rules (`path`, overlays, names, locations, the workspace status),
  what each tool reads, package coupling and interface cohesion metrics, the
  rsdl component uses, where the code lives (the overlay-aware loader in
  `ridl-core`, `compile_workspace_with` and `load_diff_side` in `ridlc`,
  `snapshot` and the lookups in `ridl-mcp`), the tool errors and notes, how
  path-mode `ridl_check` differs from `ridl check`, and the tests. The inputs
  and outputs of each tool are in the crate README. The decisions behind its
  choices are [ADR-0025](../decisions/ADR-0025-workspace-aware-mcp-tools.md) and
  [ADR-0005](../decisions/ADR-0005-agent-enablement.md).
- **design-lints.md** — the workspace design lints as built: the shared pass in
  `ridlc` that the compile and the language server both run, the site index, the
  three shipped checks and their threshold constants, the package dependency
  graph in `ridlc::deps` that `ridl_metrics` reads, the `evals/` corpus and
  calibration records, `cargo xtask calibrate`, and the tests. The decisions
  behind its choices are
  [ADR-0027](../decisions/ADR-0027-design-lints-calibrated-on-a-corpus.md).
- **ridl-fmt-layout.md** — the canonical layout of `ridl fmt` for the ridl
  `interface` and `service` and the rsdl `system`, `component`, `distribution`,
  `deployment` and `machine` as built: the member and header renderings, the
  attribute block forms, the line width and the breaking rules, where the width
  comes from, the treatment of comments, and the tests. The rules that hold for
  every declaration are in the `ridl-fmt` crate documentation. The decisions
  behind its choices are D-1 to D-13 of the record itself, with the rejected
  alternatives in the archived design note.
- **authoring-skill.md** — the `ridl-authoring` skill as built: its two files,
  the three tests that keep it consistent with the compiler, how it reaches
  Claude Code, Codex and Copilot, the `cargo xtask eval` runner and its scoring,
  and what is not built (the per-language references and the judge check). The
  decisions behind its choices are
  [ADR-0035](../decisions/ADR-0035-authoring-skill-and-evals.md).
- **toolchain-directory.md** — versioned toolchains as built: directory layout,
  completion and damage checks, the schema-1 selection report, release targets,
  checksum verification, the CLI installation transaction and its lock, and the
  scripts' staging and PATH copy. The decisions behind its choices are
  [ADR-0036](../decisions/ADR-0036-workspace-toolchain-pins.md).
- **ridl-rt-timed.md** — the timing contract of signals and events as built: the
  producer wrapper `Timed` and its timer, the state machines of range signals,
  strict signals and events, the pure core and its deadlines, the guards against
  a timer that does not run, the nested instances, the consumer side, the timed
  bind, the decisions D-1 to D-49 with what replaced what, and what is not
  built. The layer it occupies is a row of
  [ADR-0020](../decisions/ADR-0020-third-encoding-runtime-layering-and-plugin-system.md)
  decision 6.

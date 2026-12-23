# Work in progress

Pre-ADR and preliminary documents — direction-setting drafts and working specs
that are not yet ratified as normative references. They graduate into
[`../specification/`](../specification/) (or an ADR under
[`../decisions/`](../decisions/)) as they settle.

The remote-inline feature pair
(`2026-11-02-podbuf-remote-inline-{design,plan}.md`, driftsys/ridl#1163) is
archived verbatim in [`../archive/`](../archive/) after its implementation tests
passed on the development branch. This is not a merge or release claim. See
[the archive entry](../archive/README.md) for its durable records.

Superpowers specs and plans live here while an epic runs and are archived
verbatim to [`../archive/`](../archive/) at epic close, or as a design/plan pair
once the story they cover lands. The epic E2 plan was archived by the E2
gardening pass on 2026-07-26, the E9.1 to E9.6 execution plan on 2026-08-04, the
E9.7 design/plan pair (`2026-08-05-projection-name-transform-{design,plan}.md`)
on 2026-08-07, the E9.8 pair (`2026-08-08-proto3-projection-{design,plan}.md`)
on 2026-08-08, and the E9.9 pair
(`2026-08-08-flatbuffers-projection-{design,plan}.md`) on 2026-08-09, and the
baseline-gate design/plan pair (`2026-09-13-baseline-gate-{design,plan}.md`) on
2026-09-13 — E9.10 and the Epic 11 stories that absorbed E9.11 (E11.2 and E11.4,
ADR-0018 decision 16), both now parked by the 2026-09-12 re-scope, read the E9.8
design note, from the archive. The piece 1a MCP tools design and its two plans
(`2026-10-03-mcp-workspace-tools-{design,plan}.md` and
`2026-10-03-mcp-tools-followup-plan.md`) were archived on 2026-10-04, once #668
and #677 landed. The runtime descriptors design, the catalog descriptor plan and
the lane E16 driver were archived on 2026-10-04, after E16.1 to E16.6 and E6.17
landed, and gardened into
[`../design/catalog-descriptor.md`](../design/catalog-descriptor.md). The spec
2a design and plan (`2026-10-04-docs-in-source-{design,plan}.md`) were archived
on 2026-10-04 with #703; ADR-0026 is their durable record. The layout inputs
design and plan (`2026-10-05-layout-inputs-{design,plan}.md`) were archived on
2026-10-06, once E17.5 landed, and gardened into
[`../design/codegen-plugins.md`](../design/codegen-plugins.md) and
[ADR-0022](../decisions/ADR-0022-rsdl-system-in-the-ir.md). The piece 1b design
lints design and plan (`2026-10-04-design-lints-{design,plan}.md`) were archived
on 2026-10-06, once its calibration landed; ADR-0027 and
[`../design/design-lints.md`](../design/design-lints.md) are their durable
records. The default response bound design and plan
(`2026-10-06-rpc-default-response-bound-{design,plan}.md`) were archived on
2026-10-06, once #741 landed; ADR-0015 is their durable record. The trace
context design and plan
(`2026-10-06-trace-context-propagation-{design,plan}.md`) were archived on
2026-10-07 by #758; ADR-0021 decision 21 is their durable record. The
generated-file marker and header design and plan
(`2026-10-06-generated-file-headers-{design,plan}.md`) were archived on
2026-10-07, once #746 landed; ADR-0018, ADR-0020 and
[`../design/codegen-plugins.md`](../design/codegen-plugins.md) are their durable
records. The catalog compatibility design and plan
(`2026-10-09-catalog-compat-{design,plan}.md`) and the lane H driver were
archived on 2026-10-10, once #810 landed; ADR-0014 decision 15 and
[`../design/catalog-descriptor.md`](../design/catalog-descriptor.md) are their
durable records. The on-request encodings design and plan
(`2026-10-10-on-request-encodings-{design,plan}.md`) were archived on
2026-10-10, when sub-stage 1a was complete; the 2026-10-10 amendments of
ADR-0002, ADR-0018, ADR-0020, ADR-0021 and ADR-0023 are their durable records.
The sub-stage 1b design and plan (`2026-10-10-on-request-encodings-1b-design.md`
and `2026-10-11-on-request-encodings-1b-plan.md`) were archived on 2026-10-12,
once 1b landed; ADR-0018 decision 15, ADR-0023 decisions 6 and 7 and
[`../design/interaction-face.md`](../design/interaction-face.md),
[`../design/ridl-rt.md`](../design/ridl-rt.md) and
[`../design/ridl-loopback.md`](../design/ridl-loopback.md) are their durable
records, and the archived plan's Task 7 is the standing instruction for the
ADR-0021 rewrite, which waits for a separate pull request. The
docs-in-generated-code design, plan and brainstorm handoff
(`2026-10-10-docs-in-generated-code-{design,handoff}.md` and
`2026-10-11-docs-in-generated-code-plan.md`) were archived on 2026-10-11, once
the work landed; [ADR-0028](../decisions/ADR-0028-docs-in-generated-code.md) and
the amendment of [ADR-0026](../decisions/ADR-0026-doc-comments.md) are their
durable records. The WebSocket binding design and plan
(`2026-10-12-ws-binding-{design,plan}.md`) and the lane W plan
(`2026-10-11-lane-w-plan.md`) were archived on 2026-10-13, once the binding, the
minimum Rust versions and the wire freeze landed;
[the frame specification](../specification/frame-specification.md) §11.1,
[ADR-0029](../decisions/ADR-0029-stability-policy.md) and
[the binding rationale technote](../technotes/websocket-binding-rationale.md)
are their durable records. The induced call payloads design and plan
(`2026-10-13-induced-call-payloads-{design,plan}.md`) were archived on
2026-10-13, once #713 landed; the 2026-10-13 amendments of
[ADR-0016](../decisions/ADR-0016-schema-projection-and-the-name-transform.md)
and [ADR-0023](../decisions/ADR-0023-interaction-face-generation.md) and
[`../design/interaction-face.md`](../design/interaction-face.md) are their
durable records. The remote units and `ridl vendor` design and plan
(`2026-10-12-ridl-vendor-{design,plan}.md`) were archived on 2026-10-13, once
both parts of #48 landed (#941 and #950); the 2026-10-13 amendments of
[ADR-0002](../decisions/ADR-0002-module-system.md),
[ADR-0010](../decisions/ADR-0010-cli-conventions.md),
[ADR-0025](../decisions/ADR-0025-workspace-aware-mcp-tools.md) and
[ADR-0029](../decisions/ADR-0029-stability-policy.md) and
[the CLI reference](../book/cli-reference.md) are their durable records. The
attribute registry and interaction family design and plan
(`2026-10-11-attribute-registry-and-family-{design,plan}.md`) were archived on
2026-10-13, once the registry, the fail-closed diff and the `family` and `shape`
fields landed (#883, #892); the 2026-10-11 amendments of
[ADR-0012](../decisions/ADR-0012-interaction-boundary-model.md) and
[the ridl language reference](../specification/ridl-language-reference.md)
(which describes the registry and the `family` field) are their durable records.
The freeze check plan and its `cargo-semver-checks` spike
(`2026-10-11-freeze-check-plan.md`, `freeze-check-semver-spike.md`) were
archived on 2026-10-13, once the check landed (#866);
[ADR-0029](../decisions/ADR-0029-stability-policy.md),
[`../../freeze/README.md`](../../freeze/README.md) and
[the stability chapter](../book/stability.md) are their durable records. The
release 0.10 design and lanes plan
(`2026-10-11-release-0.10-{design,lanes-plan}.md`) were archived on 2026-10-14,
once 0.10.0 was released and every frozen surface had a row in
`freeze/surfaces.toml`; [ADR-0029](../decisions/ADR-0029-stability-policy.md),
[`../../freeze/README.md`](../../freeze/README.md) and
[the stability chapter](../book/stability.md) are their durable records, and the
2026-10-14 amendment of ADR-0029 records where the release departed from the
design. The step 1 lanes plan (`2026-09-13-step1-lanes-plan.md`), the driver
prompts of lanes A, B, L and C
(`2026-09-13-lane-{a-ridl-rt,b-rsdl,l-lock,c-typl}-driver.md` and
`2026-09-16-lane-c-c4-driver.md`) and the lane R driver
(`2026-09-20-lane-r-driver.md`) were archived on 2026-10-15, once every story of
lanes A, B, L, C and R was closed. The durable records are
[ADR-0021](../decisions/ADR-0021-ridl-rt-0.1-api-and-release.md) and
[the `ridl-rt` design record](../design/ridl-rt.md) for lane A,
[ADR-0022](../decisions/ADR-0022-rsdl-system-in-the-ir.md) and
[the rsdl implementation technote](../technotes/rsdl-implementation.md) for lane
B, [ADR-0015](../decisions/ADR-0015-qos-absorption-and-rpc-bounds.md) (the
2026-09-15 interface lock amendment),
[ADR-0010](../decisions/ADR-0010-cli-conventions.md) and
[the ridl reference](../specification/ridl-language-reference.md) §11 for lane
L, and [ADR-0023](../decisions/ADR-0023-interaction-face-generation.md) and
[`../design/interaction-face.md`](../design/interaction-face.md) for lane R. The
stories of lane C (#318 and #246 to #255) are closed. The coordination issue
#328 was closed on 2026-11-03.

The lane P driver (`2026-09-22-lane-p-driver.md`) and its two design notes, the
IR stability note (`2026-09-22-ir-stability-design.md`) and the codegen model
note (`2026-09-22-codegen-model-design.md`), were archived on 2026-11-12, once
the codegen model `ridl.codegen.v1`, the canonical encoding and the plugin
contract had landed and coordination issue #328 was closed;
[`../design/codegen-plugins.md`](../design/codegen-plugins.md),
[ADR-0020](../decisions/ADR-0020-third-encoding-runtime-layering-and-plugin-system.md),
[ADR-0014](../decisions/ADR-0014-ir-encodings.md) decision 9 and
[the IR specification](../specification/ir-specification.md) are their durable
records. The codegen model note's open items (its section 9) are recorded in
section 9 of the codegen plugins design record.

The deployment descriptor design and plan
(`2026-11-01-deployment-descriptor-{design,plan}.md`) were archived on
2026-11-02, once the work landed (driftsys/ridl#1176);
[`../design/deployment-descriptor.md`](../design/deployment-descriptor.md) and
decision 12 of [ADR-0022](../decisions/ADR-0022-rsdl-system-in-the-ir.md) are
their durable records.

The debug socket design, plan and Codex handoff
(`2026-11-03-debug-socket-{design,plan,codex-handoff}.md`) were archived on
2026-11-04, once the last of its three pull requests built the injection
(driftsys/ridl#1220, driftsys/ridl#1227 and the pull request that follows them);
[`../design/ridl-transport-ws.md`](../design/ridl-transport-ws.md),
[`../design/ridl-transport-ws-ts.md`](../design/ridl-transport-ws-ts.md),
[`../design/deployment-descriptor.md`](../design/deployment-descriptor.md),
[the frame specification](../specification/frame-specification.md) §11.1 and
[the debugging chapter](../book/debugging.md) are their durable records. The
behavior rulings R-DS-3 to R-DS-11 are stated as built in the applicable
records; R-DS-5 belongs to the gateway selection description. R-DS-1 and R-DS-2
are process rulings retained in the archived plan.

The release 0.11 plan (`2026-10-15-release-0.11-plan.md`) was archived on
2026-10-19, once 0.11.0 was released and every issue it names was closed (#880,
#884, #925, #919, #863, #874, #864, #877). Its durable records are the pull
requests that closed those issues and the `v0.11.0` release.

The proto3 payload codec design and plan
(`2026-10-20-proto3-codec-{design,plan}.md`) were archived on 2026-10-20, once
the codec landed (#264);
[the proto3 codec design record](../design/proto3-codec.md) and the 2026-10-20
amendments of [ADR-0017](../decisions/ADR-0017-proto3-projection-rules.md),
[ADR-0018](../decisions/ADR-0018-runtime-core-and-generated-surface.md),
[ADR-0019](../decisions/ADR-0019-flatbuffers-projection-rules.md) and
[ADR-0021](../decisions/ADR-0021-ridl-rt-0.1-api-and-release.md) are their
durable records.

The cabin WebSocket server plan (`2026-10-22-cabin-ws-server-plan.md`) was
archived on 2026-10-22, once the server and the Deno demo landed; the example in
`examples/cabin` and `just cabin-ws-demo` are its durable record.

The cabin browser demo plan (`2026-10-22-cabin-browser-demo-plan.md`) was
archived on 2026-10-22, once the browser demo landed; `examples/cabin/web` and
`just cabin-browser-demo` are its durable record.

The cabin wasm verify plan (`2026-10-22-cabin-wasm-verify-plan.md`) was archived
on 2026-10-22, once both demos verified each payload through the wasm codec;
`examples/cabin/web/check.ts` and the `_cabin-wasm` recipe are its durable
record.

The TypeScript codec table design and plan
(`2026-10-22-ts-codec-table-{design,plan}.md`) were archived on 2026-10-22, once
`<base>.codec.ts` and `ridl_type_id` landed;
[the codec table design record](../design/ts-codec-table.md) is their durable
record.

The transcode design and plan (`2026-10-23-transcode-{design,plan}.md`) were
archived on 2026-10-23, once `ridl_rt::payload::transcode` and the generated
`transcode_<s>_to_<d>` functions landed; the 2026-10-23 amendment of
[ADR-0018](../decisions/ADR-0018-runtime-core-and-generated-surface.md)
(decision 13), [the `ridl-rt` design record](../design/ridl-rt.md) and
[the generated code chapter](../book/generated-code.md) are their durable
records.

The lane LIM driver and its three stage plans
(`2026-10-24-lane-limits-{driver,lim1-plan,lim2-plan}.md` and
`2026-10-27-lane-limits-lim3-plan.md`) were archived on 2026-10-27, once the
three stages landed;
[ADR-0030](../decisions/ADR-0030-transfer-and-bound-limits.md) decisions 10 and
12 to 15, [`../design/ridl-transport-ws.md`](../design/ridl-transport-ws.md),
[`../design/catalog-descriptor.md`](../design/catalog-descriptor.md), the frame
specification §11.1 and [the CLI reference](../book/cli-reference.md) are their
durable records.

The podbuf design (`2026-10-24-podbuf-design.md`) was archived on 2026-10-27,
once the codec landed;
[ADR-0031](../decisions/ADR-0031-podbuf-projection-rules.md) (with the
2026-10-27 amendment of
[ADR-0020](../decisions/ADR-0020-third-encoding-runtime-layering-and-plugin-system.md)
decision 4 and open item 1) and
[the podbuf codec design record](../design/podbuf-codec.md) are its durable
records. Its plan (`2026-10-24-podbuf-plan.md`) was archived on 2026-11-02, once
the open enums and enum sets landed in podbuf (#1168).

The open enums design and plan (`2026-11-01-open-enums-{design,plan}.md`) were
archived on 2026-11-01, once the `open` keyword landed (#1121);
[ADR-0031](../decisions/ADR-0031-podbuf-projection-rules.md) decision 12 (with
its note of 2026-11-01),
[the typl reference](../specification/typl-language-reference.md) §8.1 and §9,
[the generated code chapter](../book/generated-code.md) and
[the evolution chapter](../book/evolving-an-interface.md) are their durable
records.

The rsdl rewrite cluster — the topology vocabulary
(`2026-09-08-topology-vocabulary.md`), the release scope and codegen plugin
system design note (`2026-09-12-release-scope-and-plugin-system-design.md`), the
rsdl rewrite decisions (`2026-09-12-rsdl-rewrite-decisions.md`) and the two
interface id study reports (`2026-09-12-interface-id-study.md` and
`2026-09-12-interface-id-study-2.md`) — was archived verbatim on 2026-11-18,
once the work it directed landed. The durable records are
[the rsdl language reference](../specification/rsdl-language-reference.md)
v0.2.0 for the language surface,
[ADR-0022](../decisions/ADR-0022-rsdl-system-in-the-ir.md) and
[the rsdl implementation technote](../technotes/rsdl-implementation.md) for the
IR and the lowering, [ADR-0014](../decisions/ADR-0014-ir-encodings.md) decision
15 and [ADR-0015](../decisions/ADR-0015-qos-absorption-and-rpc-bounds.md) (the
2026-09-15 interface lock amendment) for the interface numbers and the catalog
hash,
[ADR-0020](../decisions/ADR-0020-third-encoding-runtime-layering-and-plugin-system.md)
for the release scope's encodings, layering and plugin system,
[the topology vocabulary technote](../technotes/topology-vocabulary.md) for the
nouns, and [the roadmap](../ROADMAP.md), whose two steps come from the release
scope. The reference cites the notes' `D-n` and `V-nn` ids, and they resolve in
the archived notes.

The family general form (`family-general-form.md`) was ratified rather than
archived: it graduated into
[`../specification/family-general-form.md`](../specification/family-general-form.md)
on 2026-10-15, as version 0.3.0, edited to match the system as built.

- The concept note `ridl-family-concept.md` moved to
  [`../technotes/ridl-family-concept.md`](../technotes/ridl-family-concept.md)
  on 2026-11-18, as a technote with a status banner; it is background, and
  nothing binds to it.
- **skill-ridl-authoring-outline.md** — the outline of the authoring skill,
  archived on 2026-11-22 with its status banner updated. It is background only;
  see [`../archive/README.md`](../archive/README.md) for its durable records.
  The owner dropped the judge check (task 12 of the archived plan) on
  2026-11-19, and driftsys/ridl#1401 is closed.
- Four 2026-08-03 design notes (ir-protobuf-encodings, rpc-response-bound,
  multi-interface-services, schema-projection) are archived, gardened into
  ADR-0014, ADR-0015 and ADR-0016 — see
  [`../archive/README.md`](../archive/README.md) for what each became.
- **2026-09-08-ridl-rt-design.md** — proposes `ridl-rt`, the runtime library
  every generated package links, and records a **scope decision**: ridl owns
  types, interactions and system, and descopes the engine. The store, the
  seqlock, the frame protocol, the subscription table, the platform traits and
  the sans-IO session leave for external packages, to be revisited when rmdl
  lands, because they are deployment decisions rather than language ones and
  execution is rmdl's subject. §0 lists which ADR-0018 decisions survive (3, 4,
  5, 6, 13, 15, 17, 18), which leave (2, 7, 8, 11, 12, 16) and which split (10),
  and Epic 11 collapses to this library, the two codecs and the deployment
  schema. The library itself: identity and the §3.1 envelope, `Provenance` +
  `Freshness` + `Sample`, `Payload<E: Encoding>` with `verify`/`decode`
  separated behind a private-constructor `Ref`, `Inline` for one-size payloads,
  per-kind interaction descriptors, and seven pulled ports — with `scan` and
  `generation` demoted to a `ScannableSignals` extension because they presume a
  walkable store rather than an interaction semantic. Structural verification
  stays flatc's and ridl emits only the typl checks; nothing on the path needs
  `unsafe`; `Access::CHECKED` defaults true and is skipped only on a
  measurement. Rules `RA-01..36`, nine opens. First implementation is the first
  runtime, from the first consumer. **Not ratified** — but the ADR-0018
  amendment it implies (RA-X10) is written: that record's 2026-09-12 amendments
  retire the `ridl-rt` name collision and amend its decisions 3, 6, 15, 16
  and 17. Amended 2026-09-12 in four places (see its own header). For `ridl-rt`
  0.1, this note is superseded by
  [ADR-0021](../decisions/ADR-0021-ridl-rt-0.1-api-and-release.md) and
  [the `ridl-rt` design record](../design/ridl-rt.md); its numbered rules
  (`RA-nn`) that concern the codecs, the engine and the runtimes remain working
  memory here for the Epic 11 stories that take them. It is accepted debt while
  the codec and engine stories it serves are parked.

ridl-boundary-model-review.md, superseded by ADR-0012, is archived too — see
[`../archive/README.md`](../archive/README.md). So is
2026-09-20-lane-k-driver.md, the lane K driver, which was the one document here
held back while its own note and plan were archived, because a stage was left to
run; lane K closed on 2026-09-21 and it was archived with them. The lane F
driver, its async-face design note, and its plan were archived on 2026-09-28,
when story E11.21 landed and their material was gardened into the durable
records the design note and driver name. The face-fixed-methods design note
(`2026-09-28-face-fixed-methods-traits-design.md`, driftsys/ridl#580) was
archived the same day, when its implementation landed and it was gardened into
ADR-0023 decision 7 and ADR-0021 decision 19 — see
[`../archive/README.md`](../archive/README.md). The catalog-per-unit design and
its plan (`2026-10-08-catalog-per-unit-design.md`,
`2026-10-08-catalog-per-unit-plan.md`) were archived on 2026-10-09 with the
execution handoff and the Kotlin heads-up and release-note draft
(`2026-10-08-catalog-per-unit-handoff.md`, `catalog-per-unit-handoff.md`), when
the work landed and its material was gardened into ADR-0002, ADR-0014 decision
15, ADR-0015, ADR-0022 decision 6 and the design records they name.

The typl value objects design and plan (`typl-value-objects-{design,plan}.md`)
were archived on 2026-11-12, once the Rust half of Epic 10 landed (the
TypeScript half moved to step 2, see [the roadmap](../ROADMAP.md));
[ADR-0013](../decisions/ADR-0013-codegen-backend-scope.md) decision 8 and
[typl §5.7](../specification/typl-language-reference.md) are their durable
records.

The size rules plan (`2026-10-30-size-rules-plan.md`) was archived on
2026-10-30, once the work landed;
[ADR-0030](../decisions/ADR-0030-transfer-and-bound-limits.md) and the records
its Status names are the durable records. Its postponed companion,
`2026-10-28-payload-ceilings-postponed.md`, was archived on 2026-12-11; its
section 1 (platform configuration of the ceilings) stays deferred, and the
"Alternatives considered" section of ADR-0030 records that.

The devex and agent tracks brief (`2026-10-03-devex-and-agent-tracks-brief.md`)
was archived verbatim on 2026-12-11, once all of its work shipped;
[ADR-0025](../decisions/ADR-0025-workspace-aware-mcp-tools.md),
[ADR-0026](../decisions/ADR-0026-doc-comments.md),
[ADR-0028](../decisions/ADR-0028-docs-in-generated-code.md),
[ADR-0035](../decisions/ADR-0035-authoring-skill-and-evals.md) and
[`../design/mcp-workspace-tools.md`](../design/mcp-workspace-tools.md) are its
durable records.

The inline service faces design and plan
(`2026-11-29-inline-service-faces-{design,plan}.md`) were archived verbatim on
2026-12-11, once the work landed (driftsys/ridl#1485, pull request
driftsys/ridl#1487, commit 6b90506a9);
[`../design/interaction-face.md`](../design/interaction-face.md) is their
durable record.

The inline lint directives plan (`2026-10-30-inline-lint-directives-plan.md`)
was archived on 2026-10-31, once the work landed (driftsys/ridl#1124);
[ADR-0024](../decisions/ADR-0024-lint-registry-and-levels.md) (decision 2,
decisions 17 to 19 and the Status paragraph) and
[the lints chapter](../book/lints.md) are the durable records.

The streams stages 1 and 2 plan (`2026-10-31-streams-stages-1-2-plan.md`) was
archived on 2026-11-01, once the work landed (driftsys/ridl#1154). The streams
design is now in [the archive](../archive/2026-10-31-streams-design.md); its
as-built sections record the completed implementation (driftsys/ridl#1116).

The streams stage 3 plan (`2026-11-01-streams-stage-3-plan.md`) was archived on
2026-11-01, with the pull request that builds it (driftsys/ridl#1171);
[`../design/interaction-face.md`](../design/interaction-face.md) is its durable
record. The archived streams design records the subsequent implementation.

The streams stage 4 plan (`2026-11-01-streams-stage-4-plan.md`) was archived on
2026-11-02, once the work landed (driftsys/ridl#1182);
[the frame specification](../specification/frame-specification.md),
[`../design/ridl-transport-ws.md`](../design/ridl-transport-ws.md) and
[`../design/ridl-transport-ws-ts.md`](../design/ridl-transport-ws-ts.md) are its
durable records. The archived streams design records the subsequent
implementation.

The streams stage 5a plan (`2026-11-02-streams-stage-5a-plan.md`) was archived
on 2026-11-04, once the work landed (driftsys/ridl#1222);
[`../design/interaction-face.md`](../design/interaction-face.md),
[`../design/ridl-rt.md`](../design/ridl-rt.md),
[ADR-0032](../decisions/ADR-0032-byte-streams.md) and
[the frame specification](../specification/frame-specification.md) are its
durable records. The archived streams design records the subsequent
implementation.

The proto3 model projection design and plan
(`2026-11-18-proto3-model-projection-{design,plan}.md`) were archived on
2026-11-19, once both pull requests of driftsys/ridl#1413 had landed;
[`../design/codegen-plugins.md`](../design/codegen-plugins.md),
[`../design/proto3-codec.md`](../design/proto3-codec.md) and the 2026-11-19
amendments of
[ADR-0020](../decisions/ADR-0020-third-encoding-runtime-layering-and-plugin-system.md)
are their durable records.

## Files that stay after the 0.10.0 gardening pass (2026-10-13)

Each file below was read against the code and the issue tracker on 2026-10-13
and was not archived. The reason is stated once per file or group.

- **2026-10-07-generated-observation-design.md** and
  **2026-10-07-generated-observation-plan.md** — optional trace spans from the
  generated Rust face, driftsys/ridl#754. Open and not scheduled; the generated
  crate has no `__observe` module. Accepted debt.
- The formatter unit (`fmt-ridl-rsdl-{layout,plan,decisions,review}.md` and
  `fmt-ridl-rsdl-evidence/`, driftsys/ridl#387) was gardened and archived
  verbatim to [`../archive/`](../archive/) on 2026-11-18. Its canonical layout
  rules are in [`../design/ridl-fmt-layout.md`](../design/ridl-fmt-layout.md).
- **2026-09-21-nested-interface-design.md** — a design note that had not
  graduated into an amendment of ADR-0015. It was taken on 2026-10-26 as E2.14
  (driftsys/ridl#1084). Its language surface landed in pull request
  driftsys/ridl#1483, recorded by
  [ADR-0037](../decisions/ADR-0037-nested-interface-members.md). Its section
  4.6, the Rust face, landed as stage 1 (pull request driftsys/ridl#1517),
  recorded by [ADR-0038](../decisions/ADR-0038-nested-members-rust-face.md). It
  stays here until the remaining outputs land, which driftsys/ridl#1512 tracks
  with its sub-issues driftsys/ridl#1522 to driftsys/ridl#1528. Its section 4.8,
  the bounded form, is driftsys/ridl#1529.
- **2026-10-20-ridl-probe-design.md** — the design for driftsys/ridl#1007, which
  is open. Accepted debt: the implementation is not scheduled.
- **2026-11-29-service-lifecycle-design.md** — a draft that awaits the owner's
  approval. It is planned after the timed producer and the component attach,
  which have landed.
- **2026-11-08-typescript-lane-driver.md** — the driver of the open TypeScript
  work: track D (driftsys/ridl#288, driftsys/ridl#290, driftsys/ridl#291), C5
  and C6 (driftsys/ridl#989, driftsys/ridl#992), and the backend debt
  driftsys/ridl#1028 and driftsys/ridl#1029. Tracks A, B and the rest of C
  landed.

The streams stage 5b plan (`2026-11-04-streams-stage-5b-plan.md`) was archived
on 2026-11-04, once the work landed (driftsys/ridl#1241);
[`../design/ridl-transport-ws.md`](../design/ridl-transport-ws.md),
[`../design/ridl-transport-ws-ts.md`](../design/ridl-transport-ws-ts.md),
[ADR-0032](../decisions/ADR-0032-byte-streams.md) and
[the frame specification](../specification/frame-specification.md) are its
durable records. The streams design is archived.

The streams stage 6 plan (`2026-11-04-streams-stage-6-plan.md`) was archived on
2026-11-05, once the work landed (driftsys/ridl#1253);
[`../design/ts-codec-table.md`](../design/ts-codec-table.md),
[`../design/ridl-transport-ws-ts.md`](../design/ridl-transport-ws-ts.md),
[ADR-0032](../decisions/ADR-0032-byte-streams.md),
[ADR-0028](../decisions/ADR-0028-docs-in-generated-code.md) and
[the generated code chapter](../book/generated-code.md) are its durable records.
The archived streams design records the as-built result.

The TypeScript signal check design (`2026-11-09-ts-signal-check-design.md`) was
archived on 2026-11-09, once the work landed (driftsys/ridl#1236);
[`../design/ridl-transport-ws-ts.md`](../design/ridl-transport-ws-ts.md),
[`../design/ts-codec-table.md`](../design/ts-codec-table.md) and
[the generated code chapter](../book/generated-code.md) are its durable records.

The TypeScript wasm codec design (`2026-10-21-ts-wasm-codec-design.md`) was
archived verbatim on 2026-11-12, after the work it covers landed (the wasm
module, the runtime package, the cabin demos and the codec table);
[`../design/ts-codec-table.md`](../design/ts-codec-table.md),
[`../design/ridl-transport-ws-ts.md`](../design/ridl-transport-ws-ts.md),
[ADR-0020](../decisions/ADR-0020-third-encoding-runtime-layering-and-plugin-system.md)
(open items 4 and 6, amended 2026-11-12) and
[the generated code chapter](../book/generated-code.md) are its durable records.

The toolchain pin design and plan (`2026-11-25-toolchain-pin-{design,plan}.md`)
were archived on 2026-11-25, after the implementation tests passed on the
development branch (driftsys/ridl#1476, pull request driftsys/ridl#1479); this
is not a merge or release claim.
[ADR-0036](../decisions/ADR-0036-workspace-toolchain-pins.md),
[`../design/toolchain-directory.md`](../design/toolchain-directory.md) and
[the release pin chapter](../book/release-pin.md) are their durable records.

The toolchain follow-ups design and plan
(`2026-11-25-toolchain-followups-{design,plan}.md`) were archived on 2026-11-25,
after the implementation tests passed on the development branch
(driftsys/ridl#1477, pull request driftsys/ridl#1481); this is not a merge or
release claim. [ADR-0036](../decisions/ADR-0036-workspace-toolchain-pins.md),
[`../design/toolchain-directory.md`](../design/toolchain-directory.md),
[the release pin chapter](../book/release-pin.md) and
[the distribution technote](../technotes/toolchain-distribution.md) are their
durable records.

The generated component attach design and plan
(`2026-11-27-component-attach-tables-design.md` and
`2026-11-29-component-attach-plan.md`) were archived on 2026-11-30, after the
implementation tests passed on the development branch; this is not a merge or
release claim. The 2026-11-30 amendment of
[ADR-0021](../decisions/ADR-0021-ridl-rt-0.1-api-and-release.md),
[`../design/ridl-rt.md`](../design/ridl-rt.md) and
[the generated code chapter](../book/generated-code.md) are their durable
records.

The timed bind plan (`2026-11-30-timed-bind-plan.md`) was archived on
2026-11-30, after the implementation tests passed on the development branch;
this is not a merge or release claim.
[The generated code chapter](../book/generated-code.md) and the crate
documentation of `ridl-rt-timed` are its durable records.

The nested interface members design and plan
(`2026-11-26-nested-interface-members-design.md` and
`2026-11-28-nested-interface-members-plan.md`) were archived on 2026-12-01,
after the implementation tests passed on the development branch
(driftsys/ridl#1084, pull request driftsys/ridl#1483); this is not a merge or
release claim. [ADR-0037](../decisions/ADR-0037-nested-interface-members.md),
§11, §14 and §16.4 of
[the ridl language reference](../specification/ridl-language-reference.md) and
[the nested members chapter](../book/nested-members.md) are their durable
records. The 2026-09-21 nested interface design note stays here; see its entry
above.

The sent-call outcome design and plan
(`2026-12-09-port-owns-sent-call-outcome-{design,plan}.md`) were archived on
2026-12-09, after the implementation tests passed on the development branch
(driftsys/ridl#1514); this is not a merge or release claim. The 2026-12-09
amendments of [ADR-0021](../decisions/ADR-0021-ridl-rt-0.1-api-and-release.md)
and [ADR-0023](../decisions/ADR-0023-interaction-face-generation.md) and
[the interaction face record](../design/interaction-face.md) are their durable
records.

The nested members Rust face design and plan
(`2026-12-01-nested-rust-face-design.md` and
`2026-12-10-nested-rust-face-plan.md`) were archived on 2026-12-10, after the
implementation tests passed on the development branch (driftsys/ridl#1512, stage
1); this is not a merge or release claim.
[ADR-0038](../decisions/ADR-0038-nested-members-rust-face.md), the 2026-12-10
amendments of [ADR-0037](../decisions/ADR-0037-nested-interface-members.md) and
[ADR-0021](../decisions/ADR-0021-ridl-rt-0.1-api-and-release.md),
[the interaction face record](../design/interaction-face.md) and
[the catalog descriptor record](../design/catalog-descriptor.md) are their
durable records.

The per-instance commit design and plan
(`2026-12-12-per-instance-commit-{design,plan}.md`) were archived on 2026-12-12,
after the implementation tests passed on the development branch
(driftsys/ridl#1518); this is not a merge or release claim. The 2026-12-12
amendment of [ADR-0038](../decisions/ADR-0038-nested-members-rust-face.md)
(decisions 5 and 10, and the alternatives considered), the 2026-12-12 amendments
of [ADR-0037](../decisions/ADR-0037-nested-interface-members.md) and
[ADR-0021](../decisions/ADR-0021-ridl-rt-0.1-api-and-release.md),
[the `ridl-rt` record](../design/ridl-rt.md) and
[the interaction face record](../design/interaction-face.md) are their durable
records.

The deployment nested members design and plan
(`2026-12-14-deployment-nested-{design,plan}.md`) were archived on 2026-12-17,
after the implementation tests passed on the development branch
(driftsys/ridl#1527); this is not a merge or release claim. The "Nested
instances" decision of
[the deployment descriptor record](../design/deployment-descriptor.md), the
2026-12-17 amendments of
[ADR-0038](../decisions/ADR-0038-nested-members-rust-face.md),
[ADR-0037](../decisions/ADR-0037-nested-interface-members.md) and
[ADR-0022](../decisions/ADR-0022-rsdl-system-in-the-ir.md) and
[the nested members chapter](../book/nested-members.md) are their durable
records.

The plugin nested members design and plan
(`2026-12-14-plugin-nested-{design,plan}.md`) were archived on 2026-12-17, after
the implementation tests passed on the development branch (driftsys/ridl#1526);
this is not a merge or release claim. The section "Nested interface members" of
[the codegen plugin record](../design/codegen-plugins.md), the 2026-12-17
amendments of [ADR-0038](../decisions/ADR-0038-nested-members-rust-face.md) and
[ADR-0037](../decisions/ADR-0037-nested-interface-members.md) and
[the plugin chapter](../book/codegen-plugins.md#nested-members) are their
durable records.

The timed producer design and plan (`2026-11-26-timed-producer-design.md` and
`2026-11-29-timed-producer-plan.md`) were archived on 2026-12-19, after the work
landed in `crates/ridl-rt-timed` (driftsys/ridl#1484, driftsys/ridl#1498,
driftsys/ridl#1505 and driftsys/ridl#1509); this is not a release claim.
[The `ridl-rt-timed` record](../design/ridl-rt-timed.md) is their durable
record, with the decisions D-1 to D-49, the state machines and the open items.

The TypeScript nested interface of another package design and plan
(`2026-12-21-ts-nested-foreign-{design,plan}.md`) were archived on 2026-12-22,
after the implementation tests passed on the development branch
(driftsys/ridl#1540); this is not a merge or release claim. The 2026-12-22
amendments of [ADR-0038](../decisions/ADR-0038-nested-members-rust-face.md) and
[ADR-0037](../decisions/ADR-0037-nested-interface-members.md),
[the codec table record](../design/ts-codec-table.md) and
[the nested members chapter](../book/nested-members.md) are their durable
records.

The design and plan of streams of nested interface members for Rust
(`2026-12-21-nested-streams-{design,plan}.md`) were archived on 2026-12-22,
after the implementation tests passed on the development branch
(driftsys/ridl#1516); this is not a merge or release claim. The 2026-12-22
amendments of [ADR-0038](../decisions/ADR-0038-nested-members-rust-face.md) and
[ADR-0021](../decisions/ADR-0021-ridl-rt-0.1-api-and-release.md),
[the interaction face record](../design/interaction-face.md) and
[the nested members chapter](../book/nested-members.md) are their durable
records.

The design and plan of streams of nested interface members for TypeScript
(`2026-12-22-ts-nested-streams-{design,plan}.md`) were archived on 2026-12-22,
after the implementation tests passed on the development branch
(driftsys/ridl#1552); this is not a merge or release claim. The 2026-12-22
amendments of [ADR-0038](../decisions/ADR-0038-nested-members-rust-face.md) and
[ADR-0037](../decisions/ADR-0037-nested-interface-members.md),
[the codec table record](../design/ts-codec-table.md) and
[the nested members chapter](../book/nested-members.md) are their durable
records.

The stream slot memory design and plan
(`2026-12-22-stream-slot-memory-{design,plan}.md`) were archived on 2026-12-23,
after the implementation tests passed on the development branch
(driftsys/ridl#1554); this is not a merge or release claim. The 2026-12-22
amendment of [ADR-0038](../decisions/ADR-0038-nested-members-rust-face.md), the
2026-12-22 amendment of
[ADR-0021](../decisions/ADR-0021-ridl-rt-0.1-api-and-release.md),
[the interaction face record](../design/interaction-face.md),
[the generated code chapter](../book/generated-code.md) and
[the nested members chapter](../book/nested-members.md) are their durable
records.

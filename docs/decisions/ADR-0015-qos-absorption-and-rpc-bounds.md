# ADR-0015 — QoS absorption, RPC bounds, and the interface as the unit

## Status

Accepted — 2026-08-04. Scope: the contract-level timing surface for RPC, the
coherence rule, and the composition of interfaces into a service. It is not
epic-scoped: it binds the language surface until superseded, in the way ADR-0011
and ADR-0012 do.

**Amended 2026-10-09 — the lock amendments of 2026-09-15: the lock is per
unit.** Every place in them that read "its package's `interfaces.lock`" now
reads "its unit's `interfaces.lock`" and an interface number is scoped to the
unit. A unit is a manifest and the source packages in its tree
([ADR-0002](ADR-0002-module-system.md) §1); the lock model is in ridl §11.

**Amended 2026-11-28 by [ADR-0037](ADR-0037-nested-interface-members.md):**
decision 16's address gains a path below the interface, and decision 17's
allocation rule gains the instance case of a nested interface member.

Supersedes nothing. It answers ridl §17.5 open question 5 (QoS), closes ridl
§17.3 open question 3 (the grouping construct), and supplies a better answer to
ridl §17.2 (interaction-set reuse) than the candidate recorded there.

The reasoning trail is two design notes —
[`docs/archive/2026-08-03-rpc-response-bound-design.md`](../archive/2026-08-03-rpc-response-bound-design.md),
which decides the composition in its §11.1, and
[`docs/archive/2026-08-03-multi-interface-services-design.md`](../archive/2026-08-03-multi-interface-services-design.md),
which is the design pass that decision called for. Both are ratified here.

**Why one record rather than two.** The response-bound note names ADR-0015 as
carrying "the absorption principle, the RPC bounds, the coherence rule, and the
kind-aware diff direction", and leaves the composition to a design pass. That
pass produced no independent subject: the coherence rule is stated at the
_interface_ grain, and at the one-interface-per-service restriction the
interface grain and the service grain pick out the same set, so the rule cannot
be exercised until the restriction is lifted. Composition is what makes
decisions 9 and 11 — the coherence rule and the generation unit — mean anything.
Splitting them would put a decision in one record and its precondition in
another. `docs/ROADMAP.md` records two ADRs falling out of the four design
notes, and this is the second of the two.

**Decision 20 is new here, not ratified from a note.** Neither note carries an
IR section for the `Service` message; the multi-interface note's §2.4 lists the
typed-AST, checker, lowering, backend, and diff costs and stops there. The
retirement of the `oneof` field numbers follows from the grammar change and is
recorded so the implementer does not have to decide it mid-story.

This ADR was accepted under the delegated authority recorded in
[ADR-0005](ADR-0005-agent-enablement.md)'s working model — the notes were
written for review, and execution of roadmap stories E9.4 to E9.6 needs the
decisions fixed rather than pending.

**Amendment (2026-09-15) — the interface lock.** The lock design
([`docs/archive/2026-09-13-lock-design.md`](../archive/2026-09-13-lock-design.md)
§7, §9 and §10, which applies rsdl decision D-7) gives every interface a number
from its unit's `interfaces.lock` and retires the slot model of a service's
list. Decisions 12, 15, 17, 18, 19, 20 and 24 changed with it; each change is
written into its decision below, dated, and "Documents to amend" and open item 1
carry the same date. Decisions 10, 13, 14 and 16 are unchanged by the lock. Two
further dated paragraphs, in decisions 9 and 10, follow this record's citations
into the rsdl reference v0.2.0 (rewritten 2026-09-13), which renumbered the
sections they name and reserved two of the codes.

**Amendment (2026-09-16) — the coherence group's identity.** The ridl §17
disposition pass (story driftsys/ridl#319) found the last sentence of decision
9's quoted rule still identifying the coherence group by the interface name,
which the lock's decision 17 had already replaced as a binding key. Decision 9
carries the dated paragraph, and "Documents to amend" carries the row.

Amended 2026-10-05 — decision 21: the event ring depth stays derived, is
tabulated into the codegen request, and is declarable as an rsdl deployment
override (driftsys/ridl#715).

Amended 2026-10-06 — decisions 4, 6, 7 and 8: a `command` or `query` takes a
default response bound, like a signal or event, and `default_applied` can be
true on an RPC (driftsys/ridl#741).

Amended 2026-11-18 — decisions 12, 14, 15 and 16, by
[ADR-0034](ADR-0034-service-declaration-names.md) (driftsys/ridl#1390): a
service is declared with one `CamelCase` name, and its global name is its
package followed by that name. The grammar of decisions 12 and 14 names a
`CamelCase_id` instead of a `DottedName`, the `service:` key of decision 15
holds the global name, and the member address of decision 16 is
`package.Name.member`. Each decision carries a dated paragraph.

## Context

The question that produced both notes: can ridl be the single source of truth
for generating a signal store and an event/command/query dispatcher, and if the
backend carries QoS, must ridl grow a QoS surface?

One test decides every candidate below. It is the deletion test of general form
§4.1 applied to policy rather than to syntax:

> A fact belongs in the contract if a store or a dispatcher cannot be generated
> without it. A fact that reaches no generated code is not a contract term,
> whatever it is called.

Mapping the DDS policy set against ridl as it stands, ten of the thirteen
contract-bearing policies are already covered, several more strongly than DDS
provides them: the interaction kind is the reliability class (§3), §4.4 is
transient-local durability, §9's `max` is DEADLINE and LIFESPAN, §9's `min` is
TIME_BASED_FILTER, §4.2 is OWNERSHIP by construction, §3.1's envelope is
DESTINATION_ORDER, and typl's bounded collections are RESOURCE_LIMITS. Of the
remaining three, history is deliberately out of scope (§4, §5.1), persistent
durability is deferred as debt by ADR-0008 decision 3, and LATENCY_BUDGET wants
no analogue because the DDS specification declines to make it a commitment.

Exactly one row is a genuine gap, and it is not a DDS QoS policy at all: the
**RPC reply timeout**, which lives in DDS-RPC, and whose relatives are gRPC's
deadline, SOME/IP's configured timeout, and AIDL's transaction timeout. ridl §9
gives pub/sub a contract-level view of transport health and §10.3 says so
directly; RPC gets nothing. A `signal` carries a staleness bound that defines
"late" for the observability plane, while a `query` that must answer within 50
ms has nowhere to say so, and every caller invents its own timeout.

Separately, a service admits exactly one named shape or one inline shape. That
restriction makes the coherence group, the generation unit, and the service
indistinguishable, so no claim about any of the three can be exercised.

## Decision

1. **ridl expresses QoS as semantic obligation, never as a transport knob.** A
   binding maps each obligation onto its native QoS; a transport lacking the
   mechanism either satisfies the obligation by construction or fails at bind
   time.

   This is what preserves the §1.1 transport-neutrality claim. The same contract
   binds to SOME/IP, proto/gRPC, DBC, AIDL, MQTT, or an in-process broker
   without carrying any of their vocabulary, because it carries none of their
   mechanisms — only the outcomes a consumer may rely on. The wording of ridl
   §17.5 changes from **exclusion** to **absorption**: the boundary it draws is
   correct, the description of it is not. A QoS block would invert this, putting
   twenty-two orthogonal degrees of freedom into a contract that must also bind
   to CAN, which ridl Appendix F already names as the lesson DDS teaches
   against.

2. **`command` and `query` admit the range form of the §9 timing annotation, and
   only the range form.** No grammar change: `family.ungram` already carries
   `Timing?` on both `CommandDef` and `QueryDef`, because §9.2 deliberately
   admits the annotation on every kind so the narrowing is a semantic rule with
   a semantic message rather than a parse error. The half-open spellings §9
   already defines carry the two partial cases — `@[..100ms]` is a response
   bound with no throttle, `@[20ms..]` a throttle with no bound.

3. **The two bounds keep their generic §9 meaning, and the per-kind consequence
   is derived from the declaring keyword.** RPC extends the existing table
   rather than carving an exception out of it:

   | Bound                   | `signal` (state) | `event` (occurrence) | `command` / `query` (call)                            |
   | ----------------------- | ---------------- | -------------------- | ----------------------------------------------------- |
   | `min` — rate floor      | debounce         | throttle             | **call throttle** — the caller must not call faster   |
   | `max` — staleness bound | refresh ceiling  | TTL                  | **response bound** — the provider must respond within |

   `min` on an RPC constrains the **caller**, not the provider. That is not an
   inconsistency: §9's `min` always constrains whoever initiates, and on an RPC
   the initiator is the consumer. It is enforceable at the provider's admission
   point, and it is what a rate-limiting binding already implements.

   `max` is a **response** bound, not a delivery bound. What responding means is
   derived per kind: for a `query` it is the reply; for a `command` it is
   acceptance — the acknowledgment of §6.1 — since §6.1 promises no execution
   outcome. The specification must state the `command` case explicitly rather
   than gloss it: acceptance covers admission and queueing at the provider but
   **not** execution.

   A pure delivery bound was rejected. Delivery latency is a property of the
   link, so a per-interaction delivery bound would declare the same number on
   every declaration in the package and carry no information. Response time is
   what varies per interaction, which is why gRPC, DDS-RPC, and AIDL all bound
   the whole call.

4. **Warned, and defaulted.** An RPC with no declared response bound draws a
   warning, and an active profile may escalate that warning to an error — the
   same two-step §9.1 already gives an untimed signal or event. It also receives
   a **default** response bound: the package's `[defaults] command_timing` or
   `query_timing`, else the workspace's value of the same key, else the built-in
   `[..1s]` for a `command` and `[..3s]` for a `query`. Each key resolves on its
   own, as `timing` does for a signal or event. The first version of this
   decision refused a default, because no generic value is plausible and an
   invented bound is a promise nobody made. A default is not invented: the
   package declares it in its manifest, the reference documents the built-in,
   and both sides read the resolved bound from the catalog. An author who wants
   every call bound explicitly sets `missing-response-bound = "deny"`, which
   turns an untimed call into an error. A default fills `max` only: a member
   written `@[20ms..]` keeps its `min` and takes `max` from the default, and a
   default's `min` applies only to a member with no annotation. Changing a
   configured default is a contract change, as it is for `timing`.

   The warning is about `max` specifically, not about the annotation:
   `@[20ms..]` declares a throttle and no response bound, so it warns exactly as
   a bare undecorated RPC does. A missing `min` draws nothing, because an
   unbounded call rate is the sensible default and is what every RPC has today.

5. **Strict periodic stays signal-only.** `@Xms` on a `command` or `query` is an
   error. A caller is not isochronous by contract, and §9 already admits the
   strict-periodic mode on `signal` alone.

6. **Diagnostics: one code minted, two rules moved in opposite directions.**

   - **RIDL-112 is minted** — `command` or `query` with no declared response
     bound. Severity warning, escalated to error where the active profile
     requires it. It is the RPC counterpart of RIDL-100 and deliberately not
     RIDL-100 itself, which is bound to the `timing` default and to a signal or
     event. After the amendment of decision 4 it reports that the call took the
     default response bound. RIDL-111 is unavailable: ADR-0008 decision 21
     allocated it to the interface-used-as-a-type error, so 112 is the first
     free code in the band.
   - **RIDL-106 narrows.** It currently covers a timing annotation on `command`,
     `query`, and `fixed`, plus an attribute block on `fixed`. It keeps `fixed`
     in both halves and drops the two RPC kinds.
   - **RIDL-103 widens**, from "strict periodic `@Xms` on `event`" to "strict
     periodic `@Xms` on a kind other than `signal`". It is the same rule — the
     isochronous mode belongs to state alone — now stated over the three kinds
     it excludes instead of one. Widening a rule to more kinds is neither a
     renumber nor a reuse, so it stays inside typl §16's lifecycle discipline,
     and it is the exact mirror of RIDL-106's narrowing.

   RIDL-101 (`X > Y`), RIDL-102 (zero or negative duration), and RIDL-108
   (`@[X..X]`, a degenerate range) apply to an RPC unchanged.

7. **IR: `Timing` is reused unchanged**, on two free field numbers —
   `CommandDef.timing = 3` and `QueryDef.timing = 4`. With both bounds admitted
   all four of `Timing`'s fields carry meaning for an RPC: `mode` is always
   `Range`, `min_us` is the call throttle, `max_us` the response bound, and
   `default_applied` means what it means on a signal: at least one bound came
   from a default. A dedicated scalar `budget_us` field was rejected: reusing
   `Timing` keeps one representation of a timing bound in the IR rather than
   two.

8. **diff: a new `Category::RpcBoundChanged`, not a kind-aware branch inside
   `TimingChanged`.** The direction rule does not transfer, and that is what
   forces the separate category. `classify.rs` reads both bounds from the
   consumer's frame, which is right while both constrain the provider — true on
   a `signal` and on an `event`. On an RPC, `min` constrains the consumer, so
   its direction inverts:

   | Change                 | `signal` / `event` | `command` / `query`                                   |
   | ---------------------- | ------------------ | ----------------------------------------------------- |
   | `min` raised           | compatible         | **breaking** — the caller may no longer call as often |
   | `min` lowered          | breaking           | **compatible** — the caller is less constrained       |
   | `max` raised           | breaking           | breaking — a weaker provider promise                  |
   | `max` lowered          | compatible         | compatible — a stronger provider promise              |
   | bound added or removed | breaking both ways | breaking both ways                                    |

   A `default_applied` flip over identical bounds is compatible: a default made
   explicit, or an explicit bound replaced by an equal default. A bound that was
   absent and is now defaulted is a bound added, which is breaking.

   ADR-0012 decision 9 settles the form. Its rule is stated for attribute keys —
   a key with no diff category is classified breaking, never compatible — and
   the principle behind it is that reporting compatible on something the
   classifier does not actually understand is the failure mode to design out. A
   missed branch inside `timing()` fails in exactly that direction: it silently
   inherits the signal rule and calls a raised RPC `min` compatible, when it is
   breaking. A distinct variant fails closed instead, because the three matches
   over `Category` that deny `clippy::wildcard_enum_match_arm` turn a missing
   arm into a compile error rather than a wrong verdict. The cost is one more
   category in a surface that already carries twenty; the benefit is that the
   one part of this change no compiler could catch becomes the one part no
   compiler can miss.

9. **The coherence rule, as normative prose in ridl §14:**

   > The signals of one **provided interface** are published coherently: the set
   > a provider publishes in one step is a set of values it held simultaneously.
   > A consumer reading two or more of them observes such a set wherever the
   > binding preserves the grouping; where a binding cannot, that is a
   > deploy-time constraint, not a weaker contract. The group's identity is the
   > **interface name** where a service names a shape, and the **service name**
   > where the shape is inline.

   The rule is about **production**, and the second sentence is what stops it
   over-promising: the three rules below establish that the provider's published
   set is simultaneous, and they establish nothing about what survives an
   arbitrary transport. Stating only the consumer half would promise delivery
   coherence that decision 10 immediately withdraws.

   The quoted text carries no reference to this record, so it transplants into
   the reference as it stands. Where §14 needs to point at the deploy-time
   constraint, it points at the transport prose decision 10 becomes, not here.

   **Amendment (2026-09-16) — the group's identity is the interface number.**
   The last sentence of the quoted rule is the one the lock changes, and the
   ridl §17 disposition pass (story driftsys/ridl#319) changed it in the
   reference. Decision 17 as amended keys a binding on (unit, interface number),
   and ridl §11 keeps that number across a rename, so identifying the coherence
   group by the interface **name** would make a rename move the group while the
   wire key held. The group is the **provided interface**, identified by its
   number in the unit's `interfaces.lock` — an inline shape included, under its
   `service:` entry — and the interface's name, or the service's dotted name for
   an inline shape, is how the group is written rather than what identifies it.
   Nothing else in this decision changes: the rule is still about production,
   still implicit, and still conditional on the binding for what a consumer
   observes. rsdl §3.2's citation of "ridl §14.5, group identity" for an
   inline-shape service's dotted name stands, because that name is still how the
   group is written.

   It is **implicit, not declared.** Three rules the family already states
   produce it: §4.2 gives every flow exactly one owning provider; a provider
   computes its outputs in one step (rmdl's topological schedule); and each
   provider realizes the service it publishes as a whole (rsdl §5.3, RSDL-502).
   So the values a provider publishes in one step are a simultaneous state by
   construction. Signals publishing at different rates do not break this — in a
   given step some cells are written and others are not, but every value present
   is one that provider held at that step, so the observed set remains a state
   that existed. Declared redundancy (rsdl §10) does not weaken this: the rule
   holds of each provider's published set, which is what a consumer reads.

   **Corrected during E9.5.** An earlier wording said "a service is the
   published unit realized by one provider" and "every value present came from
   the same step". The first is contradicted by ridl §14.5, where two components
   providing one service is declared redundancy rather than a conflict; the
   second is false for a cell not written in the step being read, whose value
   the provider still held but computed earlier.

   Declaring `coherent` would declare a consequence of how the platform
   executes, which is what the general form §4.1 deletion test exists to reject.
   It would also be false in the one place it appeared to help: marking one
   interface coherent would imply the others are not, when all of them are.

   **Amendment (2026-09-15) — the citations into rsdl v0.2.0.** The rsdl
   reference was rewritten as v0.2.0 on 2026-09-13, and three citations above
   are v0.1.0's. The rule this decision leans on — each provider realizes the
   service it publishes as a whole — is now rsdl §8: every service in the
   closure is offered by exactly one closure component, and two is RSDL-502;
   "rsdl §5.3" names that rule's old home. Redundancy is derived, never
   declared: a component with more than one instance is a redundant provider set
   (rsdl §7), and the v0.1.0 `redundant` keyword is retired (RSDL-950), so
   "declared redundancy (rsdl §10)" reads as that derived set, and the argument
   holds unchanged — the rule is over each instance's published set, which is
   what a consumer reads. The E9.5 correction's reading of ridl §14.5, two
   components providing one service, is what rsdl v0.2.0 refuses with RSDL-502;
   ridl §14.6 still describes it, and the ridl finalization (stage L5) owns that
   reconciliation.

10. **Production coherence and delivery coherence are different, and the
    difference is a demand on every transport mapping.** The provider producing
    a coherent set is implicit; whether a consumer observes it coherently
    depends on the binding — one versioned block on shared memory, GROUP-scope
    PRESENTATION with `coherent_access` on DDS, per-field only on SOME/IP,
    within one frame only on a static bus. This is a demand no binding author
    can currently discover, because nothing in the reference states it. Where a
    consumer needs the guarantee to survive an arbitrary binding, the answer is
    the struct idiom of §17.3 — one payload on one channel is atomic everywhere
    — which closes §17.3 open question 3. Where a binding cannot preserve it,
    that is a deploy-time constraint, with the exact precedent §14.5 sets for a
    statically deployed service's control API, and rsdl owns it (E6.8,
    RSDL-801/803).

    **Amendment (2026-09-15) — RSDL-801 and RSDL-803 are reserved.** rsdl v0.2.0
    derives no posture: the timing-feasibility check (RSDL-801) and the
    RPC-on-a-static-bus constraint (RSDL-803) reopen together with a bus-class
    backend, and the two codes stay reserved until then (rsdl §12, §16.2). The
    demand on every transport mapping stands, and rsdl still owns the
    deploy-time constraint; the codes that will state it are not yet in force.

11. **A provided interface is the generation unit; the service is the addressing
    unit.** From one provided interface: one **store** — its signals as one
    coherent block behind a single generation counter, each cell seeded with the
    payload's init value and carrying provenance and the envelope, evaluated
    against its own `max` staleness bound; and one **dispatcher** — its events,
    commands, and queries routed by the interface's single ordinal sequence,
    with typl constraints checked before the handler and the response bound
    applied around it. A service composing three interfaces generates three
    stores and three dispatchers under one logical name.

12. **A service may carry more than one interface.** The grammar becomes a
    comma-separated shape list, where a shape is a `PathType` or a
    `ReservedEntry`:

    ```ungram
    ServiceDef =
      'service' name:DottedName
      ( ':' shapes:ServiceShape (',' shapes:ServiceShape)* ','?
      | '{' (inline_members:InterfaceMember ','?)* '}' )

    ServiceShape =
      PathType
    | ReservedEntry
    ```

    Reusing `ReservedEntry` — already shared by typl's struct and union
    tombstones and by interface bodies — means **service-level `reserved` needs
    no new syntax at all**.

    **Amendment (2026-09-15) — a service's list holds no `reserved` entry.** The
    lock design §9 retires the service-level tombstone with the slot model (rsdl
    decision D-7): a removed interface is retired in the unit's
    `interfaces.lock`, never in the list, so `reserved` in a service's list is a
    parse error and the `ServiceShape` alternation is gone from the grammar:

    ```ungram
    ServiceDef =
      'service' name:DottedName
      ( ':' shapes:PathType (',' shapes:PathType)* ','?
      | '{' (inline_members:InterfaceMember ','?)* '}' )
    ```

    The multi-interface list itself stands, as a set of interface references
    (decision 19 as amended).

    **Amendment (2026-11-18) — the declared name.**
    [ADR-0034](ADR-0034-service-declaration-names.md) decision 1 replaces the
    dotted name with one `CamelCase_id`: ridl reference Appendix C reads
    `service_def = doc_comment? "service" CamelCase_id ( … )`. The syntax tree
    keeps the `ServiceDef` production above unchanged, `name:DottedName`
    included, so that the parser still accepts a dotted name and the checker
    reports it as RIDL-142 (ADR-0034 decision 5). A declared name is a
    `DottedName` of exactly one segment that is a `CamelCase_id`.

13. **Commas are required between shapes**, diverging from the family's optional
    comma convention, and the reason is structural: every other list in the
    grammar is terminated by a closing token — `}` for a body, `)` for a
    parameter list, `]` for an attribute block — and this one is not, because it
    ends where the next declaration begins. It still parses without them,
    because every top-level declaration starts with a keyword and a bare
    `CamelCase` identifier never does. But it parses greedily, so a mistyped
    declaration on a following line (`Struct Foo {` for `struct Foo {`) is
    absorbed as another shape and the error surfaces at the `{` with no
    connection to the mistake. A trailing comma stays optional.

14. **Named shapes or one inline shape, never both.** Mixing raises "which slot
    holds the inline shape" for no gain, and the either/or keeps `ServiceDef` a
    two-branch alternation.

    **Amendment (2026-11-18).** The rule is unchanged. Both forms take the same
    one-identifier name ([ADR-0034](ADR-0034-service-declaration-names.md)
    decision 1): `service Cabin { … }` in package `veh.hvac` has the global name
    `veh.hvac.Cabin`, as `service Cabin : CabinShape` would.

15. **Interface ids follow ridl §11's model exactly, one level up:** 1-based by
    declaration order, append-only, with insertion or reordering shifting ids
    and removal requiring a tombstone to hold the slot. **An inline shape is
    slot 1**, which makes the inline form a degenerate case of the general one
    rather than a separate construct.

    Making the inline shape slot 1 preserves numbering across "extract the
    inline shape into a named interface" but does **not** make that refactor
    compatible, and the specification must not imply that it does: ADR-0008
    decision 4 derives a fallible return's transport identity from the enclosing
    interface name, and an inline shape uses the service's dotted name instead,
    so extraction rewrites the identity of every fallible query in the shape.
    `ridl-diff` already classifies the switch as breaking and is right to.
    Changing that would be a wire-identity decision in its own right and must
    not be taken as a side effect of this one.

    **Amendment (2026-09-15) — the slot model is retired.** An interface's
    number comes from its unit's `interfaces.lock` (lock design §2 and §3; rsdl
    decision D-7), not from its place in a service's list: 1-based per unit,
    allocated by plain `ridl lock` alone, kept across a rename, and retired in
    the lock with the word `retired` — never by a tombstone in the list, which
    holds no slot. A declaration with no entry compiles with a provisional
    number, which carries no identity until `ridl lock` records it. The inline
    shape keeps a number of its own under the service's name, as the entry
    `service:` followed by the service's dotted name; it is no longer "slot 1".
    The extraction paragraph stands: it rests on ADR-0008 decision 4, and
    `ridl lock <pkg> --rename service:veh.hvac.cabin=Cabin` carries the number
    across the refactor without making it compatible.

    **Amendment (2026-11-18) — the key holds the global name.** With
    [ADR-0034](ADR-0034-service-declaration-names.md) decision 7, the inline
    shape's entry is `service:` followed by the service's global name, its
    package and its declared name: `service:veh.hvac.Cabin`. The service's
    "dotted name" above is that global name, and the identity of a fallible
    return in an inline shape derives from it (ADR-0034 decision 8). The
    extraction example reads
    `ridl lock <pkg> --rename service:veh.hvac.Cabin=CabinShape`, because a
    service and the interface it publishes can no longer share a name in one
    package.

16. **Addressing stays flat.** Members remain `service.member`, and a member
    name duplicated across a service's interfaces is a compile error. This keeps
    the property §14.5 calls the point — a dotted member name is an unambiguous
    system-wide address — and leaves every address written today valid. The
    accepted cost is stated rather than discovered: **two independently written
    interfaces that share a member name cannot be composed into one service
    without renaming one of them.**

    **Amendment (2026-11-18).** The address is `package.Name.member`
    ([ADR-0034](ADR-0034-service-declaration-names.md) decision 4), and
    `Name.member` inside the package or after an import. It stays flat: no
    interface name is written between the service and the member. The addresses
    written in the dotted form are not valid after the change; every one is
    rewritten once, by the migration that ADR-0034 decision 10 states.

    **Amended 2026-11-28 (ADR-0037).** The address gains a path below the
    interface, whose length is bounded by the nesting depth and not fixed here:
    `ui.Screen.slots.2.data` for the instance of an indexed nested member and
    `ui.Screen.slot0.data` for a named one, and `ui.Screen.activeSlot` is as
    before. The members of a nested interface are not in the outer scope, so the
    duplicate-member rule of this decision (RIDL-144) does not reach instances:
    a member name that two instances share is two addresses.

17. **Ordinals stay per-interface, and a binding separates the spaces by
    interface name.** Renumbering interactions across a service was rejected: an
    interface's wire identity would then depend on what else the service happens
    to carry, which is the exact coupling §14.1 rejected inheritance to avoid.
    Appendix B already maps a SOME/IP eventgroup to an interface, so a
    multi-interface service maps to several transport-level groupings under one
    logical name. Keying on the interface **name** rather than its list position
    also makes reordering the list invisible to transport identity.

    **Amendment (2026-09-15) — the key is (unit, interface number).** A binding
    keys each per-interface ordinal space on the unit and the interface's
    `interfaces.lock` number, not on the interface name (lock design §7; rsdl
    decision D-7): a rename that keeps its number is then compatible on the wire
    — `interface_renamed` in `ridl diff`, under the heading "compatible on the
    wire, visible in source", since the generated identity-table names change.
    Appendix B's SOME/IP row, "eventgroup = interface", is keyed on the number
    with it; a transport whose eventgroup id is narrower than `u32` checks the
    bound in its backend (lock design §1). Reordering the list stays invisible
    to transport identity, now because the list is a set.

    **Amendment (2026-10-09) — `ridl diff` matches numbers within a unit.**
    `ridl diff` groups the baseline snapshots by `Package.unit` (a snapshot with
    no `unit` is its own unit) and matches a number within its unit. An
    interface that moves to a sibling source package of its unit with its number
    is `InterfaceRenamed`, with catalog names on both sides. A source package
    gone from a living unit is diffed per declaration: its shapes are
    `InterfaceRenamed` or `InterfaceRetired` when the unit accounts for their
    numbers, and `DeclRemoved` otherwise, which `ridl baseline` refuses with
    RIDL-412. A source package whose whole unit vanished is one package-level
    `DeclRemoved`, as before. `ridl baseline` still writes one snapshot per
    source package, because the IR stays per source package; a snapshot per unit
    was rejected because it needs a new IR shape and gives no other benefit. A
    retired entry in the unit's lock carries its qualified name, so it maps back
    to its source package. Merging existing per-package locks without
    renumbering was rejected: a re-baseline is simpler and no published catalog
    needs to keep its numbers.

    **Amended 2026-11-28 (ADR-0037).** The letter of this decision is unchanged:
    a binding keys each ordinal space on the unit and the interface number. The
    allocation rule gains the instance case. Each instance of a nested interface
    member takes its own interface number from the unit's `interfaces.lock`,
    with the ordinal space of the nested interface, under the instance key that
    [ridl reference §11](../specification/ridl-language-reference.md#11-interaction-identity-and-evolution)
    defines.

18. **Diagnostics: three codes minted, two existing codes become per-element.**
    The service codes occupy 140 to 143 and RIDL-112 is minted by decision 6, so
    the free codes begin at 144.

    - **RIDL-144** — duplicate member name across a service's interfaces. Error:
      two interfaces both declaring `status` would give `service.status` two
      referents, which flat addressing cannot express.
    - **RIDL-145** — the same interface named twice in one service. Error, and
      worth its own code rather than falling through to RIDL-144, because
      listing a shape twice makes every member collide, so RIDL-144 alone would
      emit one diagnostic per member and bury the actual mistake.
    - **RIDL-146** — an interface re-declared under a service-level reserved
      name. Error. The analogue of RIDL-401 one level up: a tombstone retires a
      name permanently at the service level as inside an interface body.
    - **RIDL-141** (`service` names a type that is not an `interface`) and
      **RIDL-143** (`service` publishes an `internal` interface) apply per shape
      in the list rather than to a single reference. Neither rule changes; the
      span each reports against does.

    **Amendment (2026-09-15) — RIDL-146 retired.** RIDL-146 is retired by the
    lock (ridl §16.4 keeps its row, marked retired; the number is never reused):
    a service's list holds no tombstone, and a retired interface keeps its entry
    in `interfaces.lock` with the word `retired`, which a later declaration of
    the name does not revive — the old name is free for an unrelated interface,
    which gets its own number (lock design §4). RIDL-144 and RIDL-145 stand;
    RIDL-141 and RIDL-143 stay per element.

19. **diff: five new categories, and `ServiceChanged` narrows.** The verdicts
    are inherited, not invented — each is the service-level reading of the rule
    `classify.rs` already applies to interactions:

    | Category                | Verdict                                                                                                                             |
    | ----------------------- | ----------------------------------------------------------------------------------------------------------------------------------- |
    | `ServiceShapeAppended`  | compatible when the slot it takes was never occupied; breaking when the slot was freed by an untombstoned removal and is now reused |
    | `ServiceShapeInserted`  | breaking always — every later id shifts                                                                                             |
    | `ServiceShapeReordered` | breaking always — ids move                                                                                                          |
    | `ServiceShapeRemoved`   | breaking always — the freed slot becomes reusable, so the id is no longer permanent                                                 |
    | `ServiceShapeRetired`   | compatible always — the sanctioned retirement: the slot stays occupied and every later id holds                                     |

    `ServiceShapeRetired` is the row to read twice. `InteractionRetired` is
    classified compatible today on the reasoning that `ridl-diff` judges **wire
    identity**, not source-level API surface: a consumer of the retired member
    breaks at compile time, but the identity model is intact and every other
    member's wire position holds. The service level inherits that reading
    unchanged.

    `ServiceChanged`'s present rule covers "a changed `interface_ref`, or a
    switch between an interface reference and an inline shape". The first half
    is superseded by the five categories; the second half stays, for the reason
    decision 15 gives. Distinct categories rather than branches follow the same
    ADR-0012 decision 9 argument as decision 8.

    **Amendment (2026-09-15) — a service's list is a set.** The lock design (§7
    and §9) retires the slot model: an interface's number comes from its unit's
    `interfaces.lock`, not from its place in a service's list, so the list is a
    set of interface references and its order carries nothing. The five
    categories above are replaced by two, both compatible:

    | Category                  | Verdict                                                                                                                                                                                                                                                                                              |
    | ------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
    | `ServiceInterfaceAdded`   | compatible always — nothing that existed moved, and the routing key does not contain the service                                                                                                                                                                                                     |
    | `ServiceInterfaceRemoved` | compatible always on the wire — a split into two services is a removal plus an addition, and a consumer that loses its only provider is a wiring error for rsdl, not a package diff — and visible in source, since the `service.member` addresses of that interface stop resolving under the service |

    `ridl diff`'s text report lists `ServiceInterfaceRemoved` under a heading of
    its own, "compatible on the wire, visible in source", after every unheaded
    change; the JSON report carries the category word and no heading field. A
    reorder of the list is no change. `ServiceChanged` keeps only the switch
    between the named list and the inline shape. The paragraph on
    `ServiceShapeRetired` no longer applies: a set holds no tombstone, and a
    removed interface's number stays retired in the lock, not in the list.

20. **IR: the `Service` message reserves its retired field numbers.** The
    current `oneof shape { string interface_ref = 10; Interface inline = 11; }`
    does not survive the change, because a `oneof` member cannot be `repeated`.
    Field numbers 10 and 11 are **reserved** rather than reused, and the shape
    list takes fresh numbers. Nothing is published at version `0.0.0`, so the
    change costs no migration; reserving is the cheap move that keeps a field
    number's meaning permanent by construction rather than by the accident of
    nothing having consumed it yet. This is the treatment ADR-0008 decision 8
    applied when IR v2 took over v1's numbering, generalised into a rule; it is
    new in this record rather than ratified from a note.

    **Amendment (2026-09-15) — `ServiceShape.id` and `ServiceShape.reserved`
    reserved.** With the slot model gone (lock design §9), the same rule applies
    to the fields that carried it: `ServiceShape`'s field 1 (`id`, the slot id)
    and field 12 (`reserved`, the tombstone arm of its `oneof`) are reserved,
    never reused. `Interface` gains `uint32 number = 7` and
    `bool provisional = 8`, set for an inline shape too, and `Package` gains
    `repeated RetiredInterface retired = 5` — the lock's retired entries, name
    and number. D-7 does not list this decision; it changes with the set model.

21. **Event ring depth is derivable wherever both bounds are present, so it is
    not declarable.** An event's `min` is the throttle and its `max` is the TTL,
    so the number of occurrences alive at once is bounded by
    `depth = ceil(max / min)`: `@[50ms..500ms]` can never have more than ten
    live occurrences, because the eleventh cannot exist before the first has
    expired. This is a derived IR fact, the same move ridl already makes for
    wire widths from ranges. It fails only on a half-open range, where one bound
    is unset — and §9.1's defaults mean both bounds are present whenever timing
    was not written explicitly.

    **Amendment (2026-10-05) — derived by the toolchain, declarable in rsdl.**
    The derivation stands and becomes a tabulated value: the deployment section
    of the codegen request carries `ceil(max / min)` for every consumer link of
    an event channel (ADR-0022 decision 11). "Not declarable" is narrowed to
    `ridl`. rsdl's `depth` key, on a `deployment` declaration or a placement
    line, replaces the derived value for the links it covers; a declared value
    below the bound draws RSDL-805, because live occurrences can then be
    dropped. The reconciliation with ADR-0018 decision 12 is recorded under that
    decision. The design note is
    `docs/archive/2026-10-05-layout-inputs-design.md` (D-5 and D-6).

22. **History and replay stay out of the contract.** §4 makes a signal
    latest-value only and §5.1 rules out event replay. The strongest case put
    for contract-level history was crash forensics, which is the observability
    plane by definition: a forensic reader reconstructing a trace is not a
    contract consumer acting on occurrences, and the envelope already carries
    what such a trace needs. A consumer that genuinely needs the last N samples
    of a state value can say so with existing vocabulary — a lookback query
    whose bounded return type carries the depth
    (`query recentSpeed(): [Speed; 1..8]`), where the bound is already an IR
    fact.

23. **The retry-schedule check belongs to a downstream tool, not to `ridlc`.**
    The response bound makes it checkable that a worst-case retry schedule fits
    inside the bound — three attempts at 8 ms and 200 ms cannot fit inside a 50
    ms bound, so the later attempts can never run and the policy states a
    schedule it cannot execute. Running that check means reading the contract's
    IR and a deployment file together. ADR-0008 decision 9 keeps `ridlc` a pure
    source-to-IR function precisely because that is the smallest surface to
    qualify under ISO 26262, and a cross-artifact rule that reads a deployment
    file would enlarge it for one check. The family already resolves this shape
    the same way at §14.5, enforcing at deploy time rather than compile time.

24. **Amendment (2026-08-04) — an interface name must be unique within a
    service, and a retargeted slot is breaking.** The E9.6 review found two
    fail-open defects in the compatibility classifier, and both trace to a hole
    in this record rather than to the implementation alone.

    Decision 17 keys a binding's ordinal spaces on the interface **name**, and
    decision 18 mints RIDL-145 for the same interface listed twice — keyed on
    the canonical **reference**. Nothing in between requires the _names_ of a
    service's shapes to differ. Two distinct interfaces from different packages
    may share a final segment (`fleet.c1.DiagBlock` and `fleet.c2.DiagBlock`),
    and decision 17 then makes them indistinguishable at the binding, while a
    diff walk that matches slots by name collapses them.

    Therefore:

    - **RIDL-147 is minted** — two shapes of one service whose interface names
      collide, even though their references differ. Error, because decision 17
      leaves the binding no way to tell the two ordinal spaces apart. RIDL-145
      keeps its own rule, which is the same reference listed twice; this is the
      different-reference, same-name case, and it needs its own message because
      the remedy differs — an alias cannot fix it, only a rename or a different
      composition.
    - **A slot whose reference changes is breaking.** Decision 19 says the five
      `ServiceShape*` categories supersede the "changed `interface_ref`" half of
      `ServiceChanged`. That means the categories must **cover** the retarget,
      not that the comparison disappears. A matched slot whose reference differs
      is a removal and a reuse of the freed slot, and it classifies breaking.

    Both defects reported **compatible by omission** on a change the classifier
    did not understand, which is the exact failure mode ADR-0012 decision 9
    exists to design out — and the first of them was a regression, because the
    superseded `ServiceChanged` comparison had reported it breaking.

    **The uniqueness rule is over every shape, live or retired, and a tombstone
    must spell a name.** Stating it only for live shapes leaves two ways to put
    one name on two slots, and both make the list unkeyable:

    - **RIDL-148 is minted** — a service-level tombstone that spells no
      interface name. `ReservedEntry` is shared with typl's struct and union
      tombstones, so the grammar admits the numeric spelling `reserved 2`, which
      retires an _ordinal_. At the service level the identity a binding keys on
      is the interface **name** (decision 17), so a nameless tombstone can never
      match the shape it is meant to retire, and the one compatible retirement
      move the model promises does not work for that spelling.
    - **RIDL-147 covers a name repeated across tombstones**, not only across
      live shapes. Two tombstones spelling one name compile clean otherwise, and
      the service then loses its per-slot diff vocabulary for good: the walk
      cannot key the list, so every later edit — including the sanctioned
      compatible append — is compared as a whole and reports breaking. That
      fails closed rather than shipping a wire break, but a clean-compiling
      source should not be able to degrade a service permanently.

    RIDL-146 already covers the third pairing, a live shape re-declared under a
    retired name. With all three enforced, a checked package cannot produce a
    shape list the walk is unable to key.

    **Amendment (2026-09-15) — RIDL-147 and RIDL-148 retired with their rules.**
    A binding keys on (unit, interface number) (decision 17 as amended), so two
    interfaces whose names collide are told apart by their numbers and RIDL-147
    has no rule left; a service's list holds no tombstone (decision 12 as
    amended), so RIDL-148 has nothing to spell. Both are retired by the lock
    (ridl §16.4 keeps their rows, marked retired; the numbers are never reused).
    A retargeted slot no longer exists: a changed reference is
    `service_interface_removed` plus `service_interface_added`, both compatible
    (decision 19 as amended), and the E9.6 regression — a retarget with the same
    final name reported `identical` — stays covered, because the set is keyed on
    the canonical reference. Uniqueness within a service is RIDL-145's alone,
    over the canonical reference.

## Alternatives considered

| Candidate                                                                                                | Verdict  | Reason                                                                                                                                                                                                                                                                                                                                                                                                    |
| -------------------------------------------------------------------------------------------------------- | -------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| A QoS block on the interaction                                                                           | rejected | imports transport vocabulary into a contract that must also bind to transports lacking it; Appendix F records that 22 orthogonal policies on one topic is too many degrees of freedom                                                                                                                                                                                                                     |
| The bound as an attribute — `[ deadline = 50ms ]`                                                        | rejected | `@` is the family's timing sigil (general form R4), a response bound is a timing bound, and the grammar already admits `@` there; two spellings for one concept                                                                                                                                                                                                                                           |
| A budget on `query` only                                                                                 | rejected | leaves a command's acceptance unbounded for no reason other than reluctance to touch Stratum 3, which §10.3 already crosses for pub/sub                                                                                                                                                                                                                                                                   |
| A sidecar policy file keyed by `service.member`                                                          | rejected | correct for the per-deployment sizing of the window, permits, and retry row below and it is what rsdl replaces at E6, but wrong for the response bound specifically, which is the one value a cross-check needs against the contract                                                                                                                                                                      |
| A dedicated scalar `budget_us` IR field                                                                  | rejected | with both bounds admitted all four `Timing` fields carry meaning, so a second representation of a timing bound adds nothing                                                                                                                                                                                                                                                                               |
| `idempotent` as a contract term                                                                          | rejected | reaches no generated store, dispatcher, or handler; §6.1's ack and sequence numbers already give duplicate suppression, and `@labels` carries review metadata                                                                                                                                                                                                                                             |
| `history N` on `signal`                                                                                  | rejected | contradicts §4's latest-value definition; the lookback query of decision 22 expresses the same requirement with existing vocabulary                                                                                                                                                                                                                                                                       |
| `coherent` as an attribute                                                                               | rejected | implicit — decision 9                                                                                                                                                                                                                                                                                                                                                                                     |
| An ordering key                                                                                          | deferred | needs a grammar widening (`AttrValue` admits no camelCase name) and has no consumer yet; revisit with evidence                                                                                                                                                                                                                                                                                            |
| Window, permits, retry sizing in the contract                                                            | rejected | per-deployment sizing, invisible to any peer; rsdl's territory at E6. A call throttle is a two-sided rate obligation; an in-flight window is per-consumer concurrency sizing — not the same thing                                                                                                                                                                                                         |
| Compile-time mixins for interaction-set reuse (§17.2)                                                    | rejected | mixins flatten, so one shared block folded into three interfaces gets three unrelated ordinal sets and editing it renumbers all three; composition leaves each ordinal space intact                                                                                                                                                                                                                       |
| Renumbering interactions across a multi-interface service                                                | rejected | an interface's wire identity would depend on what else the service carries — the coupling §14.1 rejected inheritance to avoid                                                                                                                                                                                                                                                                             |
| Serializing the contract expression tree into the IR                                                     | rejected | E5.1 owns that restructuring, and `docs/ROADMAP.md` records that the corpus does not yet exercise five of the subset's operators, so it would restructure ahead of its regression set. `parse_contract_expr` is already public in `ridl-sem`, so a Rust-hosted generator can recover the tree from the canonical text today. Superseded 2027-01-01: the IR carries `Contract.tree` (ADR-0014 decision 15) |
| Growing the address to `service.Interface.member`                                                        | rejected | composes unconditionally, but changes the shape of every existing address and abandons the flat namespace the catalog is built on                                                                                                                                                                                                                                                                         |
| No built-in default; an untimed call with no default is a hard error (the proposal in driftsys/ridl#741) | rejected | decision 4 as amended: a call always resolves, like a signal or event, and an explicit bound on every call stays available through `missing-response-bound = "deny"`                                                                                                                                                                                                                                      |
| RIDL-112 defaults to `deny`                                                                              | rejected | ADR-0024 states that no lint defaults to `deny`, and with a built-in default no call is unbounded                                                                                                                                                                                                                                                                                                         |
| Retire RIDL-112                                                                                          | rejected | removes the only way to require an explicit bound on every call                                                                                                                                                                                                                                                                                                                                           |
| One `rpc_timing` manifest key for commands and queries                                                   | rejected | the intended values differ by kind (1 s and 3 s)                                                                                                                                                                                                                                                                                                                                                          |
| A default fills an absent `min` on `@[..max]`                                                            | rejected | on an RPC `min` is a throttle on the caller; applying it to a member whose author wrote only `max` imposes a constraint the author did not write                                                                                                                                                                                                                                                          |
| Ceiling and floor lints on a response bound                                                              | deferred | a threshold needs manifest syntax the `[lints]` table lacks and an ADR-0024 amendment; a separate design, filed as a follow-up (driftsys/ridl#748)                                                                                                                                                                                                                                                        |

## Consequences

- **Positive — ridl §17.5 open question 5 is answered, and §17.3 open question 3
  is closed.** The absorption principle replaces a description that invited a
  recurring request for a QoS block.
- **Positive — RPC gains the contract-level view of transport health that
  pub/sub has had since §9.** A caller stops inventing its own timeout, and a
  provider obligation becomes reviewable in a pull request.
- **Positive — the interface becomes a real grain.** Coherence, ordinals, and
  generation all key on it, which is what makes a store and a dispatcher
  generatable from the IR alone.
- **Positive — service-level `reserved` costs no new syntax**, because the shape
  list reuses `ReservedEntry`.
- **Negative — the typed-AST layer is regenerated and every consumer of a
  service's shape moves from one reference to a list**: the checker, the IR
  lowering, both backends, and `ridl-diff`'s walk.
- **Negative — six new diff categories across the two halves** (one for RPC
  bounds, five for shapes), each needing arms in three matches over `Category`.
- **Negative — a naming collision now blocks composition.** Two general-purpose
  interfaces that both declare `status` cannot be composed without a rename.
- **Neutral — this is a deliberate divergence from the prior art.** gRPC's
  deadline is a per-call client parameter with no IDL syntax, SOME/IP defines no
  timeout field, and AUTOSAR declares timing as separate TIMEX constraints. The
  argument for diverging is §9 itself, which already put the pub/sub half of
  exactly this in the contract.

## Documents to amend

| Document                       | Change                                                                                                                                                |
| ------------------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------- |
| ridl §9                        | the per-kind bound table gains its RPC column; a subsection fixes the response bound and its per-kind derivation                                      |
| ridl §9.2                      | "Timing belongs to `signal` and `event`" widens to admit `command`/`query` in the range form; `fixed` still carries none                              |
| ridl §11                       | interface ids within a service (decision 15)                                                                                                          |
| ridl §14                       | the coherence rule as normative prose; the shape list, flat addressing, and the composition rules                                                     |
| ridl §16.1                     | RIDL-106 narrows; RIDL-103 widens; RIDL-112 minted                                                                                                    |
| ridl §16.4                     | RIDL-144 to RIDL-146 minted beside RIDL-140 to RIDL-143, where the service codes already sit; RIDL-141 and RIDL-143 become per-element                |
| ridl §17.2, §17.3 q3, §17.5 q5 | answered or closed, with the reasoning                                                                                                                |
| ridl Appendix B                | rows for the response bound and for coherence per transport                                                                                           |
| ridl Appendix F                | the gRPC-deadline row moves from "≈ relocated" to in-contract, with the per-call override staying Stratum 3                                           |
| general form R5                | the postfix order contradicts the shipped grammar — recorded as roadmap story E9.12, outside the scope of E9.4 to E9.6                                |
| ridl §11 (2026-09-15)          | the one-level-up paragraph replaced by the lock model: numbers from the unit's `interfaces.lock`, provisional until `ridl lock`, RIDL-409 to RIDL-412 |
| ridl §14.5 (2026-09-15)        | the list is a set; the ids, append-only and tombstone paragraphs replaced; the ordinal spaces keyed on (unit, interface number)                       |
| ridl §16.4 (2026-09-15)        | RIDL-146 to RIDL-148 marked retired by the lock; RIDL-409 to RIDL-412 added                                                                           |
| `ir.proto` (2026-09-15)        | `ServiceShape` reserves fields 1 and 12; `Interface.number`, `Interface.provisional`, `Package.retired` (decision 20 as amended)                      |
| ADR-0016 (2026-09-15)          | its two RIDL-147 mentions (decision 3, References) cite the retirement                                                                                |
| ridl §14.5 (2026-09-16)        | the coherence group is identified by the interface's lock number, not by its name (decision 9 as amended)                                             |

## Open

1. **Whether a service-level tombstone should be checkable against history.**
   RIDL-146 stops a retired name being re-declared, but nothing verifies that a
   `reserved` entry names an interface the service ever carried. typl's
   tombstones are unchecked in the same way, so checking this one would
   introduce an inconsistency rather than inherit it.

   **Moot (2026-09-15).** A service's list holds no tombstone any more
   (decisions 12 and 24 as amended); a retired interface's entry stays in
   `interfaces.lock`, and `ridl baseline` checks a published number against the
   fresh lock's retired entries (RIDL-412) — the history check this item asked
   for, at the level where identity now lives.
2. **Whether the shape list should admit a visibility modifier per element.** A
   service is always public and RIDL-143 rejects publishing an `internal`
   interface, so the answer is probably no — but composition is where the
   question first has a reason to be asked.
3. **How a multi-interface service renders in `ridl doc`** (E4.1). One service
   with several contracts is a different table shape from one service with one,
   and the doc target has not been designed against it.

## References

- [`docs/archive/2026-08-03-rpc-response-bound-design.md`](../archive/2026-08-03-rpc-response-bound-design.md)
  and
  [`docs/archive/2026-08-03-multi-interface-services-design.md`](../archive/2026-08-03-multi-interface-services-design.md)
  — the design notes this record ratifies
- [ADR-0008](ADR-0008-e2-execution.md) — decision 4 (fallible transport
  identity), decision 8 (IR field numbers are the compatibility contract),
  decision 9 (`ridlc` is a pure source-to-IR function), decision 21 (the
  RIDL-111 and RIDL-142 allocations)
- [ADR-0012](ADR-0012-interaction-boundary-model.md) — decision 9 (fail-closed
  diff classification), which forces the distinct categories of decisions 8 and
  19
- [ADR-0014](ADR-0014-ir-encodings.md) — the IR's own encodings; a different
  subject that this record's IR changes ride on top of
- [`docs/specification/ridl-language-reference.md`](../specification/ridl-language-reference.md)
  — §3.1, §4.2, §4.4, §5.1, §5.2, §6.1, §9, §10.3, §11, §14.1, §14.5, §16.1,
  §16.4, §17.2, §17.3, §17.5, Appendix B, Appendix F
- [`docs/ROADMAP.md`](../ROADMAP.md) — E9.4, E9.5, E9.6 (the stories this record
  binds), E9.12 (the general form R5 drift), E6.8 (rsdl owns transport
  feasibility)
- `crates/ridl-ir/proto/ridl/ir/v2/ir.proto` — `CommandDef`, `QueryDef`,
  `Service`, `Timing`
- `crates/ridl-diff/src/classify.rs` — the direction convention decision 8
  diverges from

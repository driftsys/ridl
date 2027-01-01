# ADR-0019 — The FlatBuffers projection: the union wrapper, the table form, and the target's own scopes

## Status

Accepted — 2026-08-09. Scope: seven rules the second wire backend needed and no
earlier record supplied — where a typl union lives when the target's native
union owns two id slots, what a union arm that is not itself a table becomes,
which of `table` and `struct` a typl struct projects to, what a map becomes on a
target with no map type, whose name scopes the collision guard models, what
default an enum-typed field carries when its enum declares no zero member, and
what happens to a name that reaches a word the validity oracle reserves. All
seven are FlatBuffers-scoped; none binds another backend.

**Amended 2026-09-21 — decision 8, the root rule.** An eighth decision was added
at the end of E11.7's implementation, from the disposition on driftsys/ridl#470:
every declaration has a root table, and a named scalar, an enum and an enum set
are rooted in a box table. It answers a question this record did not ask —
nothing here stated what a payload's root is — and it changes what the schema
emitter writes for those three kinds, so every emitted schema gained tables.
Decisions 1 to 7 are unchanged; decision 5's list of generated names gained
decision 8's box, and Open item 3 records the one thing decision 8 deliberately
did not settle. Decision 8 is FlatBuffers-scoped like the other seven.

**Amended 2026-09-29 — decision 9, from the decision on driftsys/ridl#472.** A
ninth decision was added: an optional table field that holds a scalar or an enum
takes `= null`. It changes what the schema emitter writes for every such field.
Decision 6 gained a dated note on where requiredness is held, because the codec
now reads an absent non-optional scalar or enum as the FlatBuffers default when
0 is a legal value of its type; the consequence that gave decision 8 a
"root-level reach" is amended in place for the same reason, and two alternatives
joined the table. Decisions 1 to 8 are otherwise unchanged. Decision 9 is
FlatBuffers-scoped like the other eight.

**Amended 2026-09-30 — decision 3, from the decision on driftsys/ridl#598.**
Decision 3's sentence that appending a struct field is a compatible change in
typl is qualified in place: ADR-0008 decision 14 now calls an appended
non-optional field breaking unless its type is a scalar, enum or enum set that
allows the value 0. The rule decision 3 chose does not change.

**Amended 2026-10-12 — the emitted mapping is reviewed and frozen for 0.10.**
Before 0.10 freezes the wire surface ([ADR-0029](ADR-0029-stability-policy.md);
the `wire` dump in `freeze/wire.txt` holds every `.proto` and `.fbs` line of the
frozen corpus), the `.proto` and `.fbs` output of both wire backends was
reviewed, declaration form by declaration form, against what a proto3 codec
checked against `prost` (driftsys/ridl#264) and the FlatBuffers codec need. The
corpus was the frozen copies of `evals/corpus/` (mavlink, ros2, vss),
`examples/cabin` and `crates/ridlc/tests/corpus/veh-cluster`, plus probe
packages for the forms the corpus lacks. Every emitted `.proto` compiled with
`protox` 0.9.1, and every message in it round-tripped through `prost` 0.14.4 by
reflection with each field set; every emitted `.fbs` parsed with `planus` 1.3.0,
except the ros2 corpus, which the FlatBuffers backend refuses as below. The
FlatBuffers mapping did not change, and decisions 1 to 9 hold as written. Three
proto3 changes were made, recorded as
[ADR-0017](ADR-0017-proto3-projection-rules.md) decisions 6 to 8; they added 387
lines to the `wire` dump and removed none. The rulings, each with its reason and
what it costs if wrong:

1. proto3 gets a root rule: a named scalar, an enum and an enum set are rooted
   in `message <Name>Box { <type> value = 1; }`, a struct and a union in their
   own message (ADR-0017 decision 6) — the codec needs a message for every
   payload the face admits, and the VSS corpus had none — a package that
   declares `<Name>Box` beside `<Name>` is refused by the proto backend, as it
   already was by this one.
2. The proto3 box's `value` is not `optional`, and the box is never referenced
   from a field — the same reading as this record's decision 8 box, and ADR-0017
   decision 2 holds at field positions — an empty payload reads as 0, or is
   refused when the type excludes 0.
3. The proto3 sizer bounds the box, and `NoMessage` is no longer produced but
   stays defined — the size state must describe the emitted projection, and the
   codegen protocol is frozen — a plugin that keyed on `NO_MESSAGE` for a named
   scalar now reads a bound; the catalog descriptor gained proto3 rows, and the
   catalog hash, computed over the IR, did not change.
4. An optional tuple field takes `optional` in proto3, and an optional array or
   map tuple field is refused (ADR-0017 decision 7) — without the keyword a
   `prost` peer turns a present 0 into absent — a package with such a tuple
   field, which the schema mapped silently, is now refused.
5. A bare `integer` projects to `sint64` (ADR-0017 decision 8) — the same typl
   type spelled as a named scalar already did, and ADR-0013 decision 4 rules out
   `int64` for a range containing negatives — a consumer of a schema from an
   earlier release regenerates; no proto3 codec existed, so no data is affected.
6. An optional array element and an optional map value keep a schema without
   presence in both targets; the FlatBuffers codec refuses the shape, and the
   proto3 codec is to refuse it — neither target has a construct for the
   absence, and no program this toolchain builds writes it — a consumer that
   reads only the schema sees an element that is always present.
7. proto3 enums stay open in the schema, with the synthesized
   `<PREFIX>_UNSPECIFIED = 0` where no zero is declared; a typl enum is closed,
   and the proto3 codec is to refuse an undeclared value — the schema cannot
   state closedness, so the rule belongs to the codec — none for the mapping.
8. The proto3 scalar table is frozen as built: `uint32` for the unsigned widths
   up to 32 bits, `uint64`, `sint32` and `sint64` for the signed widths, `float`
   and `double`, `bool`, `string`, `bytes`; no `fixed32` or `fixed64` — varint
   keeps small values small (ADR-0013 decision 4) — a value near the top of a
   32-bit range costs 5 bytes where a fixed encoding costs 4.
9. Field numbers are the typl ordinals, tombstones emit `reserved`, a union's
   reserved arms are reserved at message level, and a retired enum name is
   reserved as `"<PREFIX>_<NAME>"` — ADR-0016 decision 6's stability property,
   checked by `protox` — none.
10. proto3 enum value names stay `<ENUM>_<VALUE>` in upper snake case, unchanged
    by the Rust backend's PascalCase variants (ADR-0016's 2026-09-26 amendment)
    — proto3 scopes values as siblings of their enum, and a peer reads these
    names — none.
11. The package is the ridl package, the file is `<package>.proto`, an import
    names a sibling file, and `ridl.std.proto` holds only its boxes — every
    reference resolves with `protox` over one directory — a consumer that wants
    a directory tree per package renames the files.
12. The identity tables (`<Interface>Ordinal`) and the absence of a `service`
    block are frozen as ADR-0013 decisions 2 and 3 state — none.
13. Constraint comments are not frozen: comment lines are not in the `wire` dump
    — ADR-0017 decision 3 makes them informative only — none.
14. A payload that is not one declared named type (an inline array such as
    `fixed capabilities : [Label; 0..32]`, a call with several parameters) has
    no root in either schema; the face refuses it today, and its root rule is
    left to the face's induced-argument follow-up — that rule adds generated
    names, which is a decision about the face, not about this mapping — when it
    comes, the generated name it chooses may refuse a package that declares the
    same name.
15. The FlatBuffers mapping is frozen as decisions 1 to 9 state, including fixed
    `int` as the underlying type of every enum and the refusal of a vector whose
    element is itself a vector (the ros2 corpus's `UInt64MultiArray.data`) — the
    proto3 codec needs no FlatBuffers change, and changing an emitted line now
    breaks the shipped FlatBuffers codec's data — an enum field costs 4 bytes
    whatever its range (amended 2026-11-11).
16. The proto3 rules are recorded in ADR-0017, the projection record decision 8
    of this record names for them, and the review in this record; ADR-0016 is
    not amended, because no change touches the name transform — a reader follows
    one link.
17. typl Appendix D's proto3 column is corrected to `sint32` and `sint64` for
    the signed widths, which its own note and the emitter already used — none.
18. The `prost` round trip of the review is not added as a test: the proto3
    codec's conformance suite brings the `prost` oracle (driftsys/ridl#264), and
    the existing `protox` and `planus` checks already guard validity — until
    then, a `prost`-level regression in the schema is caught only by `protox`.

**Amended 2026-10-20 — rulings 6, 7 and 18 are discharged, and ruling 14 is out
of date.** The proto3 codec is built
([the proto3 codec design record](../design/proto3-codec.md)), and the mapping
rulings above did not change: the `wire` dump is byte-identical.

- Ruling 6: the proto3 codec refuses an optional array element and an optional
  map value with a `GenerateError`, as the FlatBuffers codec does.
- Ruling 7: the proto3 codec refuses an undeclared enum value, and an enum set
  with an undeclared bit, as `Contract(Rule::Variant)` in `verify`.
- Ruling 18: the `prost` oracle exists. `prost` code that `prost-build`
  generates through `protox` from the emitted `.proto` is checked in under
  `crates/ridl-backend-rust/tests/generated/`, and the conformance suite
  compares the codec's bytes with it. A drift test also compiles the emitted
  `.proto` of every corpus package with `protox` and compares it field by field
  with the layout the codec emits from.
- Ruling 14: "the face refuses it today" is no longer true for a call. Since
  driftsys/ridl#713 the argument of a call with zero or several parameters, and
  a tuple reply, is an induced tuple with its own message in both schemas, and
  both codecs and the face carry it. A `fixed` whose value is an inline
  collection still has no root, because a `fixed` value is never in flight; the
  proto3 schema emits a message for the tuple element of such an array, and no
  codec encodes it.

**Amended 2026-11-03 — decision 10, from driftsys/ridl#1120.** An append that
changes the FlatBuffers integer of an enum set is breaking under FlatBuffers.
The projection facts name that integer, and `ridl diff` reports the change as
`flatbuffers_width_change`. Decisions 1 to 9 are unchanged.

Written from roadmap story E9.9, which built `crates/ridl-backend-flatbuffers`.
The reasoning trail is
[`docs/archive/2026-08-08-flatbuffers-projection-design.md`](../archive/2026-08-08-flatbuffers-projection-design.md)
(archived at story close, the way E9.8's pair was); read the design note as a
design, not as a description of what shipped — decision 2 below records a rule
the note did not state and execution had to.

Every structural claim below was verified against `flatc` 25.12.19 and `planus`
1.3.0 rather than reasoned from the FlatBuffers documentation. Where a record
and a compiler disagreed, the compiler won: decision 1 supersedes the remedy the
schema-projection note §4.4 prescribed, and decision 3 amends typl Appendix D's
`struct` allowance for this projection.

This ADR was accepted under the delegated authority recorded in
[ADR-0005](ADR-0005-agent-enablement.md)'s working model.

It does not supersede [ADR-0013](ADR-0013-codegen-backend-scope.md),
[ADR-0016](ADR-0016-schema-projection-and-the-name-transform.md) or
[ADR-0017](ADR-0017-proto3-projection-rules.md). ADR-0013 fixes what a wire
backend may emit (its decision 6, amended in place, records how E9.9 closed the
width-floor precondition), ADR-0016 fixes how identity projects, ADR-0017 fixes
the foreign-reference and name-totality rules this backend inherits, and this
record fills the gaps that are properties of one target.
[ADR-0018](ADR-0018-runtime-core-and-generated-surface.md), accepted the same
day, is orthogonal to this record: its decision 18 resolves the ADR-0013
decision 2 versus ADR-0016 decision 10 conflict over the `service` block, and
its decision 16 moves the store and dispatcher into Epic 11 — both bear on where
the questions this record leaves open are answered, not on the projection rules
below.

**Amended 2026-11-04 — decision 10, remote declarations reached through an
import pin, from driftsys/ridl#1211.** A remote declaration reached by a
surviving old consumer use is compared at both pins; a changed FlatBuffers
integer is reported at the consumer path.

**Amended 2026-11-09 — decision 10, from driftsys/ridl#1228.** The decision
points to [ADR-0031](ADR-0031-podbuf-projection-rules.md) decision 13 for the
catalog-history remote evidence rule; the remote-width rule itself is unchanged.

**Amended 2026-11-11 — fixed int32 enums, owner decision B on
driftsys/ridl#1020.** Every enum uses `int`, not a value-derived width. TYPL-225
limits declared values to int32 even though the IR stores them as int64.
Decisions 8 and 10, ruling 15, and the 2026-11-03 amendment edits are amended in
place. Enum sets retain their current projection. This changes the shipped wire
mapping; the stability chapter records the required minor release and migration.

**Amended 2026-12-23 — decision 10, from driftsys/ridl#1291.**
`strict_enum_append` covers every append to a declaration unless it is open on
both sides, and such an append draws no width line, compared or remote.

## Context

ADR-0016 decision 6 ratified four properties every projection must satisfy —
deterministic, total, stable under compatible change, injective in scope — and
ADR-0017 decision 4 extended totality from numbers to names, obliging a backend
that projects onto a namespaced target to model that target's scopes. E9.9 built
the second wire backend, onto a target whose constructs differ from proto3's in
ways those records could not anticipate, and six questions arose that no record
answered — or answered wrongly.

**A native union breaks the id mapping.** ADR-0016's identity chain requires
`id = ordinal − 1`, contiguous. A FlatBuffers union field is sugar for two
fields — a hidden `_type` discriminant and the value — so a union declared
`(id: N)` owns ids `N−1` and `N`, and one placed in an ordinal-owned slot shifts
every later field. The schema-projection note §4.4 saw this and prescribed a
remedy — a hand-rolled table carrying a discriminant and the arms — that
measurement disproved.

**A union arm need not be a table, but a FlatBuffers union member must be.**
typl §10 permits any named type as an arm, and a named scalar is a named type; a
FlatBuffers union member must be a table. No record said what happens to a named
scalar, enum or enum set arm, and the first implementation refused them.

**typl Appendix D permits a form the projection contract cannot hold.** It
allows a struct whose fields are all fixed-width and non-optional to be emitted
as a FlatBuffers `struct` — inline, zero indirection — and the IR carries
`fixed_layout` for it. Measurement showed the form fabricates a value after a
compatible append.

**FlatBuffers has no map type, and the idiom carries an attribute with an
unchecked obligation.** The vector-of-entry-tables idiom optionally marks one
field `(key)`, which obliges the producer to sort and generates a binary search.

**FlatBuffers' name scopes are not proto3's.** The proto backend's collision
guard registers enum values in its package scope, because proto3 scopes them as
siblings of their enum. FlatBuffers does not.

**Every table field carries a default, and an enum need not declare zero.**
`flatc` refuses a field whose implicit default of 0 is not a member of its enum,
and refuses `required` on any scalar or enum field, so some rendering had to be
chosen for a field typed by a zero-less enum.

A seventh question arrived at the branch's final review: **the validity oracle's
grammar is narrower than the reference compiler's.** `planus` reserves nine
words that `flatc` treats as contextual identifiers, an emitted name can reach
one through five positions, and the pinned transform can manufacture one from a
name that never contained it. No record said whether such a schema is emitted or
refused.

## Decision

1. **A union is isolated in a wrapper table holding a native union.** The
   declared name goes to the wrapper —
   `table <Name> { value: <Name>Union (id: 1); }` — because the wrapper is what
   a field position references. The wrapper occupies one slot in its parent, so
   `id = ordinal − 1` holds; the union's two slots live in the wrapper's own id
   space, where contiguity binds nothing else. FlatBuffers maintains the
   discriminant, generates the typed accessors, and its verifier checks the
   pairing. The union list uses alias syntax — `member: Type`, the member name
   being the typl arm name through the pinned transform — which both compilers
   accept and which keeps two arms sharing one type distinct.

   This **supersedes the schema-projection note §4.4**, which drew the right
   conclusion — never a native union in a slot the ordinal mapping owns — and
   over-specified the remedy as a hand-rolled table carrying a discriminant and
   the arms. That form cannot hold typl §10's guarantee that exactly one arm is
   active: `flatc` accepts a payload whose discriminant names one arm while a
   different arm is set, and one that claims a type with no arm set at all —
   both well-formed buffers a consumer mis-reads. Emitting a construct that
   cannot enforce a guarantee the contract makes is what ADR-0013 decision 2
   forbids. Wire cost is identical either way, measured at 80 bytes for the same
   payload; a native union in an ordinal-owned slot is refused by `flatc`
   outright ("field id's must be consecutive from 0").

2. **A union arm that is not itself a table is wrapped in a generated table.** A
   named scalar, enum or enum set arm becomes
   `table <Union><Arm>Box { value: <resolved type> (id: 0); }` — the same idiom
   decision 1 uses to isolate the union itself — with the wrapped field resolved
   exactly as an ordinary field would be: its scalar or qualified name, its
   `= null` default when decision 6 calls for one, its constraint comment. A
   struct or union arm references its own table directly and gets no box.

   This was decided mid-implementation, **reversing an earlier instruction to
   refuse such arms**. The reversal was right because refusing made a large
   class of legal typl unprojectable: typl §10 permits any named type as an arm,
   a named scalar is a named type, and the target represents the arm fine with
   one more table — so the refusal rejected contracts the target can carry,
   which fails ADR-0016 decision 6's totality property in the direction no
   diagnostic can excuse. Verified in both `flatc` 25.12.19 and `planus` 1.3.0.

3. **A struct is always emitted as a `table`, never as a FlatBuffers `struct`.**
   This **amends typl Appendix D**, which permits the `struct` form — inline,
   zero indirection — for a struct whose fields are all fixed-width and
   non-optional. A FlatBuffers `struct` has a fixed inline layout and no vtable,
   so a reader with a newer schema reads past what an older writer wrote.
   Appending a struct field is a compatible change in typl, and measurement
   shows what follows: v1 data read with the v2 schema returns the appended
   field fabricated from padding under `struct`, and correctly absent under
   `table`. The `struct` form does not reject the buffer; it invents a value —
   which makes ADR-0016 decision 6 property 3 unsatisfiable on the construct,
   silently. The `fixed_layout` flag stays in the IR for a target where a fixed
   layout is safe.

   _Amended 2026-09-30, from the decision on driftsys/ridl#598._ "Appending a
   struct field is a compatible change in typl" holds only for some appends.
   ADR-0008 decision 14, as amended on 2026-09-30, and typl §7.4 make an
   appended field compatible when it is optional, or when it is a scalar, enum
   or enum set whose type allows the value 0; every other appended non-optional
   field is breaking, because a reader of the new version refuses a payload of
   the old one. The rule this decision chose does not change: for a compatible
   append the `struct` form still fabricates the field from padding, where a
   `table` reads it as absent or, for a non-optional field whose type allows 0,
   as 0 (decision 6 as amended on 2026-09-29).

4. **A map is a vector of generated entry tables, with no `(key)`.** FlatBuffers
   has no map type; each map field emits
   `table <Owner><Field>Entry { key: K (id: 0); value: V (id: 1); }` and the
   field becomes a vector of it. The `(key)` attribute is not emitted: it
   obliges the producer to write the vector sorted by that field and nothing
   checks the obligation at read time — an unsorted vector with `(key)` makes
   `LookupByKey` return the wrong element silently — while typl §12.2 gives a
   map no ordering at all, so the schema would assert an ordering the contract
   never states. `planus` also cannot parse the attribute, so emitting it would
   put the map path outside the validity oracle.

5. **The collision guard models FlatBuffers' own name scopes, and the proto
   backend's `SymbolScope` is deliberately not reused.** Verified against
   `flatc`, the scopes are three: the **namespace** holds every table, struct,
   enum and union name in one shared space; a **table** holds its own field
   names; an **enum** holds its own value names. The third row is where
   FlatBuffers differs from proto3, which scopes enum values as siblings of
   their enum — two FlatBuffers enums may each declare a value named `OK`, so
   **no value prefixing is emitted and none is needed**, where the proto backend
   prefixes every value. Reusing `SymbolScope` would over-refuse, because its
   package scope registers enum values. What the guard must still catch is a
   **generated** name colliding with a declared one — the wrapper, box and entry
   tables of decisions 1, 2, 4 and 8 and the identity-table enums all mint names
   into the namespace scope, and `flatc` rejects a duplicate with "datatype
   already exists" (ADR-0017 decision 4's obligation, discharged over this
   target's scopes).

6. **An enum-typed field takes `= null` when its enum declares no zero member.**
   Every FlatBuffers table field carries a default, and `flatc` refuses the bare
   form when the implicit default of 0 is not a member of the enum ("default
   value of `0` for field `g` is not part of enum `Gear`"). The alternative —
   defaulting to some declared value, say the lowest — would make a truncated or
   malformed buffer read silently as that value, fabricating a reading the
   contract never stated; `= null` never fabricates, because a missing value
   reads as missing. This applies whether or not the typl field is optional:
   FlatBuffers cannot mark a scalar or enum field `required` in any case ("only
   non-scalar fields in tables may be 'required'"), so the requiredness was
   already not representable on this target, and surfacing absence beats
   inventing a value.

   _Amended 2026-09-29, from driftsys/ridl#472._ Requiredness on this target is
   held by the codec that reads the buffer, not by the schema, and #472 set what
   the codec holds: an absent non-optional scalar or enum field reads as the
   FlatBuffers default, 0, when 0 is a legal value of the field's type, and is
   refused as a missing required field when it is not
   ([`../design/flatbuffers-codec.md`](../design/flatbuffers-codec.md)). A field
   this decision gives `= null` is typed by an enum with no zero member, so 0 is
   never legal for it: a non-optional one is still refused when absent, and an
   optional one reads as absent. The rendering this decision chose does not
   change.

7. **A name that reaches a word the validity oracle reserves is emitted as-is,
   never refused.** `planus` 1.3.0 reserves nine words that `flatc` 25.12.19
   treats as contextual identifiers — `table`, `namespace`, `attribute`,
   `include`, `root_type`, `rpc_service`, `file_extension`, `file_identifier`,
   `native_include`. They reach an emitted schema through five positions — a
   table field name, a union arm alias, an enum value name, a declared type
   name, and a namespace segment — and the pinned transform (ADR-0016
   decision 2) can manufacture one: a field written `rootType : integer [0..10]`
   emits `root_type`. Measured in all five positions: `flatc` accepts every one
   of the nine, and `planus` rejects each with "unrecognized token".

   The emitted schema is therefore valid FlatBuffers; it is the oracle that is
   narrower than the reference compiler. Refusing would let a test dependency
   constrain what the language can express — rejecting a contract over a field
   the author spelled `rootType` — which fails ADR-0016 decision 6's totality
   property the same way the refusal decision 2 reversed did. No renaming or
   escaping is applied either: the pinned transform is the whole of the name
   projection (ADR-0016 decision 2), and a target-specific escape would fork it.
   The cost this accepts is recorded under Consequences: such a name is emitted
   and is not checked by the oracle, and a consumer whose toolchain is
   planus-based cannot compile the schema. Ruled by the repository owner at the
   branch's final review.

8. **Every declaration has a root table, and a named scalar, an enum and an enum
   set are rooted in a box** — added 2026-09-21, from the disposition on
   driftsys/ridl#470, at the end of E11.7's implementation. A struct's root is
   its own table (decision 3); a union's is its wrapper table (decision 1); a
   named scalar, an enum and an enum set are rooted in
   `table <Name>Box { value: <resolved type> (id: 0); }`, the box idiom decision
   2 already uses for a non-table union arm, with the wrapped field resolved
   exactly as an ordinary field would be — its scalar or qualified name, its
   `= null` default when decision 6 calls for one, its constraint comment. The
   `.fbs` emitter writes the box for every such declaration, whether or not an
   interaction carries it. The bound of such a root is the box table's, charged
   as decision 2's arm box is. **No `root_type` is written**, as none was
   before. `<Name>Box` joins the generated names decision 5 checks against
   declared ones.

   _Amended 2026-11-11._ Every enum uses fixed `int` (int32), including this box
   and every field or vector element. The IR stores int64 values, but TYPL-225
   limits declared values to int32. A value-derived width is rejected because
   appending a value could then break the wire layout. Enum sets keep their
   existing unsigned width.

   _On the numbering._ The disposition on driftsys/ridl#470 said the box joins
   the names "decision 7 checks against declared ones". Decision 7 checks
   nothing — it is the rule that a name reaching a `planus` reserved word is
   emitted as-is and never refused. The collision guard, and the only decision
   that checks a generated name against a declared one, is decision 5, so that
   is what this names.

   The question this answers is the one the codec could not get past: a
   FlatBuffers root is a table, and a named scalar or an enum as an interaction
   payload is idiomatic ridl — `signal target: Speed`,
   `command setLever(cmd: LeverCmd)` — so a payload with no root table has no
   `Payload<FlatBuffers>` to name. This record stated no root rule at all
   before, and a wrapper only the Rust codec knew about would break the
   agreement between the schema and the codec that the whole design rests on.

   Three alternatives were rejected. **A box only for the declarations an
   interaction carries** makes the projection context-sensitive: adding a signal
   would add a table to the schema and an implementation to a type that had
   none, where ADR-0016 decision 6 asks every projection to be total over the IR
   — and an unused box table costs nothing. **An induced per-interaction
   argument struct as the root** changes the face's payload types, which is an
   ADR-0023 change, and boxes one scalar once per use; the induced argument
   struct for a multi-parameter call is a separate parked follow-up, and an
   induced struct is a struct, so it composes with this rule when it comes. **A
   raw scalar root** does not exist: FlatBuffers has no root that is not a
   table, the `planus` oracle could not read one, and the conformance suite
   would have nothing to compare.

   The same question binds E11.8 (proto3) and E11.12 (`repr(C)`); each answers
   it in its own projection record in its own terms, and nothing here decides
   for them.

   _Amended 2026-10-12._ proto3 answers it in
   [ADR-0017](ADR-0017-proto3-projection-rules.md) decision 6, with the same box
   shape and name: `message <Name>Box { <type> value = 1; }`.

9. **An optional table field that holds a scalar or an enum takes `= null`** —
   added 2026-09-29, from the decision on driftsys/ridl#472. A FlatBuffers
   scalar or enum field has a default, 0 unless the schema states another, and a
   conforming writer omits a field whose value equals it. Without `= null` the
   schema gives a reader no way to tell a present 0 from an absent optional: a
   `Some(0)` this projection's codec writes is read as `0` by a reader that
   follows the schema, and that reader's re-encode omits the field, so a round
   trip through another implementation turns `Some(0)` into `None` — measured
   with `planus` 1.3.0 and `flatc` 25.12.19. `= null` is how FlatBuffers itself
   states an optional scalar: a present 0 is written and read as present, and an
   absent field reads as absent. This is
   [ADR-0013](ADR-0013-codegen-backend-scope.md) decision 7's rule — a target
   that can represent absence structurally does so — applied to the one field
   kind this projection had left without it.

   It applies in the three table positions where typl lets a field carry a `?`:
   a struct field, a tuple field, and a map entry's value. It applies to every
   kind a FlatBuffers default applies to: a primitive or inline scalar, a named
   scalar backed by a number or a boolean, an enum set (an integer on the wire),
   and an enum — including one with a zero member, which decision 6 leaves bare.
   A string, bytes, table or union field is an offset, present or absent with no
   default, so it takes no marker; nor does a vector element, which carries no
   default, so an optional array element's marker is dropped as decision 6's is.
   The schema emitter and the shared projection fact the codegen model carries
   (`FbSlot.needs_null_default`) state the same rule. The Rust codec refuses an
   optional map value outright, because it gives a map entry no absent half, so
   that position reaches only a foreign consumer of the schema.

   The reader rule this pairs with is the codec's, stated in
   [`../design/flatbuffers-codec.md`](../design/flatbuffers-codec.md): an absent
   non-optional scalar or enum reads as the default, 0, unless 0 is not a legal
   value of its type. Together they give each field one reading for every
   conforming writer. A field whose presence matters is declared optional, and
   its presence now survives any conforming writer; a non-optional field at 0
   may be omitted by any conforming writer and still reads as 0.

   Two alternatives were rejected. **`= null` on every scalar and enum field**,
   optional or not, keeps a missing non-optional field detectable, but it
   realises absence for fields that never declared `?`, which ADR-0013 decision
   7 reserves for a `?` the contract states and which
   [ADR-0017](ADR-0017-proto3-projection-rules.md) decision 2 declined for
   proto3 on the same ground; every scalar of a foreign consumer's generated
   code becomes an optional value (in `planus`'s reader for the conformance
   fixture, 77 `Option`s become 113); and a writer that follows the earlier
   schema still omits a non-optional field at its default, so its buffer is
   still refused. **Keeping the plain scalar and documenting the loss** leaves a
   present 0 lost by every foreign round trip, with nothing a consumer could do
   about it.

10. **An append that changes the FlatBuffers integer of an enum set is breaking
    under FlatBuffers** — added 2026-11-03, from driftsys/ridl#1120. An enum set
    is stored as the unsigned scalar of its declared width, the narrowest that
    holds its highest bit: bits 0 to 7 use `u8` (`ubyte`), bits 8 to 15 use
    `u16` (`ushort`), bits 16 to 31 use `u32` (`uint`), and bits 32 to 63 use
    `u64` (`ulong`). Appending a flag at bit 8, 16 or 32 above a highest bit of
    7, 15 or 31 changes the scalar. A scalar field is read at its declared
    width, and a vector element has that width as its stride: a reader of the
    new schema rejects or misreads an old buffer, and a reader of the old schema
    drops the new flag.

    `ridl diff` reports `flatbuffers_width_change` once per declaration, at
    `<package>/<decl>`, with the old and the new integer, under the heading
    "breaking under flatbuffers". The rule reads only appends that are
    compatible under the generic rule; a strict enum or enum-set append is
    already `strict_enum_append`, breaking for every encoding. An append that
    keeps the integer draws no width line. `ridl diff` judges the width line
    breaking only with `--encoding flatbuffers`, compatible otherwise.
    `ridl build` and `ridl baseline` judge it for all encodings when maintaining
    catalog history (amended 2026-12-31 in
    [ADR-0031](ADR-0031-podbuf-projection-rules.md) decision 13).

    The integer is read through
    `ridl_ir::projection::flatbuffers::enum_set_integer` for an enum set. Every
    enum is fixed `int`, whatever its values (amended 2026-11-11), so appending
    an enum value never changes its FlatBuffers width. Unions are not read: a
    FlatBuffers union's type field is always `ubyte`.

    The per-side context comparison also reads a remote declaration reached by a
    surviving old consumer use when an import pin changes, at every position
    including a producer-sized position; it reports `flatbuffers_width_change`
    once per consumer path and remote declaration, at `<package>/<decl>/<field>`
    or `<package>/<interface>/<interaction>`, with
    `<remote declaration>: <integer>` before and after values and the same
    encoding-dependent verdict. A dropped or retyped holder draws no such line.
    Only the per-side context entry points report these remote widths. When a
    side lacks remote context, `ridl diff` draws no such line, including plain
    IR snapshots and legacy baselines without `context.json`. **Amended
    2026-11-09, from driftsys/ridl#1228:**
    [ADR-0031](ADR-0031-podbuf-projection-rules.md) decision 13 owns the
    catalog-history remote evidence rule.

    **Amended 2026-12-23, from driftsys/ridl#1291.** An enum-set append is
    compatible only when the old and the new declaration are both open
    ([ADR-0031](ADR-0031-podbuf-projection-rules.md) decision 12). An append
    made in the change that adds `open` is `strict_enum_append` and draws no
    width line. This holds for the remote lines above too: a strict append draws
    no width line at the consumer path.

## Alternatives considered

| Candidate                                                             | Verdict    | Reason                                                                                                                                                                                                                     |
| --------------------------------------------------------------------- | ---------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| A native union in the ordinal-owned slot                              | rejected   | a union field owns two id slots, shifting every later field; `flatc` refuses the schema ("field id's must be consecutive from 0")                                                                                          |
| A hand-rolled discriminant-plus-arms table (note §4.4's remedy)       | superseded | cannot hold typl §10's exactly-one-arm guarantee — `flatc` accepts a discriminant naming one arm while another is set, and one with no arm set — and saves nothing: wire cost measured identical (80 bytes both)           |
| Refusing a named scalar, enum or enum set union arm                   | reversed   | typl §10 permits any named type as an arm; the refusal made legal typl unprojectable where the target represents it fine with one more table (decision 2)                                                                  |
| The FlatBuffers `struct` form for a `fixed_layout` struct             | rejected   | after a compatible field append, v1 data read with the v2 schema returns the appended field fabricated from padding — ADR-0016 decision 6 property 3 fails silently                                                        |
| Emitting `(key)` on the map entry's key field                         | deferred   | obliges the producer to sort, unchecked at read time, asserting an ordering typl §12.2 never states; `planus` cannot parse it — parked, not reopenable in a named story (see Open item 1, amended 2026-09-21)              |
| Lifting `ridl-backend-proto`'s `SymbolScope`                          | rejected   | its package scope registers enum values, because proto3 scopes them as namespace siblings; FlatBuffers scopes them inside the enum, so the lift would over-refuse                                                          |
| Defaulting a zero-less enum field to its lowest declared value        | rejected   | a truncated or malformed buffer would read silently as that value — a fabricated reading, where `= null` surfaces absence as absence                                                                                       |
| Refusing or escaping a name that reaches a `planus` reserved word     | rejected   | the schema is valid FlatBuffers — `flatc` accepts all nine words — so a refusal would let a test dependency constrain the language, and an escape would fork the pinned transform (decision 7)                             |
| A box table only for the declarations an interaction carries          | rejected   | a projection that depends on which interactions exist is context-sensitive: adding a signal would add a table and an implementation to a type that had none, against ADR-0016 decision 6's totality (decision 8)           |
| An induced per-interaction argument struct as the payload's root      | rejected   | it changes the face's payload types, which is an ADR-0023 change, and boxes one scalar once per use; an induced struct is a struct, so it composes with decision 8 if it ever comes                                        |
| A raw scalar root, with no table at all                               | rejected   | FlatBuffers has no root that is not a table; `planus` could not read one and the conformance suite would have nothing to compare (decision 8)                                                                              |
| `= null` on every scalar and enum field, optional or not              | rejected   | realises absence for fields that never declared `?` (ADR-0013 decision 7), makes every scalar of a foreign consumer's code optional, and still refuses a buffer from a writer that follows the earlier schema (decision 9) |
| A plain scalar for an optional scalar field, with the loss documented | rejected   | a present 0 is lost by every round trip through another implementation, because the schema states no presence for the field (decision 9)                                                                                   |
| Judge it under podbuf's category                                      | rejected   | a podbuf-only build would be told a FlatBuffers break, and the reverse (decision 10)                                                                                                                                       |

## Consequences

- **Positive — every emitted construct can hold the guarantee it implies.** The
  wrapper's pairing of discriminant and value is maintained and verified by the
  target itself (decision 1); an appended field reads as absent rather than as a
  value invented from padding (decision 3); a missing enum value reads as
  missing (decision 6).
- **Positive — `planus` validates every emitted construct.** Its two parsing
  gaps against `flatc` at the construct level — `(key)` and fixed-length arrays
  — both fall outside what this projection emits, by decision 4 and decision 3
  respectively. The oracle's remaining gap is in the identifier dimension, not
  the construct dimension: a name that reaches one of the nine words decision 7
  lists is emitted, accepted by `flatc`, and not checked by `planus`.
- **Negative — a schema whose names reach a `planus` reserved word is valid but
  outside the oracle, and a planus-based consumer cannot compile it.** Decision
  7 keeps the projection total; the price is that the oracle does not cover such
  a schema, and interoperating with a consumer that generates its code with
  `planus` requires avoiding the nine words in the five positions decision 7
  lists — including a name the transform manufactures, such as `rootType`.
- **Negative — indirection is paid for evolvability.** Every union costs a
  wrapper table, every non-table arm costs a box, and every struct pays the
  vtable and one indirection the `struct` form would have avoided. That is the
  price of remaining evolvable under compatible change, which is what the
  projection contract exists to protect.
- **Negative — a required enum field reads as optional in generated code.**
  Decision 6's `= null` renders absence where the contract states requiredness —
  a faithfulness loss, though not a new one: the target cannot express a
  required scalar or enum field at all.
- **Negative — every schema over a package that declares one of the three kinds
  gained tables, and a box table is emitted that nothing may reference.**
  Decision 8 adds one table per named scalar, per enum and per enum set. A
  schema over a package that declares none of them is unchanged, which is why
  one of this repository's three `.fbs` snapshots did not move. The earlier
  stage constraint that no FlatBuffers snapshot may move was a constraint on one
  stage, not a standing rule; every emitted schema that has a snapshot is
  compiled by the `planus` oracle. An unreferenced box table costs nothing on
  the wire, because nothing writes it unless it is a root.
- **Negative — decision 8 gives the default-elision divergence a root-level
  reach.** A conforming FlatBuffers writer omits a field equal to its declared
  default, and a box's `value` is a field like any other. At a field position
  that costs one field, which
  [`../design/flatbuffers-codec.md`](../design/flatbuffers-codec.md) records as
  driftsys/ridl#472; at a **root** it costs the whole payload, because the
  payload is that one field. A box carrying a scalar zero, or an enum at a zero
  member its enum declares, written by another implementation, is a buffer this
  projection's codec refuses. It reaches only the kinds a FlatBuffers default
  applies to: a string or a bytes box is a present offset whatever its length,
  so an empty one round-trips. Deciding otherwise is #472's, not decision 8's:
  it is the same question, met at a position where it is harder to ignore.

  _Amended 2026-09-29, when driftsys/ridl#472 was decided._ The codec now reads
  an absent box `value` as the FlatBuffers default, as it reads any absent
  non-optional scalar or enum field, so a box of 0, or of an enum's zero member,
  that another implementation wrote is read as that value. What is left of the
  reach is a box whose type excludes 0 — a range, or a range and step, without
  it, or an enum with no zero member — which has no slot only when the writer
  wrote no value, and is refused, as the same field is at any other position.
- **Positive — a present 0 in an optional field survives any conforming
  writer.** Decision 9's `= null` states presence in the schema, so a reader
  that follows it tells a present 0 from an absent optional.
- **Negative — decision 9 changes a foreign consumer's generated code.** Every
  optional scalar or enum field becomes an optional value in code generated from
  the schema (`planus`: `Option<T>`), and a buffer a foreign writer produced
  from the earlier schema, with such a field omitted at 0, now reads as absent
  where it read as 0. This projection's codec already read that field as absent,
  and the bytes it writes do not change.
- **Negative — a map lookup is linear.** With no `(key)` there is no generated
  `LookupByKey` and no binary search. The Open item names the story that may
  restore it.
- **Neutral — two scope models exist by design, not by drift.** The proto
  backend's `SymbolScope` and this backend's `Namespace` each model their own
  target's scopes, and merging them would misdescribe one target or the other.

## Open

1. **`(key)` and sorted-vector lookup, in E11.7.** A generated producer could
   hold the sortedness obligation the attribute implies, which is what decision
   4 found missing — that producer is the FlatBuffers codec, story E11.7, since
   [ADR-0018](ADR-0018-runtime-core-and-generated-surface.md) decision 16 moved
   E9.11's scope into Epic 11. Taking it would also want a contract-level
   statement that the map is ordered — which typl does not have — and a validity
   oracle that parses the attribute, which `planus` today does not.

   **Amended 2026-09-21, at the end of E11.7's implementation.** **E11.7 did not
   take it, and this item no longer names a story.** The codec landed and writes
   a map as a vector of entry tables with no `(key)`, with entries in the order
   of the generated `Vec<(K, V)>` and nothing sorting — decision 4 as written.
   **The ground is the language, and it has not moved: typl states no ordering
   on a map (§12.2).** Emitting `(key)` would assert an ordering the contract
   does not make, and oblige every producer to sort for a guarantee no typl
   declaration asks for. That is independent of any tool and is sufficient on
   its own.

   A practical note, subordinate to it and deliberately **not** the reason: this
   repository's validity oracle and its conformance round trip both run on
   `planus`, which parses no `(key)`
   ([`../design/flatbuffers-codec.md`](../design/flatbuffers-codec.md)), so
   emitting the attribute today would cost both. This must not become the ground
   — it is the reasoning the alternatives table above rejects for the
   reserved-word question, where a refusal would let a test dependency constrain
   the language, and it evaporates the moment planus gains support or a second
   oracle arrives.

   The item is parked rather than closed, and reopens on either of two
   observations: a consumer needs keyed lookup into a map without decoding it,
   which nothing in the roadmap asks for; or the oracle changes — planus gaining
   `(key)`, or a second implementation joining it — which removes the practical
   note and leaves the language ground to be answered on its own. Whoever
   reopens it files the story then.
2. **The `fixed_layout` flag has no consumer.** Decision 3 leaves it in the IR
   for a target where a fixed layout is safe — one whose schema evolution is
   closed, or a deployment that pins both schema versions. The first backend
   that takes the `struct` form owes its own record of when the form's
   fabrication hazard does not apply.
3. **Whether a non-table union arm should reference `<Name>Box`.** Decision 8
   gives a named scalar, an enum and an enum set a box named `<Name>Box`, and
   decision 2 gives a non-table union arm a box named `<Union><Arm>Box`. The two
   boxes have the same shape, so one type now has two of them wherever a union
   carries it as an arm. Decision 8 deliberately did not change decision 2: the
   arm box's name and shape are what every merged FlatBuffers snapshot and every
   emitted discriminant already carry, and collapsing the two is a wire change
   rather than a tidying. Whoever reopens it decides whether one type has one
   box, and files the story then.

## References

- [`docs/archive/2026-08-08-flatbuffers-projection-design.md`](../archive/2026-08-08-flatbuffers-projection-design.md)
  — the reasoning trail, including the measurements each decision cites; read as
  a design, not as what shipped
- [ADR-0013](ADR-0013-codegen-backend-scope.md) — the emit ceiling (decision 2),
  the transport width layer (decision 4), decision 6's width-floor precondition,
  whose closure by E9.9 is recorded there as an amendment, and decision 7
  (absence realised structurally where the target can, which decision 9 applies)
- [ADR-0016](ADR-0016-schema-projection-and-the-name-transform.md) — decision 6
  (the four projection properties decisions 2 and 3 turn on)
- [ADR-0017](ADR-0017-proto3-projection-rules.md) — decision 1 (the
  `generate_with` API and the inlining rule this backend inherits), decision 4
  (the name-totality obligation decision 5 discharges over this target's scopes)
- `docs/specification/typl-language-reference.md` — §10 (unions and the
  exactly-one-arm guarantee), §12.2 (maps carry no ordering), Appendix D (the
  transport width table, and the `struct` allowance decision 3 amends)
- [`docs/ROADMAP.md`](../ROADMAP.md) — E9.9 (the story this record comes from),
  E11.7 (the FlatBuffers codec, where the Open item 1 question reopens —
  ADR-0018 decision 16 moved E9.11's store and dispatcher into Epic 11)
- `crates/ridl-backend-flatbuffers/src/lib.rs` — the implementation

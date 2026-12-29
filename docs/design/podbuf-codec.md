# The podbuf payload codec

The generated `Payload<Podbuf>` implementation a package carries, the read-in-
place C header, and the layout both read, as built. The binding choices are
[ADR-0031](../decisions/ADR-0031-podbuf-projection-rules.md) (the projection:
what the bytes are, what `verify` checks, how a type evolves),
[ADR-0020](../decisions/ADR-0020-third-encoding-runtime-layering-and-plugin-system.md)
decisions 1, 3, 5, 8 and 9 (the encoding's place in the matrix, the domain types
that carry no layout, the cargo feature, the codegen model) and
[ADR-0021](../decisions/ADR-0021-ridl-rt-0.1-api-and-release.md) decisions 7 and
8 (`Encoded.bytes`, the encoding features). The reasoning and the measurements
behind the encoding's shape are the archived design
[`../archive/2026-10-24-podbuf-design.md`](../archive/2026-10-24-podbuf-design.md).

**The codec is emitted on request.** `ridl build` emits the Rust codec, with the
descriptors and the face, only when the manifest's `[backend.rust] encodings`
names `podbuf`; the C header is written by `ridl build --emit podbuf`
(`<base>.h`). Every payload also carries its own zeroed buffer,
`Payload<Podbuf>::BUFFER`, an `Aligned` array of `MAX_SIZE` bytes, because a
podbuf buffer starts on an 8-byte boundary. The face puts a `BUFFER` on the
stack for a signal, an event, a command and a query only; a fixed has no face
method and reserves nothing in the size table, and its payload, up to 65,280
bytes, is read through the view in place. A member that a `[limits.interaction]`
entry raises above 16,128 bytes pays for its own stack buffer, up to 65,280
bytes: a target with a small stack uses the encode API that takes a caller's
buffer, or does not raise the member
([ADR-0030](../decisions/ADR-0030-transfer-and-bound-limits.md) decision 5).

## Where the code is

| What                                                                     | Where                                                                   |
| ------------------------------------------------------------------------ | ----------------------------------------------------------------------- |
| The layout law: placements, flags, descriptors, `elem_size`, enum widths | `crates/ridl-ir/src/projection/podbuf.rs`                               |
| The size bound (`max_size`)                                              | `crates/ridl-ir/src/projection/podbuf.rs`                               |
| The size state of a payload, as the sizer reports it                     | `crates/ridl-ir/src/projection/size/podbuf.rs`                          |
| The layout carried in the codegen model (`Model.podbuf`)                 | `crates/ridl-ir/src/codegen/podbuf.rs`                                  |
| The reading and writing the emitted code calls                           | `crates/ridl-rt/src/podbuf.rs`                                          |
| The Rust codec emitter                                                   | `crates/ridl-backend-rust/src/codec_podbuf.rs`                          |
| The `Sizes<Podbuf>` table and the aligned buffers                        | `crates/ridl-backend-rust/src/descriptors.rs`                           |
| The claim table entries for the generated names                          | `crates/ridl-backend-rust/src/claims.rs`                                |
| The C header emitter                                                     | `crates/ridl-backend-podbuf/src/lib.rs`                                 |
| RIDL-153 to RIDL-155, the build-time errors                              | `crates/ridlc/src/design_lints/podbuf.rs`                               |
| RIDL-156 `podbuf-padding-order`                                          | `crates/ridl/src/podbuf_padding.rs`                                     |
| `podbuf_inline_append`, the inline-use rule of `ridl diff`               | `crates/ridl-diff/src/walk.rs`                                          |
| `podbuf_remote_inline_growth`, the remote-growth rule                    | `crates/ridl-diff/src/remote_inline.rs`                                 |
| `podbuf_width_change`, the integer-change rule of `ridl diff`            | `crates/ridl-diff/src/walk.rs`                                          |
| `strict_enum_append`, the strict-enum rule of `ridl diff`                | `crates/ridl-diff/src/walk.rs`, `crates/ridl-diff/src/remote_inline.rs` |
| The `encodings` list (`WireEncoding`) the entry points take              | `crates/ridl-backend-rust/src/lib.rs`                                   |
| The marker `Podbuf` and the `Payload`, `View` and `Malformed` it shares  | `crates/ridl-rt/src/encoding.rs`, `payload.rs`                          |

## The layout is computed once, outside the emitters

A type's head, its placements, its flags fields, its pads, the form of each
field and the size bound are computed in `ridl_ir::projection::podbuf` and read
by every consumer: the Rust codec, the C header, the sizer, the
`podbuf_inline_append`, `podbuf_remote_inline_growth` and `podbuf_width_change`
rules of `ridl diff`, the padding lint and the build-time errors. Emitters and
plugins read the layout from the codegen `Model` (`Model.podbuf`,
`PodbufProjection`), so an out-of-tree plugin reads the same numbers (ADR-0020
decisions 8 and 9; the model's layout is described in
[`codegen-plugins.md`](codegen-plugins.md), "The podbuf projection"). Analysis
consumers call the shared projection over their IR package scopes; diff uses the
respective old and new resolution scopes. Nothing in the projection spells a
Rust or C name. The `strict_enum_append` rule of `ridl diff` compares the
declaration's members and whether it is `open` on each side, without reading a
layout. Remote reporting follows
[ADR-0031 decision 13](../decisions/ADR-0031-podbuf-projection-rules.md)'s
remote strict enum amendment.

**Presence belongs to a field.** A struct or tuple field can be optional,
including a field that holds an array. For an optional map value, the C header
uses a flag bit in each entry to indicate whether the value is present. The Rust
podbuf codec refuses an optional map value.

Neither an inline array nor an array in the tail has a presence bit per element.
The Rust podbuf codec and the C header refuse optional array elements in the
heads they generate, including in a nested collection or an induced tuple. The C
header skips zero-size heads. The Rust codec checks them even when the array
length is zero. Both generators check the field types in the codegen model
because the element form used to compute the size and stride carries no presence
information. This is a generation error and does not change `ridl check`.

A declared enum uses the narrowest integer that holds its live values, signed
when any value is negative. TYPL-225 limits those values to int32, so source
enums need at most 32 bits. Enum sets retain widths up to 64 bits
([ADR-0014 decision 16](../decisions/ADR-0014-ir-encodings.md)).

**The model carries two additions beyond the heads.** `Declaration.podbuf` is
the size state of a declaration as a payload root, which becomes `MAX_SIZE`.
`PodbufProjection.boxes` holds the one-field head of each named scalar, enum or
enum set that can be laid out, because interfaces use such types as payloads and
a plugin may not compute a layout or a bound itself. A box is in no index of
`heads`.

`ridl_rt::podbuf` decides no layout. It is handed sizes, offsets and alignments.

## What is emitted, and where

For each struct, union and named induced tuple, the Rust codec emits:

- `TPodbufHead`, the `#[repr(C, align(8))]` struct, with every pad written as a
  `_pad<offset>` field, and `const` assertions on `size_of` and `offset_of!` for
  the head and each field. A toolchain that lays the struct out differently
  fails the build, on any target.
- `TPodbufView<'a>`, the read-in-place view, with one accessor per field. A
  union has `TPodbufArm<'a>` beside it, one variant per arm.
- `impl T { __ridl_podbuf_encode, __ridl_podbuf_encode_at, __ridl_podbuf_verify, __ridl_podbuf_verify_at, __ridl_podbuf_decode }`.
  The `_at` forms work at a given head offset, which is how a nested struct, an
  array element and a union arm are written and checked in place.
- `impl Payload<Podbuf> for T`, with `MAX_SIZE`, an `Aligned` `Buffer` and
  `BUFFER`, `View<'a> = TPodbufView<'a>`, and `encode`, `verify` and `decode`
  over the functions above.

A named scalar, an enum and an enum set used as a payload root has, in the Rust
codec, a view with one accessor, `value`, the `Payload<Podbuf>` implementation,
and no head struct; the C header gives it a one-field head (see "The C header").
The claim table reserves the generated type names, `TPodbufHead`, `TPodbufView`
and `TPodbufArm`, so a ridl name cannot collide with one; the `__ridl_podbuf_*`
functions need no claim, because no typl name spells a leading `__`, and a view
accessor is the field's own name on the view type.

The generated code holds no `unsafe`. The only access to the buffer is through
`ridl_rt::podbuf::Region`, which reads a little-endian value over a
bounds-checked slice and returns 0 past the size the producer wrote.

## `ridl_rt::podbuf`

The module is behind the `podbuf` feature, takes no dependency, allocates
nothing and has no `unsafe`. On a big-endian target it does not compile.

| Item                              | What it does                                                                                                                     |
| --------------------------------- | -------------------------------------------------------------------------------------------------------------------------------- |
| `Preamble`                        | reads the 8-byte preamble; refuses an unaligned buffer or a bad `head_size`                                                      |
| `Region`                          | a window over a head, an element or an arm; every load returns 0 at or past the size the producer wrote                          |
| `Desc`, `ArrayDesc`               | the two descriptor layouts, with `is_zero`                                                                                       |
| `tail_range`                      | the bounds and alignment check of a descriptor's data, by checked arithmetic                                                     |
| `text`, `has_nul`, `scalar_count` | the string checks: the closing NUL, no inner NUL, valid UTF-8, and the count of scalar values                                    |
| `Writer`                          | fills the caller's slice, zeroing every reserved byte the encoder does not write; the tail blocks are written in placement order |
| `Aligned<T>`                      | gives a byte array the 8-byte alignment of a buffer                                                                              |

The shared error variants are `Malformed::Preamble`, `Stride`, `Terminator` and
`KeyOrder`, and `EncodeError::Unaligned` and `EncodeError::Layout { at }`
([the `ridl-rt` record](ridl-rt.md)). A string that is not UTF-8 reuses
`Malformed::Utf8`.

## `encode`, `verify`, `decode`, `MAX_SIZE`

**`encode`** reserves the head with `Writer::reserve_head`, stores each field,
and appends each tail block in the order of the head's placements, depth first.
The writer zeroes every reserved byte that the encoder does not write
(`tail_data` copies the data of a string or bytes field over its block and
writes only the closing NUL), so pads, the preamble's `reserved` word and an
absent optional's bytes are zero without a separate write. The encoder sorts the
entries of a map by key; it refuses with `EncodeError::Contract` a string that
holds U+0000 (`Pattern`), a duplicate map key (`Unique`) and a NaN map key
(`Range`), a collection outside its bounds (`Length`), a value outside its typl
constraints, and a value of an `open` enum or enum set whose integer does not
fit the width its declared values infer, when that width is below 64 bits
(`Range`, naming the declaration). A deprecated field is written as its init
value. A buffer that does not start on an 8-byte boundary gives
`EncodeError::Unaligned`; a store outside the bytes written gives
`EncodeError::Layout`.

**`verify`** is a call tree, not a worklist: each head type has its own
`__ridl_podbuf_verify_at(buf, at, size, tail)`, and a nested head, an array
element, a union arm or a map entry is checked by the function of its type. typl
has no recursive shape, so the depth is bounded by the type. It allocates
nothing. A union arm whose type has no field is bounds-checked through its
descriptor and has no content check, so an older reader accepts the arm a newer
producer wrote after the arm type gained a field. A boolean above 1 is
`Contract` with the rule `Range`; a value that a strict enum does not declare,
or a bit that a strict enum set does not declare, is `Contract`; an `open` enum
accepts every value of its width and an `open` enum set every bit (ADR-0031
decision 12); an absent optional whose bytes are not zero is `Contract` with the
rule `Variant`; the structure faults are `Malformed` variants.
`Payload<Podbuf>::verify` applies no length check: it reads what the preamble,
the head and the descriptors reference and ignores the bytes past them, so an
older reader accepts the longer buffer a newer writer produces after a
compatible append
([ADR-0030](../decisions/ADR-0030-transfer-and-bound-limits.md) decision 19,
which closes [ADR-0031](../decisions/ADR-0031-podbuf-projection-rules.md) open
item 2). Its work is bounded by the maxima the reader's type declares, not by
the buffer: each descriptor's `len` is checked against the declared bound before
its data is read (ADR-0031 decision 8, rule 4). The size of a payload is refused
by the transport, against the interaction's limit from the catalog, before
`verify`; an embedder that calls `verify` on bytes no binding has checked, such
as the gate of the podbuf trust model, checks the length against the
interaction's limit itself. `Malformed::TooLarge` stays in `ridl-rt` and is
returned by no generated codec. The full list of checks, and what is not
checked, is ADR-0031 decision 8.

**`decode`** builds the owned domain value from a view that `verify` returned,
and allocates for `String`, `Vec` and maps as the other codecs do. The view and
`decode` read a value that an `open` enum does not declare as its `Unknown`
variant, which holds the integer, and an `open` enum set keeps every bit, so
`encode` writes such a value back unchanged. The raw value of a 64-bit enum set
is the bit pattern of its wire integer held in an `i64`: a `u64` of 2^63 or more
reads as a negative raw value and is written back as the same `u64`.

**The view.** The accessors read through `Region`. A scalar read is one bounds
check and one load. A `string` accessor returns a `&str` built by
`core::str::from_utf8`, so each read scans the string once: the check cannot
fail after `verify`, and it is the price of generated code with no `unsafe`.

**`MAX_SIZE`** is the preamble, the head and the largest tail, computed by
`ridl_ir::projection::podbuf::max_size`, with every optional present and every
bound at its maximum, and with the worst-case alignment gap before each aligned
tail block. It is the computed bound, uncapped, and equals the descriptor's
bound: ADR-0030 decision 3, which asked each backend to cap it at the payload
ceiling, is withdrawn. A type with no finite bound has no codec. The limit of an
interaction's payload is a rule of the catalog, checked at check time
(ADR-0030).

## The face names this codec through `Payload<Podbuf>` and `Sizes<Podbuf>`

The generated interaction face is generic over its port's encoding. With
`encodings` naming `podbuf`, the descriptors module emits a `Sizes<Podbuf>`
table for each interface, built from each payload's
`<T as Payload<Podbuf>>::MAX_SIZE`; the claim and event buffers of the table are
`Aligned`. A payload with no finite podbuf bound is refused or skipped the same
way as under the other encodings, so the table has no `None`
([the interaction face record](interaction-face.md)). A port whose encoding the
package did not generate has no `Sizes<Podbuf>` table, and binding a face over
it is refused at the binding by the `Sizes` bound.

## The C header

`ridl-backend-podbuf` writes one header per package. It holds the preamble and
descriptor structs and the helper functions, each behind its own guard so that
the headers of two packages can be included together; one `struct` per head,
with `_Alignas(8)` on its first member and every gap as a `_padN` member;
`_Static_assert` checks on `sizeof` and `offsetof` for every head and field; the
constants of the enums, enum sets and union tags, with a comment before the
constants of each enum and enum set that states whether it is strict (a value or
bit outside the constants is not valid) or open (it is valid and is kept); and
inline accessor functions. `<owner>_<member>_at` reads a field from a head of a
size the caller gives and answers 0 (or `NULL`) for a field past it; the head of
a declaration also has `<owner>_<member>`, which reads a whole buffer through
the preamble's `head_size`. `<member>` is the C member name: the typl name of a
struct field or a tuple member under the pinned `snake_case`. A C keyword
followed by zero or more `_` takes one more `_` (`int` is `int_`, `int_` is
`int__`); the accessor removes only that one underscore (`<owner>_int_at`,
`<owner>_int__at`). A member equal to the presence test of another member of the
same head is refused by the name claims in a struct and a tuple. A member equal
to the `_at` accessor of another member or to the head type is refused only in a
struct, because a tuple head has no bare accessor
([ADR-0016](../decisions/ADR-0016-schema-projection-and-the-name-transform.md),
amendment of 2026-11-03 from driftsys/ridl#1114). A foreign struct, tuple or
union that a field lays out inline is defined again behind a
`<PKG>_<TYPE>_HEAD_DEFINED` guard. Each tuple has one head, which every position
that lays the tuple out inline names, in the declaring header and in an
importing header alike; when two positions share one tuple, and so one head, is
stated in
[ADR-0031 decision 7](../decisions/ADR-0031-podbuf-projection-rules.md)
(amendment of 2026-10-31). The importing header names a foreign tuple's head by
the declaring package's induced name, so the two headers define the head under
one guard with one text. The importing lowering reads that name from the
declaring package's own lowering, so a tuple two positions share is named the
same whatever order the importing package reaches the two positions in
(amendment of 2026-11-01). Two tuples of one package that induce one wire name
(a struct field `sizeField2` next to position 2 of the tuple at `size`),
whatever their layouts, are refused in both headers: the declaring header
through its C name claim, an importing header by refusing the head that reaches
them, with a cause that names both paths. A head reached only through a tail
descriptor, an array element or a map entry, is not laid out inline, so an
importing header does not define it.

The header also holds a head for each named scalar, enum and enum set the
package declares that can be laid out (`PodbufProjection.boxes`), whether or not
an interface sends it: `<owner>_head`, with one member `value` at offset 0, its
pads and its `_Static_assert` checks, and the accessors `<owner>_value_at` and
`<owner>_value`, as for the head of any other declaration. A box whose head has
no byte (`bytes [0]`) has no head and no accessor. A box head is defined only in
the header of the package that declares the type: a consumer of an interface
that sends a foreign boxed root includes that package's header.

Every C name the header defines is claimed once: first the fixed names of the
preamble (`ridl_podbuf_*` and `RIDL_PODBUF_PREAMBLE_*`), the C17 names defined
by the included `<stdint.h>` and `<stddef.h>`, and the include guard of the
header (`RIDL_PODBUF_<PKG>_H`), then the constants of the enums, enum sets and
union tags, the head type names, the guard macro of each head, and the accessor
and presence-test functions. A package where two are equal is refused, with a
message that names both claimants: a constant equal to the guard of a head (an
enum `Gear` with a value `BOX_HEAD_DEFINED` next to a struct `GearBox`), which
would make the `#ifndef` drop the head; a box head whose name equals the name of
a tuple head (a scalar `HubSize` next to the tuple at `Hub.size`), which the
Rust backend refuses too; or an accessor equal to a preamble helper (a struct
`Desc` with a field `at` in a package `ridl.podbuf`, `ridl_podbuf_desc_at`). The
standard-header claims cover the integer types, limit macros and constant
macros, including the optional fixed-width forms, and `size_t`, `ptrdiff_t`,
`wchar_t`, `max_align_t`, `NULL` and `offsetof`. They use one fixed table beside
the preamble-name table. An accessor named `max_align_t` (`package max`,
`struct Align`, field `t`) or a constant named `UINT_LEAST8_MAX` is refused with
the same message naming both claimants. Names that only match a future-use
reserved pattern, such as `UINT_CUSTOM_MAX`, are not claimed. A struct, a union
or a box with no podbuf size bound is refused. The header carries `#error` on a
big-endian target, and has no `verify`: the gate is Rust.

**The headers of one build are checked against each other.** The C names are not
unique across packages: the `.` of a package name and a `_` from the snake case
of a type name spell the same character, so `package veh` with
`type CommonSpeed` and `package veh.common` with `struct Speed` both derive
`veh_common_speed_head` and the guard `VEH_COMMON_SPEED_HEAD_DEFINED`, with two
layouts, and a C file that includes both headers fails on the second's
`_Static_assert` lines. The same holds for an accessor against a head
(`x_y_z_head`, the whole-buffer accessor of the field `zHead` of `x.Y` and the
head of `x.y.Z`), for the head of a tuple against the head of a struct
(`a_hub_size_head`, the tuple at `a.Hub.size` and `a.hub.Size`), and for a
constant against the include guard of another header (`RIDL_PODBUF_A_H`, the
value `H` of an enum `A` of `ridl.podbuf` and the guard of `a.h`). Before
`ridl build --emit podbuf` writes any header,
`ridl_backend_podbuf::check_c_names` renders the header of every package of the
build (`others`, the same scope every code emit reads, `ridl.std` included when
present) and compares the claims. Each claim carries the identity of the entity
it names, (declaring package, entity key, role): a declaration by its declared
name in its package, a tuple by its wire name in the package that declares it
(`NestedTuple.package` and `NestedTuple.wire` for a tuple of another package); a
union arm and a map entry are reached through a descriptor, so no importing
header defines their heads. The claim of a head and of its guard also carries
the text of the guarded definition, so that a disagreement between the two
lowerings of one tuple
([ADR-0031 decision 7](../decisions/ADR-0031-podbuf-projection-rules.md),
amendment of 2026-11-01) is refused rather than written. Two headers claim one
name for one entity only when the identities are equal and, for a head or a
guard, the definitions are equal: the second definition of a head one package
declares and another lays out inline is accepted only when its text is identical
to the first, and equal identities with two texts are refused. A name claimed
for two or more entities is one detached error, which names one claimant per
entity and its package; on any clash no `.h` is written for the build, the
per-package files of the other emits are still written (the generated crate's
`lib.rs` and `Cargo.toml` are not, as on any error of a build), and the build
exits 1. A package whose own header is refused is skipped by the check, because
its own generation reports that refusal; in a run that found a clash the podbuf
backend is not called, so that refusal is reported only once the clash is
repaired. The check runs after the deployment is selected, so a clash together
with a deployment no source declares is still a usage error.

## Determinism

The bytes of a value are fixed by the layout law, the sorted map entries and the
zero fill. The same value always encodes to the same bytes, and the tail order
is the order of the head's placements, depth first.

## Conformance

The encoding has no second implementation, so the oracle is the law itself.

- `crates/ridl-backend-rust/tests/podbuf_conformance.rs` holds a table of values
  with the buffers written by hand from the law, field by field, and the codec
  is held to those bytes. It also runs every truncation and every single-byte
  replacement of valid buffers, and a seeded random mutation pass, through
  `verify` and the accessors, and requires no panic and no out-of-bounds read.
  It compiles two versions of the same type and reads each version's bytes with
  the other's reader, in both directions, for an appended field, a longer and a
  shorter stride, and a head that inlines a struct of another package. It
  compares the numbers in the emitted `const` assertions with
  `ridl_ir::projection::podbuf` computed directly from the IR, and checks the
  generated module for `thumbv7em-none-eabihf`.
- `podbuf_encode.rs`, `podbuf_verify.rs` and `podbuf_roundtrip.rs` cover the
  encoder duty, each rule of `verify`, the `Payload<Podbuf>` implementation and
  the size tables.
- `crates/ridl-backend-podbuf/tests/c_compile.rs` compiles the headers as C11
  with the host compiler and no warning, runs the `_Static_assert` checks with
  `clang` for i686, AArch64 and ARMv8-R, and reads a hand-written buffer through
  the accessors. A skip with no compiler becomes a failure under
  `RIDL_REQUIRE_CC=1`.
- `just demo` checks the generated cabin crates for `i686-unknown-linux-gnu` and
  `aarch64-unknown-linux-gnu`, so the layout assertions are evaluated for a
  32-bit and a 64-bit target, and runs one value through the cabin crate's
  codec. `just compat-check` tests `ridl-rt` with every feature at the minimum
  Rust version, and `just wasm-check` checks `ridl-rt` with every feature, and
  `ridl-backend-podbuf`, for `wasm32`.
- `ridl-rt-conformance` holds the port contract tests, which do not depend on an
  encoding, so it has no podbuf case.

## Remote inline evolution

The comparison uses a separate old/new package scope. A remote struct, enum,
enum set or scalar typedef whose podbuf size grows while held inline by a
surviving old consumer use draws `podbuf_remote_inline_growth`, even when only
its pin changes. A union head has a fixed size of 16 bytes and does not grow.
The consumer owns that change; imported declarations remain resolution context.
[ADR-0031 decision 10](../decisions/ADR-0031-podbuf-projection-rules.md) owns
the holder boundaries, pad-fit rule and deferred cases. Its decision 13 owns
history handling and uncertainty. The
[CLI reference](../book/cli-reference.md#baseline-context) owns retained
evidence, validation and explicit recovery; enriched baselines retain complete
reached remote packages so comparison does not depend on the old cache
surviving. Any unresolved remote name encountered on the old side records a
context issue, including at a payload root or a producer-sized boundary. This is
deliberately conservative: it is broader than unresolved relevant inline uses
alone. An unresolved remote name on the new side also records an issue when its
consumer use survives. An issue's reason is missing evidence, a declaration that
cannot be laid out, or a changed declaration kind. An explicit podbuf comparison
refuses missing or unusable evidence rather than inferring compatibility.
[ADR-0031 decision 13](../decisions/ADR-0031-podbuf-projection-rules.md) and the
[CLI reference](../book/cli-reference.md#ridl-baseline) own the catalog-history
evidence requirements for affected units.

This coverage replaces the shared-current-context limitation recorded on
2026-10-31. Local append layouts also use their respective historical scopes. It
does not certify earlier catalog history or compare unrelated remote contracts.
The
[archived remote-inline design](../archive/2026-11-02-podbuf-remote-inline-design.md)
and [implementation plan](../archive/2026-11-02-podbuf-remote-inline-plan.md)
retain the approved direction and implementation sequence; their proposed
wording is historical. The operational contract is the CLI reference linked
above.

## Known gaps

| Gap                                                                                                                                                                                                      | Issue                        |
| -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------- |
| A string that holds U+0000 cannot be encoded                                                                                                                                                             | a limit of the encoding      |
| The C names of two headers from two separate builds are not checked against each other; a C file that includes both can meet one name with two definitions                                               | the check is per build       |
| The claimed names of `<stdint.h>` and `<stddef.h>` are the C17 ones; the C23 additions (the `*_WIDTH` macros, `nullptr_t`) are not claimed, so a header built with `-std=c23` can still meet one of them | the list is C17              |
| TypeScript and wasm have no podbuf codec; those boundaries keep FlatBuffers                                                                                                                              | ADR-0020 decision 2          |
| Equal-size remote layout changes, shrinkage and general dependency semantic changes are not classified by the remote-growth rule                                                                         | ADR-0031 decisions 10 and 13 |

## Trace

- Roadmap: [`../ROADMAP.md`](../ROADMAP.md)
- Decisions: [ADR-0031](../decisions/ADR-0031-podbuf-projection-rules.md),
  [ADR-0020](../decisions/ADR-0020-third-encoding-runtime-layering-and-plugin-system.md)
  decisions 1, 3, 5, 8 and 9,
  [ADR-0021](../decisions/ADR-0021-ridl-rt-0.1-api-and-release.md) decisions 7
  and 8, [ADR-0030](../decisions/ADR-0030-transfer-and-bound-limits.md) decision
  3
- Design records: [`ridl-rt.md`](ridl-rt.md),
  [`interaction-face.md`](interaction-face.md),
  [`codegen-plugins.md`](codegen-plugins.md),
  [`flatbuffers-codec.md`](flatbuffers-codec.md)
- The reasoning and the measurements:
  [`../archive/2026-10-24-podbuf-design.md`](../archive/2026-10-24-podbuf-design.md)

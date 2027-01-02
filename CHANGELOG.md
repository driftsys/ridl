# Changelog

## [0.27.0] (2027-01-02)

### Features

- **ridl:** keep a history of compatible hashes per interface ([#1681])
  ([b0a072d])
- **typl:** rename the pattern constraint keyword match to matches ([#1680])
  ([d333deb]), refs driftsys/ridl#1676
- **ridl-backend-rust:** render contract clauses from resolved expression trees
  ([#1678]) ([61d82b8]), closes [#704]
- **ridl-loopback:** accept an app interface by interface ([#1679]) ([c649d94]),
  refs [#1537]
- **ridl-rt:** expose the interface hash and restrict a port to one interface
  ([#1677]) ([01ed16d]), refs [#1537]
- **ridl-descriptor:** hash each interface in the codegen model and the catalog
  descriptor ([#1670]) ([2a006fe]), refs driftsys/ridl#1537

### Bug Fixes

- **ridl-ir:** follow the resolved names of a contract clause in the hashes and
  the diff ([#1675]) ([fbdc25e])
- **ridl-diff:** report each other change of a body beside an added member
  ([#1672]) ([f9b51a7]), closes [#1671]
- **ridl:** keep only compatible catalogs in the history of a unit ([#1669])
  ([4429e9a])
- **ridl-sem:** give an enum named result one meaning in a clause ([#1668])
  ([7695722]), fixes [#1667]
- **ridl-backend-rust:** allow the snake case lint a member name draws ([#1666])
  ([f35c98c]), closes [#1663]
- **ridl:** evaluate enum constants in their enum domain ([#1665]) ([641b934]),
  closes [#1661]
- **ridl-mcp:** report enum references in contract clauses ([#1664])
  ([af05bfd]), closes [#1662]
- **ridl-backend-rust:** allow the naming lint a declared name draws ([#1660])
  ([73c5bb5]), closes [#1654]
- **ridl-lsp:** resolve the names inside a require or ensure clause ([#1659])
  ([19b4d69]), closes [#1606]
- **ridl:** evaluate a chain to a Duration constant as a duration ([#1658])
  ([9ece365]), closes [#1614]
- **ridl-syntax:** report an unclosed delimiter at its opening token ([#1657])
  ([1bd729d]), closes [#1578]
- **ridl-backend-rust:** reject optional podbuf elements and escape bidi
  controls ([#1656]) ([afd0a7e])
- **ridl-backend-rust:** avoid lints on array fills, enum set bits and doc tabs
  ([#1652]) ([9796999])
- **ridl:** accept a leading byte order mark in snapshots and baselines
  ([#1651]) ([0e5de1f])
- **ridl-backend-flatbuffers:** write a schema reference that flatc binds, or
  refuse it ([#1650]) ([6c5171a])
- **ridl-sem:** apply the sign of -NAME and check counts, untyped constants and
  duration reads ([#1649]) ([7e1d1c1])
- **ridl-mcp:** report the uses of a constant in ridl_references ([#1640])
  ([70c45a1])
- **ridl-backend-rust:** make a generated crate pass its own lints and doctests
  ([#1639]) ([29dfe30])
- **ridl-sem:** refuse a duration above 2^63-1 microseconds ([#1638])
  ([0e71109])
- **ridl-backend-flatbuffers:** bind each schema reference to its target
  ([#1637]) ([094e9b1])
- **ridl-ir:** do not follow names inside a string constant in the catalog hash
  ([#1636]) ([8185ccc])
- **ridl-sem:** refuse a fractional array or map count ([#1635]) ([1c19977])
- **ridl-sem:** refuse a constant whose value or named type does not fit
  ([#1634]) ([cb57a10])
- **ridl-core:** accept a byte order mark at the start of a lock file ([#1633])
  ([6f9d4f2])
- **ridl-backend-flatbuffers:** qualify a declaration named like a scalar type
  ([#1632]) ([9a3d92c])
- **ridl-syntax:** refuse a raw control character in a string literal ([#1631])
  ([632da6f])
- **ridl-backend-rust:** return the value written on a signal from init()
  ([#1627]) ([02b0cba])
- **repo:** read a captured text with a here-string in the gate recipes
  ([#1626]) ([e904f19])
- **ridl-backend-rust:** decide a Default impl the same way across packages
  ([#1624]) ([8005728])
- **ridl-sem:** accept a constant declared boolean in a contract ([#1623])
  ([7c6e0fb])
- **ridl-sem:** decode the escapes of a string literal ([#1622]) ([364b0bd])
- **ridl-backend-rust:** build a foreign empty enum set through Default
  ([#1616]) ([cc3d8bb])
- **ridl-backend-flatbuffers:** qualify a table name a parent package declares
  ([#1615]) ([eca419a])
- **ridl:** refuse a named file whose extension is not a RIDL extension
  ([#1613]) ([72db5fe])
- **ridl-sem:** accept a bare integer or float constant in a contract ([#1612])
  ([58b8001])
- **ridl-backend-flatbuffers:** write an enum before a table that uses it
  ([#1609]) ([7a6e8d1])
- **ridl-backend-ts:** refuse the names that fail beside another declaration
  ([#1599]) ([418ca57])
- **ridl-sem:** apply the written limits of every string and bytes length
  ([#1598]) ([6fec81c])
- **ridl-backend-flatbuffers:** refuse an enum value `null` on a `= null` field
  ([#1597]) ([5697373])
- **ridl-backend-ts:** read the flatc member of a field name with an underscore
  ([#1596]) ([fdba3d5])
- **ridl-backend-rust:** give a nested member only what its face carries
  ([#1595]) ([d9a0463]), refs driftsys/ridl#1592
- **ridl-backend-ts:** refuse the names whose TypeScript never type-checks
  ([#1590]) ([d8a9f3e])
- **ridl-backend-ts:** name what flatc renames in the codec module ([#1589])
  ([428c110])
- **ridl-backend-rust:** call a member through a path, not a dot call ([#1587])
  ([e420cbf])
- **ridl-sem:** refuse integer values outside their domain, inverted length
  bounds and empty enums ([#1586]) ([dbde9b1])
- **ridl-fmt:** keep a comment after `=` in a type or field init ([#1585])
  ([36f1fd1])

### Documentation

- **ridl:** record compatibility per interface and archive its design ([#1683])
  ([6bd249e])
- **docs:** correct the running-a-program commands and record the series rule of
  the stability policy ([#1584]) ([4fd4832])
- **repo:** format with prim 0.11 ([#1574]) ([6443707])

### BREAKING CHANGES

#### What to do when you upgrade

1. Regenerate and redeploy the app and the platform together for each unit whose
   catalog hash changes (the five cases below). To find such units, compare the
   catalog hash that `ridl describe` prints for a build of each release
   ([#1675], [#1636], [#1622], [#1598], [#1649]).
   - A unit with a contract clause that names a constant or an enum of another
     package, or whose clause text made the old scan include an unrelated
     declaration, for example one spelled like a parameter or a field ([#1675]).
   - A unit that reaches a string constant whose longer text holds the name of a
     declaration that nothing else in the catalog reaches ([#1636]).
   - A unit that reaches a string literal that holds a backslash ([#1622]).
   - A unit that reaches a `string` or `bytes` length written `[n..]`, `[..n]`
     or with a decimal point, whose limits now apply ([#1598]).
   - A unit (the hash can change) that reaches a value written `-NAME`
     ([#1649]).
2. Rebuild each consumer that was built against an earlier catalog than your
   published baseline: each existing `<unit>.catalogs` file keeps only its first
   hash, for every unit, and a unit with a clause described above starts a new
   history ([#1669], [#1675]).
3. Run `ridl baseline` and commit the result. It adds `# history rules: 1` to
   `<unit>.catalogs` and writes a second file, `<unit>.interfaces`, which you
   must also commit ([#1669], [#1681]). This file lets a platform accept an app
   interface by interface. A rename of a service with an inline body restarts
   the list of its interface.
4. `matches` is now a reserved word. Rename each declaration, field, parameter
   or other item with that name ([#1680]).
5. Run `ridl fmt` to rewrite the constraint keyword `match` to `matches`.
   `match` is accepted for this release only, with warning TYPL-117 ([#1680]).
6. Run `ridl check` and `ridl build` on every workspace: several sources that
   passed are now refused (see below).
7. Check CI steps that run `ridl diff` or `ridl baseline`: `ridl diff` can now
   exit 1, and `ridl baseline` can now exit 2, where each exited 0 ([#1672],
   [#1675], [#1669]).

#### Source and input that is now refused

- **typl:** `matches` is a reserved word. `match` as the pattern keyword draws
  warning TYPL-117, and the next minor release removes it. Rename items named
  `matches`, and run `ridl fmt` ([#1680]).
- **ridl-sem:** integers outside `int64`, length bounds above 2^64-1, fixed
  array counts above 2^63-1, inverted or negative length bounds, and a strict
  `enum` without a value or a `union` without an arm (TYPL-227) are errors.
  Correct the declaration ([#1586]).
- **ridl-sem:** `[n..]`, `[..n]` and decimal-point lengths of `string` and
  `bytes` were ignored and now apply. Invalid limits, a `step` on a length, and
  init values outside the limits are refused. Correct the limit or the init
  value ([#1598]).
- **ridl-sem:** a constant whose value does not fit its declared type or
  constraints is refused, and so is an init or constant that names a constant of
  another named type. Correct the value or the type ([#1634]).
- **ridl-sem:** an array or map count with a fractional part, such as `2.5`, is
  TYPL-111. Write a whole number ([#1635]).
- **ridl-sem:** `-NAME` now gives the negated value everywhere. A value that
  then breaks a rule, a minus on a non-numeric name, a count that is not a
  number, and an untyped constant that names an unknown name or forms a cycle
  are refused. Check each use of `-NAME` ([#1649]).
- **ridl-sem:** a duration above 9223372036854775807 microseconds, in a timing
  annotation, a contract clause or `[defaults]` of `ridl.toml`, is refused.
  Write a smaller value ([#1638], [#1649]).
- **ridl-sem:** in an `ensure`, `result` is always the return value, so
  `result.MEMBER` no longer reads an enum named `result`. Rename the enum
  ([#1668]).
- **ridl-syntax:** an invalid escape in a string literal, a lone surrogate, or a
  raw character U+0000 to U+001F between the quotes is FORM-102. Write a valid
  escape, such as `\t` ([#1622], [#1631]).
- **ridl:** a file named on the command line, or in an MCP tool `path`, must end
  in `.typl`, `.ridl` or `.rsdl`; `/dev/stdin` is refused, and `ridl fmt` no
  longer rewrites `.rxdl` or `.rmdl` files. Rename the file or change the script
  ([#1613]).
- **ridl-backend-ts:** `--emit typescript` refuses names whose output did not
  type-check. Rename the item; `docs/design/ts-codec-table.md`, "Refused names",
  lists them ([#1590]).
- **ridl-backend-ts:** with `codec = true`, the build refuses two names of a
  package that collide in the output of `flatc`, such as the fields `a1` and
  `a_1`. Rename one of the two ([#1599]).
- **ridl-backend-flatbuffers:** an enum value `null` is refused when the enum
  has no zero member or a field of it is optional. Rename the value ([#1597],
  [#1632]).
- **ridl-backend-flatbuffers:** a reference that no spelling makes `flatc` bind
  to the intended declaration is refused. Rename the package segment or the
  declaration that the message names ([#1632], [#1637], [#1650]).
- **ridl-backend-rust, ridl-backend-podbuf:** podbuf output refuses arrays with
  optional elements. Make the element a struct with an optional field, or do not
  select podbuf ([#1656]).

#### `ridl diff` verdicts, hashes and baselines

- **ridl-ir:** hashes follow the declaration that each name in a contract clause
  resolves to. The hash of some units changes once; regenerate both peers
  ([#1675]).
- **ridl-diff:** unchanged clause text whose name now means another declaration,
  a signal or a parameter is a breaking `contract_changed`, and so is a breaking
  change of a remote constant or enum that a clause names. A comparison with an
  older snapshot cannot detect all of these; publish a new baseline ([#1675]).
- **ridl-diff:** beside an added or removed member, other changes of the same
  struct, union, enum or enum set are now reported as a breaking
  `constraint_changed`. Review the change, then publish a new baseline if you
  accept it ([#1672]).
- **ridl:** the catalog history keeps only compatible catalogs. It judges every
  encoding, restarts when a strict enum is opened or a nested count is lowered,
  and drops all but the first hash of existing files. Rebuild older consumers
  ([#1669]).
- **ridl:** `ridl baseline` exits 2 on missing remote evidence also when the
  manifest lists no encoding. Follow the recovery procedure in the CLI reference
  ([#1669]).
- **ridl-ir:** a word inside a string constant no longer adds a declaration to
  the catalog hash. Regenerate both peers if the hash changed ([#1636]).
- **ridl-sem:** decoded string literals, applied length limits and negated
  constants change values. `ridl diff` against output of the previous release
  can report them as breaking; publish a new baseline ([#1622], [#1598],
  [#1649]).

#### Generated code

- **ridl-backend-rust:** `Signal::init()` returns the `= value` of the signal,
  not the `Default` of the payload type; so does a consumer face for a missing
  or invalid payload. Check code and tests that expect the old value ([#1627]).
- **ridl-backend-rust:** in a build with several packages, podbuf can now write
  a `@deprecated` field as its init value instead of zero bytes. Readers accept
  both; update byte-exact test data ([#1624]).
- **ridl-backend-flatbuffers:** some type references in `.fbs` files are now
  qualified or spelled differently, so the code that `flatc` generates can use
  other types. Regenerate it and update code that names those types ([#1615],
  [#1632], [#1637], [#1650]).

#### Rust API and runtimes

- **ridl-loopback:** a port from `producer::<I>()` or `consumer_for::<I>()` of a
  node reaches only that side of `I` and its nested instances. Open one port for
  each interface and side, or use `consumer(catalog)` or `Node::attach`
  ([#1679]).
- **ridl-loopback:** when both sides carry interface hashes, a typed request
  with an unknown catalog hash and no grant for the catalog name gets
  `CatalogNotGranted`, not `UnknownCatalog`. Update code that matches on the
  error ([#1679]).
- **ridl-descriptor:** `Interface` has the new fields `hash` and `compatible`.
  Add `..Default::default()` to struct literals, pass two more arguments to
  `Interface::create`, and set both in builder chains ([#1670]).
- **ridl-ir:** `ir::v2::Contract` and `codegen::v1::Clause` have a new field
  `tree`, `codegen::v1::Interface` has `hash` and `compatible`, and
  `NestedTargetMember` has `streams`. Set them in struct literals ([#1595],
  [#1670], [#1675], [#1678]).
- **ridl-sem:** `CheckedPackage` has the new fields `float_constants`,
  `duration_constants` and `enum_constants`, and `ContractVocabulary` has
  `oversized_durations`. Set them in struct literals; `ContractVocabulary` also
  accepts `..Default::default()` ([#1612], [#1649], [#1658], [#1665]).
- **ridl-diff:** `Change` has a new field `pattern_sides`. Set it where you
  build a `Change` ([#1622]).
- **ridl-syntax:** `match_token` is renamed to `matches_token`, and
  `SyntaxKind::MatchKw` to `MatchesKw`. Use the new names ([#1680]).

[0.27.0]: https://github.com/driftsys/ridl/compare/v0.26.0...v0.27.0
[b0a072d]: https://github.com/driftsys/ridl/commit/b0a072d
[#1681]: https://github.com/driftsys/ridl/issues/1681
[d333deb]: https://github.com/driftsys/ridl/commit/d333deb
[#1680]: https://github.com/driftsys/ridl/issues/1680
[61d82b8]: https://github.com/driftsys/ridl/commit/61d82b8
[#1678]: https://github.com/driftsys/ridl/issues/1678
[#704]: https://github.com/driftsys/ridl/issues/704
[c649d94]: https://github.com/driftsys/ridl/commit/c649d94
[#1679]: https://github.com/driftsys/ridl/issues/1679
[#1537]: https://github.com/driftsys/ridl/issues/1537
[01ed16d]: https://github.com/driftsys/ridl/commit/01ed16d
[#1677]: https://github.com/driftsys/ridl/issues/1677
[2a006fe]: https://github.com/driftsys/ridl/commit/2a006fe
[#1670]: https://github.com/driftsys/ridl/issues/1670
[fbdc25e]: https://github.com/driftsys/ridl/commit/fbdc25e
[#1675]: https://github.com/driftsys/ridl/issues/1675
[f9b51a7]: https://github.com/driftsys/ridl/commit/f9b51a7
[#1672]: https://github.com/driftsys/ridl/issues/1672
[#1671]: https://github.com/driftsys/ridl/issues/1671
[4429e9a]: https://github.com/driftsys/ridl/commit/4429e9a
[#1669]: https://github.com/driftsys/ridl/issues/1669
[7695722]: https://github.com/driftsys/ridl/commit/7695722
[#1668]: https://github.com/driftsys/ridl/issues/1668
[#1667]: https://github.com/driftsys/ridl/issues/1667
[f35c98c]: https://github.com/driftsys/ridl/commit/f35c98c
[#1666]: https://github.com/driftsys/ridl/issues/1666
[#1663]: https://github.com/driftsys/ridl/issues/1663
[641b934]: https://github.com/driftsys/ridl/commit/641b934
[#1665]: https://github.com/driftsys/ridl/issues/1665
[#1661]: https://github.com/driftsys/ridl/issues/1661
[af05bfd]: https://github.com/driftsys/ridl/commit/af05bfd
[#1664]: https://github.com/driftsys/ridl/issues/1664
[#1662]: https://github.com/driftsys/ridl/issues/1662
[73c5bb5]: https://github.com/driftsys/ridl/commit/73c5bb5
[#1660]: https://github.com/driftsys/ridl/issues/1660
[#1654]: https://github.com/driftsys/ridl/issues/1654
[19b4d69]: https://github.com/driftsys/ridl/commit/19b4d69
[#1659]: https://github.com/driftsys/ridl/issues/1659
[#1606]: https://github.com/driftsys/ridl/issues/1606
[9ece365]: https://github.com/driftsys/ridl/commit/9ece365
[#1658]: https://github.com/driftsys/ridl/issues/1658
[#1614]: https://github.com/driftsys/ridl/issues/1614
[1bd729d]: https://github.com/driftsys/ridl/commit/1bd729d
[#1657]: https://github.com/driftsys/ridl/issues/1657
[#1578]: https://github.com/driftsys/ridl/issues/1578
[afd0a7e]: https://github.com/driftsys/ridl/commit/afd0a7e
[#1656]: https://github.com/driftsys/ridl/issues/1656
[9796999]: https://github.com/driftsys/ridl/commit/9796999
[#1652]: https://github.com/driftsys/ridl/issues/1652
[0e5de1f]: https://github.com/driftsys/ridl/commit/0e5de1f
[#1651]: https://github.com/driftsys/ridl/issues/1651
[6c5171a]: https://github.com/driftsys/ridl/commit/6c5171a
[#1650]: https://github.com/driftsys/ridl/issues/1650
[7e1d1c1]: https://github.com/driftsys/ridl/commit/7e1d1c1
[#1649]: https://github.com/driftsys/ridl/issues/1649
[70c45a1]: https://github.com/driftsys/ridl/commit/70c45a1
[#1640]: https://github.com/driftsys/ridl/issues/1640
[29dfe30]: https://github.com/driftsys/ridl/commit/29dfe30
[#1639]: https://github.com/driftsys/ridl/issues/1639
[0e71109]: https://github.com/driftsys/ridl/commit/0e71109
[#1638]: https://github.com/driftsys/ridl/issues/1638
[094e9b1]: https://github.com/driftsys/ridl/commit/094e9b1
[#1637]: https://github.com/driftsys/ridl/issues/1637
[8185ccc]: https://github.com/driftsys/ridl/commit/8185ccc
[#1636]: https://github.com/driftsys/ridl/issues/1636
[1c19977]: https://github.com/driftsys/ridl/commit/1c19977
[#1635]: https://github.com/driftsys/ridl/issues/1635
[cb57a10]: https://github.com/driftsys/ridl/commit/cb57a10
[#1634]: https://github.com/driftsys/ridl/issues/1634
[6f9d4f2]: https://github.com/driftsys/ridl/commit/6f9d4f2
[#1633]: https://github.com/driftsys/ridl/issues/1633
[9a3d92c]: https://github.com/driftsys/ridl/commit/9a3d92c
[#1632]: https://github.com/driftsys/ridl/issues/1632
[632da6f]: https://github.com/driftsys/ridl/commit/632da6f
[#1631]: https://github.com/driftsys/ridl/issues/1631
[02b0cba]: https://github.com/driftsys/ridl/commit/02b0cba
[#1627]: https://github.com/driftsys/ridl/issues/1627
[e904f19]: https://github.com/driftsys/ridl/commit/e904f19
[#1626]: https://github.com/driftsys/ridl/issues/1626
[8005728]: https://github.com/driftsys/ridl/commit/8005728
[#1624]: https://github.com/driftsys/ridl/issues/1624
[7c6e0fb]: https://github.com/driftsys/ridl/commit/7c6e0fb
[#1623]: https://github.com/driftsys/ridl/issues/1623
[364b0bd]: https://github.com/driftsys/ridl/commit/364b0bd
[#1622]: https://github.com/driftsys/ridl/issues/1622
[cc3d8bb]: https://github.com/driftsys/ridl/commit/cc3d8bb
[#1616]: https://github.com/driftsys/ridl/issues/1616
[eca419a]: https://github.com/driftsys/ridl/commit/eca419a
[#1615]: https://github.com/driftsys/ridl/issues/1615
[72db5fe]: https://github.com/driftsys/ridl/commit/72db5fe
[#1613]: https://github.com/driftsys/ridl/issues/1613
[58b8001]: https://github.com/driftsys/ridl/commit/58b8001
[#1612]: https://github.com/driftsys/ridl/issues/1612
[7a6e8d1]: https://github.com/driftsys/ridl/commit/7a6e8d1
[#1609]: https://github.com/driftsys/ridl/issues/1609
[418ca57]: https://github.com/driftsys/ridl/commit/418ca57
[#1599]: https://github.com/driftsys/ridl/issues/1599
[6fec81c]: https://github.com/driftsys/ridl/commit/6fec81c
[#1598]: https://github.com/driftsys/ridl/issues/1598
[5697373]: https://github.com/driftsys/ridl/commit/5697373
[#1597]: https://github.com/driftsys/ridl/issues/1597
[fdba3d5]: https://github.com/driftsys/ridl/commit/fdba3d5
[#1596]: https://github.com/driftsys/ridl/issues/1596
[d9a0463]: https://github.com/driftsys/ridl/commit/d9a0463
[#1595]: https://github.com/driftsys/ridl/issues/1595
[d8a9f3e]: https://github.com/driftsys/ridl/commit/d8a9f3e
[#1590]: https://github.com/driftsys/ridl/issues/1590
[428c110]: https://github.com/driftsys/ridl/commit/428c110
[#1589]: https://github.com/driftsys/ridl/issues/1589
[e420cbf]: https://github.com/driftsys/ridl/commit/e420cbf
[#1587]: https://github.com/driftsys/ridl/issues/1587
[dbde9b1]: https://github.com/driftsys/ridl/commit/dbde9b1
[#1586]: https://github.com/driftsys/ridl/issues/1586
[36f1fd1]: https://github.com/driftsys/ridl/commit/36f1fd1
[#1585]: https://github.com/driftsys/ridl/issues/1585
[6bd249e]: https://github.com/driftsys/ridl/commit/6bd249e
[#1683]: https://github.com/driftsys/ridl/issues/1683
[4fd4832]: https://github.com/driftsys/ridl/commit/4fd4832
[#1584]: https://github.com/driftsys/ridl/issues/1584
[6443707]: https://github.com/driftsys/ridl/commit/6443707
[#1574]: https://github.com/driftsys/ridl/issues/1574

## [0.26.0] (2026-12-24)

### Refactoring

- **ridl-backend-rust:** compute the typed interfaces of a build once ([#1513])
  ([d49c85a])

### Bug Fixes

- **ridl-diff:** report no break for a derived struct layout change ([#1573])
  ([ec6037f])
- **ridl-sem:** refuse the error modifier on an enumset ([#1572]) ([640651f])
- **ridl-diff:** compare used remote declarations by the local rules ([#1571])
  ([338a2c2])
- **ridl-diff:** report remote changes under a rename and a changed kind
  ([#1570]) ([fe790a1])
- **ridl-ir:** refuse names that protoc reads as one, and qualify the TypeScript
  globals ([#1569]) ([f5f81c6])
- **ridl-diff:** report a remote open enum that becomes strict ([#1568])
  ([db7a59f])
- **ridl-syntax:** accept a byte order mark at the start of a source file
  ([#1567]) ([dc4f741])
- **ridl-loopback:** stamp an unpublished signal with the creation time
  ([#1566]) ([4fdb389]), closes [#1507]
- **ridl-lsp:** print map types in typl syntax, convert drive-letter URIs, and
  correct false doc statements ([#1563]) ([3154aa4]), refs [#135], [#693],
  [#135], [#172], [#602], [#682], [#690], [#805], [#854], [#1297], [#1352]
- **ridl-backend-rust:** refuse proto3 name collisions in the codec ([#1564])
  ([0e49ad3]), closes [#997]
- **ridl-backend-ts:** generate the table and client class of an inline service
  ([#1562]) ([90eee0e]), closes [#1486], refs [#1486], [#1486], [#1486]
- **ridl-sem:** report silent imports and reserved duplicates, drop a false
  remote error ([#1561]) ([02d2666]), refs [#172], closes [#946], refs [#172],
  [#946], [#172], [#946]
- **ridl-syntax:** report lexical errors and reserved member names by code
  ([#1560]) ([af8d780])
- **ridl-diff:** report every strict enum append as breaking ([#1559])
  ([5312240])
- **ridl-backend-ts:** read the table capture in every generated client function
  ([#1551]) ([6e28546]), closes [#1539]
- **ridlc-gen-rust:** refuse a nested member of another package ([#1549])
  ([1e13a4a]), closes [#1545]
- **repo:** move pin-project-lite off the yanked 0.2.17 and 0.2.18 ([#1536])
  ([0d9c989])

### Features

- **ridl-sem:** accept a requires line on an offered interface ([#1558])
  ([2bd5fa1])
- **ridlc:** accept streams of a nested interface for the TypeScript output
  ([#1556]) ([3139bce]), closes [#1552]
- **ridl-backend-rust:** generate streams and uploads of nested interface
  members ([#1555]) ([a4537a6]), refs [#1516], [#1516]
- **ridl-backend-ts:** generate a nested interface of another package ([#1553])
  ([ae7ce9f]), refs [#1540]
- **ridl-rt-timed:** set timing for one member of a nested interface instance
  ([#1548]) ([b45cd07]), refs [#1538], [#1538], [#1538], [#1538]
- **ridl-backend-ts:** generate nested interface members in the TypeScript
  output ([#1542]) ([c88df02]), closes [#1522], refs [#1512]
- **ridlc:** send nested interface members to codegen plugins that declare them
  ([#1544]) ([24c4aef]), refs [#1526]
- **ridl-descriptor:** list nested interface instances in the deployment
  descriptor ([#1543]) ([8009f41]), refs [#1527]
- **ridl-rt-timed:** time the members of nested instances ([#1541]) ([b847c3d])
- **ridl-rt:** add a consumer tolerance to the staleness bound of a signal
  ([#1533]) ([440963e])
- **ridlc:** accept nested interface members for proto, flatbuffers and podbuf
  ([#1535]) ([3bbadfa])
- **ridl-rt:** give each nested interface instance its own commit ([#1534])
  ([65a04cf]), refs [#1518]
- **ridl-rt-timed:** set the producer margin of one member ([#1532]) ([4148d16])
- **ridl:** generate the Rust face of nested interface members, stage 1
  ([#1517]) ([41f5e7c])

### Documentation

- **repo:** garden the timed producer design into a record of ridl-rt-timed
  ([#1547]) ([9fe2a89])
- **adr:** drop the Baseline column of ADR-0029's gate table ([#1531])
  ([ae2b57b]), closes [#1521]
- **repo:** garden docs/wip, archive four landed files ([#1530]) ([db07f76]),
  refs [#1512]

### Performance

- **ridl-backend-rust:** hold a stream buffer only while the stream runs
  ([#1557]) ([3b39254])

### BREAKING CHANGES

Language and compiler

- **ridl-sem:** `error enumset` is refused with TYPL-212. Declare the enumset
  without `error`, or use an `error` enum, struct or union ([#1572]).
- **ridl-sem:** two cases that drew nothing are now warnings: an unused import
  of a declaration that is missing or internal (TYPL-007), and a second
  `reserved` entry for one name or value in an interface or a service
  (TYPL-211). A workspace that sets `unused-import` or `duplicate-reserved` to
  `deny` can fail where it passed ([#1561]).
- **ridl-ir, ridl-backend-rust:** `--emit proto`, and a Rust build whose
  encodings name `proto3`, refuse names that protoc reads as one: two fields
  such as `x1` and `x_1`, a type named like the entry message of a map field,
  and two enum values that differ only in case or underscores. The Rust build
  also refuses the collisions that `--emit proto` already refused. Rename one of
  the two ([#1564], [#1569]).
- **ridl-backend-ts:** a service with an inline body gets a table and a client
  class. A source can now be refused where it passed, for example when a member
  of the inline body is named `bind`, like a method of the client class, or when
  the TypeScript output cannot generate a nested member of it (RIDL-168)
  ([#1562]).

`ridl diff`

- These changes now exit 1 and end the compatible catalog history of the unit:
  an append to an enum or enum set in the same change that makes it `open`, and
  an append to a strict remote one that is also reordered ([#1559]); a remote
  open enum that becomes strict ([#1568]); a remote change under a renamed
  interface, and a remote type that changes kind ([#1570]); any change of a used
  remote type that is breaking for a local type ([#1571]).
- An interface that is retired and declared again under the same name can now
  exit 0 ([#1570]).
- A struct whose only difference is its derived layout flag draws no line when
  every type it holds is found on both sides, so a comparison that exited 1 can
  exit 0 ([#1573]).

Runtimes

- **ridl-rt, ridl-loopback, ridl-transport-ws:** a signal becomes `Stale` later
  than before, by `max(0.10 * max, 10 ms)`. Set `Tolerance::EXACT` to keep the
  earlier bound ([#1533]).
- **ridl-rt:** a component can require an interface that it offers, and RSDL-308
  is retired. A runtime must accept a second attachment of one instance to one
  catalog, and must not withhold from a participant what it sends itself
  ([#1558]).
- **ridl-loopback:** the clock given to `Loopback::with_clock` is read when the
  loopback is created ([#1566]).

Generated code and libraries

- **ridl-backend-rust:** when a nested interface has a stream or an upload, the
  server calls the provider's accessor for every instance on each poll. Keep
  accessors fast and free of side effects ([#1555]).
- **ridl-backend-rust:** each start of a stream or an upload makes one heap
  allocation and can need stack space of about the size of its buffer. An idle
  one costs one pointer ([#1557]).
- **ridl-backend-ts:** an entry of an `InterfaceTable` can be a nested member.
  Check `kind` before you read `.iface` or `.limit` ([#1542]).
- **ridl-backend-ts:** `generate_codec_with` has a new required parameter
  ([#1553]).
- **ridl-descriptor:** `Interface` and `deployment::DeployedInterface` have a
  new field `nested_in` ([#1517], [#1543]).
- **ridl-backend-rust:** `AttachInputs` takes `typed` in place of `packages` and
  `encodings`, and `unattachable_components` takes a `TypedInterfaces`
  ([#1513]).

[0.26.0]: https://github.com/driftsys/ridl/compare/v0.25.0...v0.26.0
[d49c85a]: https://github.com/driftsys/ridl/commit/d49c85a
[#1513]: https://github.com/driftsys/ridl/issues/1513
[ec6037f]: https://github.com/driftsys/ridl/commit/ec6037f
[#1573]: https://github.com/driftsys/ridl/issues/1573
[640651f]: https://github.com/driftsys/ridl/commit/640651f
[#1572]: https://github.com/driftsys/ridl/issues/1572
[338a2c2]: https://github.com/driftsys/ridl/commit/338a2c2
[#1571]: https://github.com/driftsys/ridl/issues/1571
[fe790a1]: https://github.com/driftsys/ridl/commit/fe790a1
[#1570]: https://github.com/driftsys/ridl/issues/1570
[f5f81c6]: https://github.com/driftsys/ridl/commit/f5f81c6
[#1569]: https://github.com/driftsys/ridl/issues/1569
[db7a59f]: https://github.com/driftsys/ridl/commit/db7a59f
[#1568]: https://github.com/driftsys/ridl/issues/1568
[dc4f741]: https://github.com/driftsys/ridl/commit/dc4f741
[#1567]: https://github.com/driftsys/ridl/issues/1567
[4fdb389]: https://github.com/driftsys/ridl/commit/4fdb389
[#1566]: https://github.com/driftsys/ridl/issues/1566
[#1507]: https://github.com/driftsys/ridl/issues/1507
[3154aa4]: https://github.com/driftsys/ridl/commit/3154aa4
[#1563]: https://github.com/driftsys/ridl/issues/1563
[#135]: https://github.com/driftsys/ridl/issues/135
[#693]: https://github.com/driftsys/ridl/issues/693
[#172]: https://github.com/driftsys/ridl/issues/172
[#602]: https://github.com/driftsys/ridl/issues/602
[#682]: https://github.com/driftsys/ridl/issues/682
[#690]: https://github.com/driftsys/ridl/issues/690
[#805]: https://github.com/driftsys/ridl/issues/805
[#854]: https://github.com/driftsys/ridl/issues/854
[#1297]: https://github.com/driftsys/ridl/issues/1297
[#1352]: https://github.com/driftsys/ridl/issues/1352
[0e49ad3]: https://github.com/driftsys/ridl/commit/0e49ad3
[#1564]: https://github.com/driftsys/ridl/issues/1564
[#997]: https://github.com/driftsys/ridl/issues/997
[90eee0e]: https://github.com/driftsys/ridl/commit/90eee0e
[#1562]: https://github.com/driftsys/ridl/issues/1562
[#1486]: https://github.com/driftsys/ridl/issues/1486
[02d2666]: https://github.com/driftsys/ridl/commit/02d2666
[#1561]: https://github.com/driftsys/ridl/issues/1561
[#946]: https://github.com/driftsys/ridl/issues/946
[af8d780]: https://github.com/driftsys/ridl/commit/af8d780
[#1560]: https://github.com/driftsys/ridl/issues/1560
[5312240]: https://github.com/driftsys/ridl/commit/5312240
[#1559]: https://github.com/driftsys/ridl/issues/1559
[6e28546]: https://github.com/driftsys/ridl/commit/6e28546
[#1551]: https://github.com/driftsys/ridl/issues/1551
[#1539]: https://github.com/driftsys/ridl/issues/1539
[1e13a4a]: https://github.com/driftsys/ridl/commit/1e13a4a
[#1549]: https://github.com/driftsys/ridl/issues/1549
[#1545]: https://github.com/driftsys/ridl/issues/1545
[0d9c989]: https://github.com/driftsys/ridl/commit/0d9c989
[#1536]: https://github.com/driftsys/ridl/issues/1536
[2bd5fa1]: https://github.com/driftsys/ridl/commit/2bd5fa1
[#1558]: https://github.com/driftsys/ridl/issues/1558
[3139bce]: https://github.com/driftsys/ridl/commit/3139bce
[#1556]: https://github.com/driftsys/ridl/issues/1556
[#1552]: https://github.com/driftsys/ridl/issues/1552
[a4537a6]: https://github.com/driftsys/ridl/commit/a4537a6
[#1555]: https://github.com/driftsys/ridl/issues/1555
[#1516]: https://github.com/driftsys/ridl/issues/1516
[ae7ce9f]: https://github.com/driftsys/ridl/commit/ae7ce9f
[#1553]: https://github.com/driftsys/ridl/issues/1553
[#1540]: https://github.com/driftsys/ridl/issues/1540
[b45cd07]: https://github.com/driftsys/ridl/commit/b45cd07
[#1548]: https://github.com/driftsys/ridl/issues/1548
[#1538]: https://github.com/driftsys/ridl/issues/1538
[c88df02]: https://github.com/driftsys/ridl/commit/c88df02
[#1542]: https://github.com/driftsys/ridl/issues/1542
[#1522]: https://github.com/driftsys/ridl/issues/1522
[#1512]: https://github.com/driftsys/ridl/issues/1512
[24c4aef]: https://github.com/driftsys/ridl/commit/24c4aef
[#1544]: https://github.com/driftsys/ridl/issues/1544
[#1526]: https://github.com/driftsys/ridl/issues/1526
[8009f41]: https://github.com/driftsys/ridl/commit/8009f41
[#1543]: https://github.com/driftsys/ridl/issues/1543
[#1527]: https://github.com/driftsys/ridl/issues/1527
[b847c3d]: https://github.com/driftsys/ridl/commit/b847c3d
[#1541]: https://github.com/driftsys/ridl/issues/1541
[440963e]: https://github.com/driftsys/ridl/commit/440963e
[#1533]: https://github.com/driftsys/ridl/issues/1533
[3bbadfa]: https://github.com/driftsys/ridl/commit/3bbadfa
[#1535]: https://github.com/driftsys/ridl/issues/1535
[65a04cf]: https://github.com/driftsys/ridl/commit/65a04cf
[#1534]: https://github.com/driftsys/ridl/issues/1534
[#1518]: https://github.com/driftsys/ridl/issues/1518
[4148d16]: https://github.com/driftsys/ridl/commit/4148d16
[#1532]: https://github.com/driftsys/ridl/issues/1532
[41f5e7c]: https://github.com/driftsys/ridl/commit/41f5e7c
[#1517]: https://github.com/driftsys/ridl/issues/1517
[9fe2a89]: https://github.com/driftsys/ridl/commit/9fe2a89
[#1547]: https://github.com/driftsys/ridl/issues/1547
[ae2b57b]: https://github.com/driftsys/ridl/commit/ae2b57b
[#1531]: https://github.com/driftsys/ridl/issues/1531
[#1521]: https://github.com/driftsys/ridl/issues/1521
[db07f76]: https://github.com/driftsys/ridl/commit/db07f76
[#1530]: https://github.com/driftsys/ridl/issues/1530
[3b39254]: https://github.com/driftsys/ridl/commit/3b39254
[#1557]: https://github.com/driftsys/ridl/issues/1557

## [0.25.0] (2026-12-10)

### Features

- **ridl:** nested interface members, the language surface ([#1483])
  ([9ab01d9]), refs [#1084], [#1084]

### Bug Fixes

- **ridl-backend-rust:** a sent call resolves only to the port's outcome
  ([#1515]) ([a53b431]), closes [#1514]

### BREAKING CHANGES

- **ridl-backend-rust, ridl-rt:** a generated call future no longer ends a sent
  call when the call's bound passes. It hands the deadline to the port through
  `Caller::expire_at` and resolves only to the outcome the port returns. A port
  that does not settle an expired call must implement `expire_at`, and a type
  that forwards `Caller` must forward it. Over `ridl-loopback` nothing changes
  ([#1515]).
- **ridl:** `interfaces.lock` may hold instance keys; a toolchain older than
  0.25.0 reports RIDL-410 on an indexed key and RIDL-409 on a named-form key
  ([#1483]).

[0.25.0]: https://github.com/driftsys/ridl/compare/v0.24.0...v0.25.0
[9ab01d9]: https://github.com/driftsys/ridl/commit/9ab01d9
[#1483]: https://github.com/driftsys/ridl/issues/1483
[#1084]: https://github.com/driftsys/ridl/issues/1084
[a53b431]: https://github.com/driftsys/ridl/commit/a53b431
[#1515]: https://github.com/driftsys/ridl/issues/1515
[#1514]: https://github.com/driftsys/ridl/issues/1514

## [0.24.0] (2026-11-30)

### Bug Fixes

- **ridl-rt-timed:** leave the cause of a timed bind error to its source
  ([#1510]) ([f7ff952])
- **ridl-loopback:** round fractional Node timing bounds, and pin the timing
  paths left untested ([#1502]) ([d1ccc2d]), refs [#1501], [#1501], [#1501],
  closes [#1501], refs [#1501], [#1501]

### Features

- **ridl-rt-timed:** bind a provider face over a timed port ([#1509])
  ([539e3b0])
- **ridl-loopback:** drop an event occurrence past its time to live ([#1508])
  ([b381c02])
- **ridl-rt:** stamp a queued event with its raise time, and give the loopback a
  clock source ([#1505]) ([0e89568]), refs [#1500], [#1500]
- **ridl-rt:** bind the faces of a component through a port source ([#1503])
  ([1caccfb])
- **ridl-loopback:** read member timings from the deployment descriptor on a
  Node ([#1499]) ([b7216f7])
- **ridl-backend-rust:** emit an attach table per component ([#1495])
  ([0a4d896])
- **ridl-rt-timed:** stream signal values, events and staleness to a consumer
  ([#1498]) ([116da91]), refs [#1489]
- **ridl-loopback:** fill freshness on read, with a 2 × period bound for strict
  signals ([#1497]) ([d6fff04]), refs [#1489], [#1489], [#1496], [#1489],
  [#1489]
- **ridl-backend-rust:** emit descriptors and a face for a service's inline
  shape ([#1487]) ([6b90506]), closes [#1485]
- **ridl-rt-timed:** apply the producer-side timing of signals and events
  ([#1484]) ([34be271])

### Documentation

- **docs:** fix stale status markers in the roadmap ([#1482]) ([713f5be])
- **docs:** state that the TypeScript provider applies no timing ([#1490])
  ([#1494]) ([df0299f])

### BREAKING CHANGES

- for an inline service `S`, the package must not declare
an item named `S<Member>` for a member of `S` (compared in CamelCase),
and no named interface of the package may have the snake_case spelling of
`S`. For example, `service HvacCabin { signal temperature … }` beside
`type HvacCabinTemperature` is now refused at `ridl build`, with both
sources named. `generate_face_with` of ridl-backend-rust now refuses an
inline service whose face it cannot carry, where it skipped it before.

[0.24.0]: https://github.com/driftsys/ridl/compare/v0.23.0...v0.24.0
[f7ff952]: https://github.com/driftsys/ridl/commit/f7ff952
[#1510]: https://github.com/driftsys/ridl/issues/1510
[d1ccc2d]: https://github.com/driftsys/ridl/commit/d1ccc2d
[#1502]: https://github.com/driftsys/ridl/issues/1502
[#1501]: https://github.com/driftsys/ridl/issues/1501
[539e3b0]: https://github.com/driftsys/ridl/commit/539e3b0
[#1509]: https://github.com/driftsys/ridl/issues/1509
[b381c02]: https://github.com/driftsys/ridl/commit/b381c02
[#1508]: https://github.com/driftsys/ridl/issues/1508
[0e89568]: https://github.com/driftsys/ridl/commit/0e89568
[#1505]: https://github.com/driftsys/ridl/issues/1505
[#1500]: https://github.com/driftsys/ridl/issues/1500
[1caccfb]: https://github.com/driftsys/ridl/commit/1caccfb
[#1503]: https://github.com/driftsys/ridl/issues/1503
[b7216f7]: https://github.com/driftsys/ridl/commit/b7216f7
[#1499]: https://github.com/driftsys/ridl/issues/1499
[0a4d896]: https://github.com/driftsys/ridl/commit/0a4d896
[#1495]: https://github.com/driftsys/ridl/issues/1495
[116da91]: https://github.com/driftsys/ridl/commit/116da91
[#1498]: https://github.com/driftsys/ridl/issues/1498
[#1489]: https://github.com/driftsys/ridl/issues/1489
[d6fff04]: https://github.com/driftsys/ridl/commit/d6fff04
[#1497]: https://github.com/driftsys/ridl/issues/1497
[#1496]: https://github.com/driftsys/ridl/issues/1496
[6b90506]: https://github.com/driftsys/ridl/commit/6b90506
[#1487]: https://github.com/driftsys/ridl/issues/1487
[#1485]: https://github.com/driftsys/ridl/issues/1485
[34be271]: https://github.com/driftsys/ridl/commit/34be271
[#1484]: https://github.com/driftsys/ridl/issues/1484
[713f5be]: https://github.com/driftsys/ridl/commit/713f5be
[#1482]: https://github.com/driftsys/ridl/issues/1482
[df0299f]: https://github.com/driftsys/ridl/commit/df0299f
[#1490]: https://github.com/driftsys/ridl/issues/1490
[#1494]: https://github.com/driftsys/ridl/issues/1494

## [0.23.0] (2026-11-25)

### Refactoring

- **ridl-diff:** carry the old ordinal and tombstone flag on Change ([#1473])
  ([7e6e96b]), closes [#542], refs [#797], [#1341]

### Documentation

- **ridl:** share the context hint and state the legacy snapshot rule once
  ([#1474]) ([f618443]), refs [#342], closes [#1341], refs [#342]

### Features

- hand off refused commands to the pinned release and sign release archives
  ([#1481]) ([cfa96eb]), refs [#1477], [#1477], [#1477], [#1477]
- pin the ridl release per workspace and install it with ridl toolchain
  ([#1479]) ([376e80c]), refs [#1476], [#1476], [#1476], [#1476], [#1476],
  [#1476], [#1476], [#1476], [#1476], [#1476], [#1476], [#1476], [#1476],
  [#1476], [#1476], [#1476], [#1476], [#1476]

### BREAKING CHANGES

- A workspace whose root `ridl.toml` pins an incompatible release with
  `ridl-version` now fails every command with exit 2. A workspace without the
  key is unchanged ([#1479]).
- `ridl --version`, `ridlc --version` and the LSP and MCP
  `serverInfo.version` now print the plain release (`0.23.0`), without the
  `editor-v` prefix ([#1479]).
- `ridl-core`: the `load_workspace*` functions take the running release as a
  new parameter ([#1479]).

[0.23.0]: https://github.com/driftsys/ridl/compare/v0.22.0...v0.23.0
[7e6e96b]: https://github.com/driftsys/ridl/commit/7e6e96b
[#1473]: https://github.com/driftsys/ridl/issues/1473
[#542]: https://github.com/driftsys/ridl/issues/542
[#797]: https://github.com/driftsys/ridl/issues/797
[#1341]: https://github.com/driftsys/ridl/issues/1341
[f618443]: https://github.com/driftsys/ridl/commit/f618443
[#1474]: https://github.com/driftsys/ridl/issues/1474
[#342]: https://github.com/driftsys/ridl/issues/342
[cfa96eb]: https://github.com/driftsys/ridl/commit/cfa96eb
[#1481]: https://github.com/driftsys/ridl/issues/1481
[#1477]: https://github.com/driftsys/ridl/issues/1477
[376e80c]: https://github.com/driftsys/ridl/commit/376e80c
[#1479]: https://github.com/driftsys/ridl/issues/1479
[#1476]: https://github.com/driftsys/ridl/issues/1476

## [0.22.0] (2026-11-22)

### Bug Fixes

- **ridl:** report an unreadable path instead of treating it as absent ([#1472])
  ([da2c0c3]), refs [#1320]
- **ridl:** ignore a failed write to stderr so exit codes survive a closed pipe
  ([#1471]) ([8448fb8]), refs [#697], [#697]
- **xtask:** record a host that fails before an agent turn as a setup error
  ([#1469]) ([8d71d4b]), closes [#1468]
- **skills:** rename the authoring skill rules file to RULES.md ([#1465])
  ([4b2dba9])
- **xtask:** put the eval ridl first on an agent's PATH ([#1462]) ([5eac37c])
- **ci:** make story-id-check catch a bare epic name ([#1459]) ([7cefb7b])
- **xtask:** check the ridl binary before an eval runs ([#1458]) ([21843d6])
- **ridl-backend-ts:** emit a constant typed by a scalar of another package
  ([#1456]) ([6909ab5]), closes [#1438]
- **xtask:** spread the judge-check sample across tasks ([#1452]) ([58154bd])
- **skills:** split the reorder rule so each rule cites what enforces it
  ([#1450]) ([1c164b3])
- **ts-transport-ws:** start the e2e browser once more when it writes no port
  ([#1446]) ([340b25d])
- **ridl-backend-rust:** emit a constant typed by a scalar of another package
  ([#1437]) ([d1686e2])
- **ridl-ir:** name the missing-package cause of a cross-package clause refusal
  ([#1430]) ([a53bd55]), refs [#1414]
- **ridl-sem:** drop the TYPL-226 cascade after a parse error, add match tests
  ([#1435]) ([b8644a0]), closes [#1433]
- **ridl-backend-rust:** translate a clause on a foreign scalar parameter
  ([#1432]) ([7c12d38])
- **ridl-ir:** judge a cross-package member when attributing a missing
  FlatBuffers bound ([#1434]) ([a4ca340]), closes [#1383]
- **ridl-sem:** report a match clause that cannot apply as TYPL-226 ([#1429])
  ([65bd855]), closes [#1418]

### Documentation

- **docs:** replace the skill eval record with a re-run on ridl 0.21.0 ([#1467])
  ([7f1832f]), closes [#1460]
- **docs:** correct statements that no longer match the code ([#1464])
  ([5a98ee7]), refs [#1294], [#526], [#354], [#730], [#602]
- **docs:** mark the skill eval record numbers as provisional ([#1461])
  ([3c02e11]), refs [#1460], [#1460], [#1460]
- **roadmap:** close Epic 8 ([#1455]) ([097db91])
- **roadmap:** state the skill eval record in Epic 8 ([#1454]) ([93d8f7b])
- **docs:** commit the skill eval release record of 2026-11-22 ([#1453])
  ([d8f4403])
- **roadmap:** state E8.2 and E8.3 as closed as not planned and cite [#963] for
  the skill ([#1449]) ([28a96ed])
- **docs:** record the closed authoring skill issues in the backlog ([#1448])
  ([c21b77f])
- **docs:** archive the ridl-authoring skill outline and repoint its citations
  ([#1444]) ([00fce28])
- **docs:** accept ADR-0005 and ADR-0035 ([#1441]) ([7654da9])
- **ridl-ir:** state the foreign declaration level in the model proto bound
  ([#1436]) ([97cf742]), refs [#1417]
- **docs:** state the codegen request depth for a declaration of another package
  ([#1431]) ([3209c94]), closes [#1417]

### Features

- **xtask:** judge Codex eval runs on the Copilot CLI ([#1447]) ([36790a0])

### BREAKING CHANGES

- a build that passed with a withheld codec and a note now
fails when a member from another package of the build has no finite
FlatBuffers bound, with the same error the single-package case gives.
- `ridl check` now exits 2 when the auto-discovered `.ridl/baseline` directory
  cannot be read; it was skipped before. Other commands that probe a path now
  report a path they cannot read instead of treating it as absent ([#1472]).

[0.22.0]: https://github.com/driftsys/ridl/compare/v0.21.0...v0.22.0
[da2c0c3]: https://github.com/driftsys/ridl/commit/da2c0c3
[#1472]: https://github.com/driftsys/ridl/issues/1472
[#1320]: https://github.com/driftsys/ridl/issues/1320
[8448fb8]: https://github.com/driftsys/ridl/commit/8448fb8
[#1471]: https://github.com/driftsys/ridl/issues/1471
[#697]: https://github.com/driftsys/ridl/issues/697
[8d71d4b]: https://github.com/driftsys/ridl/commit/8d71d4b
[#1469]: https://github.com/driftsys/ridl/issues/1469
[#1468]: https://github.com/driftsys/ridl/issues/1468
[4b2dba9]: https://github.com/driftsys/ridl/commit/4b2dba9
[#1465]: https://github.com/driftsys/ridl/issues/1465
[5eac37c]: https://github.com/driftsys/ridl/commit/5eac37c
[#1462]: https://github.com/driftsys/ridl/issues/1462
[7cefb7b]: https://github.com/driftsys/ridl/commit/7cefb7b
[#1459]: https://github.com/driftsys/ridl/issues/1459
[21843d6]: https://github.com/driftsys/ridl/commit/21843d6
[#1458]: https://github.com/driftsys/ridl/issues/1458
[6909ab5]: https://github.com/driftsys/ridl/commit/6909ab5
[#1456]: https://github.com/driftsys/ridl/issues/1456
[#1438]: https://github.com/driftsys/ridl/issues/1438
[58154bd]: https://github.com/driftsys/ridl/commit/58154bd
[#1452]: https://github.com/driftsys/ridl/issues/1452
[1c164b3]: https://github.com/driftsys/ridl/commit/1c164b3
[#1450]: https://github.com/driftsys/ridl/issues/1450
[340b25d]: https://github.com/driftsys/ridl/commit/340b25d
[#1446]: https://github.com/driftsys/ridl/issues/1446
[d1686e2]: https://github.com/driftsys/ridl/commit/d1686e2
[#1437]: https://github.com/driftsys/ridl/issues/1437
[a53bd55]: https://github.com/driftsys/ridl/commit/a53bd55
[#1430]: https://github.com/driftsys/ridl/issues/1430
[#1414]: https://github.com/driftsys/ridl/issues/1414
[b8644a0]: https://github.com/driftsys/ridl/commit/b8644a0
[#1435]: https://github.com/driftsys/ridl/issues/1435
[#1433]: https://github.com/driftsys/ridl/issues/1433
[7c12d38]: https://github.com/driftsys/ridl/commit/7c12d38
[#1432]: https://github.com/driftsys/ridl/issues/1432
[a4ca340]: https://github.com/driftsys/ridl/commit/a4ca340
[#1434]: https://github.com/driftsys/ridl/issues/1434
[#1383]: https://github.com/driftsys/ridl/issues/1383
[65bd855]: https://github.com/driftsys/ridl/commit/65bd855
[#1429]: https://github.com/driftsys/ridl/issues/1429
[#1418]: https://github.com/driftsys/ridl/issues/1418
[7f1832f]: https://github.com/driftsys/ridl/commit/7f1832f
[#1467]: https://github.com/driftsys/ridl/issues/1467
[#1460]: https://github.com/driftsys/ridl/issues/1460
[5a98ee7]: https://github.com/driftsys/ridl/commit/5a98ee7
[#1464]: https://github.com/driftsys/ridl/issues/1464
[#1294]: https://github.com/driftsys/ridl/issues/1294
[#526]: https://github.com/driftsys/ridl/issues/526
[#354]: https://github.com/driftsys/ridl/issues/354
[#730]: https://github.com/driftsys/ridl/issues/730
[#602]: https://github.com/driftsys/ridl/issues/602
[3c02e11]: https://github.com/driftsys/ridl/commit/3c02e11
[#1461]: https://github.com/driftsys/ridl/issues/1461
[097db91]: https://github.com/driftsys/ridl/commit/097db91
[#1455]: https://github.com/driftsys/ridl/issues/1455
[93d8f7b]: https://github.com/driftsys/ridl/commit/93d8f7b
[#1454]: https://github.com/driftsys/ridl/issues/1454
[d8f4403]: https://github.com/driftsys/ridl/commit/d8f4403
[#1453]: https://github.com/driftsys/ridl/issues/1453
[28a96ed]: https://github.com/driftsys/ridl/commit/28a96ed
[#963]: https://github.com/driftsys/ridl/issues/963
[#1449]: https://github.com/driftsys/ridl/issues/1449
[c21b77f]: https://github.com/driftsys/ridl/commit/c21b77f
[#1448]: https://github.com/driftsys/ridl/issues/1448
[00fce28]: https://github.com/driftsys/ridl/commit/00fce28
[#1444]: https://github.com/driftsys/ridl/issues/1444
[7654da9]: https://github.com/driftsys/ridl/commit/7654da9
[#1441]: https://github.com/driftsys/ridl/issues/1441
[97cf742]: https://github.com/driftsys/ridl/commit/97cf742
[#1436]: https://github.com/driftsys/ridl/issues/1436
[#1417]: https://github.com/driftsys/ridl/issues/1417
[3209c94]: https://github.com/driftsys/ridl/commit/3209c94
[#1431]: https://github.com/driftsys/ridl/issues/1431
[36790a0]: https://github.com/driftsys/ridl/commit/36790a0
[#1447]: https://github.com/driftsys/ridl/issues/1447

## [0.21.0] (2026-11-20)

### Bug Fixes

- **repo:** update the fuzz lockfile in release-sync ([#1427]) ([30390a1])

### Features

- **typl:** accept a match pattern only when it is an I-Regexp ([#1422])
  ([c85407c]), refs [#597], [#597], [#597], [#597], [#597], [#597], [#597],
  [#597], [#597], [#597], [#597], [#597], [#597], [#597], [#597], [#597],
  [#597], [#597], [#597], [#597], [#597], [#597], [#597], [#597], [#597],
  [#597], [#597]
- **typl:** several match clauses and the IR clause list for I-Regexp patterns
  ([#1419]) ([692bd79]), refs [#597], [#597], [#597], [#597], [#597], [#597],
  [#597], [#597], [#597], [#597], [#597], [#597], [#597], [#597], [#597], [#597]
- **ridl-ir:** carry the proto3 projection in the codegen model ([#1420])
  ([fca5d5a]), refs [#1413], [#1413], [#1413], [#1413], [#1413], [#1413],
  [#1413], [#1413], [#1413], [#1413], [#1413], [#1413]
- **ridl-sem:** name a service with one CamelCase identifier ([#1405])
  ([ac64fc2]), refs [#1390], [#1390], [#1390], [#1390], [#1390], [#1390],
  [#1390], [#1390], [#1390], [#1390], [#1390], [#1390], [#1390], [#1390],
  [#1390], [#1390], [#1390], [#1390], [#1390], [#1390], [#1390], [#1390],
  [#1390], [#1390], [#1390], [#1390]

### Refactoring

- **ridl-backend-rust:** read the proto3 layout from the codegen model ([#1423])
  ([cc24753]), refs [#1413], [#1413], [#1413], [#1413], [#1413], [#1413],
  [#1413], [#1413]

### Documentation

- **docs:** fix the post-merge findings on the authoring skill records ([#1426])
  ([017eacb])
- **docs:** garden the ridl-authoring skill design and plan ([#1424])
  ([e4a79f2]), refs [#1401], [#1401]
- **docs:** correct the wip ledger entry of the authoring skill ([#1421])
  ([d77174b])
- **docs:** record the decision and the findings on three open items of the
  codegen model ([#1415]) ([0190f06])
- **docs:** design match patterns as I-Regexp and archive approach A ([#1412])
  ([67796a2]), refs [#597], [#597], [#597], [#597], [#597], [#597]
- **ridl-backend-ts:** remove the stale links to a missing interact module
  ([#1408]) ([0b20482])
- **docs:** state the scope of the Rust snapshots against a build ([#1409])
  ([e012019]), closes [#1384]
- **docs:** move the concept note to technotes and update the wip ledger
  ([#1402]) ([1340a9b])
- **docs:** archive the rsdl rewrite cluster and repoint its citations ([#1404])
  ([026bf94])
- **docs:** garden the ridl fmt layout note into a design record ([#1403])
  ([486be98])

### BREAKING CHANGES

- a match pattern with no anchor now accepts only a
value that the pattern matches from its first character to its last.
A pattern that used a dot no longer accepts a carriage return in that
position in the Rust output.
- a match pattern must be an I-Regexp. The anchors ^ and
$, the escapes \d \w \s \b, \p{..}, lookaround, backreferences, flags
and POSIX classes are refused with TYPL-106. A pattern matches the
whole value: write `.*ABC.*` for a value that contains ABC. In
ridl.std, TimeOfDay and Version accept any suffix that holds no line
break.
- `service veh.body.doors : I` is refused (RIDL-142). Declare
`service Doors : I` in package `veh.body`; its global name is
`veh.body.Doors` and a member is `veh.body.Doors.member`. Rewrite each rsdl
`offers` line, each lone service in a system, distribution or machine body,
each `requires` line naming an inline-shape service and each doc link to the
new name (bare, imported or qualified). Then, for each inline shape, run
`ridl lock <unit directory> --rename service:<old name>=service:<package>.<Name>`,
once per unit; and for each lone service listed in a system, run
`ridl lock <workspace root> --rename <old name>=<package>.<Name>`. `ridl diff`
against a baseline published before the migration reports every renamed
service as removed and added, which is breaking; publish a new baseline with
`ridl baseline` after migrating.

[0.21.0]: https://github.com/driftsys/ridl/compare/v0.20.0...v0.21.0
[30390a1]: https://github.com/driftsys/ridl/commit/30390a1
[#1427]: https://github.com/driftsys/ridl/issues/1427
[c85407c]: https://github.com/driftsys/ridl/commit/c85407c
[#1422]: https://github.com/driftsys/ridl/issues/1422
[#597]: https://github.com/driftsys/ridl/issues/597
[692bd79]: https://github.com/driftsys/ridl/commit/692bd79
[#1419]: https://github.com/driftsys/ridl/issues/1419
[fca5d5a]: https://github.com/driftsys/ridl/commit/fca5d5a
[#1420]: https://github.com/driftsys/ridl/issues/1420
[#1413]: https://github.com/driftsys/ridl/issues/1413
[ac64fc2]: https://github.com/driftsys/ridl/commit/ac64fc2
[#1405]: https://github.com/driftsys/ridl/issues/1405
[#1390]: https://github.com/driftsys/ridl/issues/1390
[cc24753]: https://github.com/driftsys/ridl/commit/cc24753
[#1423]: https://github.com/driftsys/ridl/issues/1423
[017eacb]: https://github.com/driftsys/ridl/commit/017eacb
[#1426]: https://github.com/driftsys/ridl/issues/1426
[e4a79f2]: https://github.com/driftsys/ridl/commit/e4a79f2
[#1424]: https://github.com/driftsys/ridl/issues/1424
[#1401]: https://github.com/driftsys/ridl/issues/1401
[d77174b]: https://github.com/driftsys/ridl/commit/d77174b
[#1421]: https://github.com/driftsys/ridl/issues/1421
[0190f06]: https://github.com/driftsys/ridl/commit/0190f06
[#1415]: https://github.com/driftsys/ridl/issues/1415
[67796a2]: https://github.com/driftsys/ridl/commit/67796a2
[#1412]: https://github.com/driftsys/ridl/issues/1412
[0b20482]: https://github.com/driftsys/ridl/commit/0b20482
[#1408]: https://github.com/driftsys/ridl/issues/1408
[e012019]: https://github.com/driftsys/ridl/commit/e012019
[#1409]: https://github.com/driftsys/ridl/issues/1409
[#1384]: https://github.com/driftsys/ridl/issues/1384
[1340a9b]: https://github.com/driftsys/ridl/commit/1340a9b
[#1402]: https://github.com/driftsys/ridl/issues/1402
[026bf94]: https://github.com/driftsys/ridl/commit/026bf94
[#1404]: https://github.com/driftsys/ridl/issues/1404
[486be98]: https://github.com/driftsys/ridl/commit/486be98
[#1403]: https://github.com/driftsys/ridl/issues/1403

## [0.20.0] (2026-11-15)

### Documentation

- **adr:** propose ADR-0033, several systems in one workspace ([#1398])
  ([82551c5])
- **roadmap:** record E6.21, several systems in one workspace ([#1396])
  ([9404033])
- **docs:** say that ridl diff does not list a changed deployment file key
  ([#1395]) ([83674e5])

### Features

- **rsdl:** lowercase deployment descriptor file names and add the file
  attribute ([#1391]) ([b22427f]), closes [#1389]

### Bug Fixes

- **ridl-core:** reject a package name whose first segment is a Windows device
  name ([#1399]) ([23048cf]), closes [#1394]
- **rsdl:** review follow-ups for the deployment file attribute ([#1393])
  ([cee394a])

### BREAKING CHANGES

- `ridl build --emit deployment` writes the deployment descriptor under a
  lowercase name: `<package>.<name>.deployment.binfb` in ASCII lowercase. A
  consumer that reads `com.example.Development.deployment.binfb` now reads
  `com.example.development.deployment.binfb`. The new `file` attribute sets the
  name instead: `deployment Development [ file = "view-dev" ] for ViewSystem`
  writes `view-dev.deployment.binfb`. The old name is not written as well,
  because on macOS and Windows it is the same file. Two new errors apply:
  RSDL-710 for an invalid `file` value, and RSDL-711 for two deployments whose
  file names are equal when case is ignored.
- A package name whose first segment is a Windows device name (`con`, `prn`,
  `aux`, `nul`, `com1` to `com9`, `lpt1` to `lpt9`) is now MANI-006, for
  example `con.x` or `nul`. In single-file mode the same check applies to the
  `package` declaration in any letter case (`CON.x`). Rename such a package.

[0.20.0]: https://github.com/driftsys/ridl/compare/v0.19.0...v0.20.0
[82551c5]: https://github.com/driftsys/ridl/commit/82551c5
[#1398]: https://github.com/driftsys/ridl/issues/1398
[9404033]: https://github.com/driftsys/ridl/commit/9404033
[#1396]: https://github.com/driftsys/ridl/issues/1396
[83674e5]: https://github.com/driftsys/ridl/commit/83674e5
[#1395]: https://github.com/driftsys/ridl/issues/1395
[b22427f]: https://github.com/driftsys/ridl/commit/b22427f
[#1391]: https://github.com/driftsys/ridl/issues/1391
[#1389]: https://github.com/driftsys/ridl/issues/1389
[23048cf]: https://github.com/driftsys/ridl/commit/23048cf
[#1399]: https://github.com/driftsys/ridl/issues/1399
[#1394]: https://github.com/driftsys/ridl/issues/1394
[cee394a]: https://github.com/driftsys/ridl/commit/cee394a
[#1393]: https://github.com/driftsys/ridl/issues/1393

## [0.19.0] (2026-11-12)

### Features

- **ts-transport-ws:** cabin demo uses the typed client; records for the client
  face ([#1262]) ([#1375]) ([5394b5a])
- **ridl-backend-ts:** generate stream members as client methods ([#1262])
  ([#1374]) ([21d425a])
- **ridl-backend-ts:** generate signal and event methods on the client ([#1262])
  ([#1372]) ([79a0218])
- **ridl-backend-ts:** generate client classes for commands and queries
  ([#1262]) ([#1369]) ([1668507])
- **ts-transport-ws:** implement the client ports in Session ([#1262]) ([#1367])
  ([ee7abbb])
- **ts-runtime:** add the client ports, CallError and a test fake ([#1262])
  ([#1363]) ([fdda9b1])

### Bug Fixes

- **ridlc:** allow an unused glob re-export of a parent package's module
  ([#1387]) ([cd98f0d])
- **ts-transport-ws:** review fixes for the typed client face ([#1262])
  ([#1377]) ([b1daa56])
- **ridl-transport-ws:** remove a flaky-test assumption, repair stale docs (part
  of [#1235]) ([#1373]) ([2a0a68b]), refs [#1235], [#1235]
- **ridl-sem:** refuse a clause literal outside the finite binary64 range
  ([#1370]) ([98f234e]), closes [#1307]
- **ridl-diff:** cache constraint direction per diff and close the review
  follow-ups of [#1302] ([#1365]) ([8dfb382]), refs [#1308]
- **ridl-backend-rust:** print exact float clause literals as Rust literals
  ([#1358]) ([a6506f6])
- **ridl-descriptor:** return an error for a declaration with no kind ([#1355])
  ([590a614]), closes [#1319]

### Documentation

- **docs:** garden the typed client face design and archive its note ([#1386])
  ([532afa4]), refs [#1262]
- **docs:** garden the lane P design set and archive its working memory
  ([#1380]) ([3f6ccef])
- **docs:** garden the typl value objects design and plan ([#1379]) ([7d37534])
- **docs:** archive the TypeScript wasm codec design ([#1378]) ([5a54695])
- **ridl:** finish the minor findings of the catalog history evidence rule
  ([#1362]) ([262cd32]), refs [#1304], [#1304], [#1304], [#1304], [#1304]
- **ridl:** state the stdout write failure rule and pin the flush ([#1359])
  ([0dd7ea8])
- **docs:** add the design note for the typed TypeScript client face ([#1262])
  ([#1361]) ([127d22e])

### BREAKING CHANGES

- A source that has a contract clause literal outside the finite binary64 range
(a magnitude above the largest finite `f64`) compiled before and now fails with
`RIDL-306`. Change the literal to a finite value. The Rust backend no longer
clamps such a literal: an out-of-range float literal in hand-built IR is a
generate error.
- In generated TypeScript, a stream member is a method of the generated
`<Interface>Client` class. The functions `<Interface>_<member>` and the context
type `StreamSession` are removed, and the methods take the parameters of the
former functions without the session parameter. A name that another member or
the client class declares is now refused, with both sources named. Regenerate
every TypeScript module and update the calling code.
- In the `@driftsys/ridl-runtime` package, `StreamTransport`, `StreamOptions` and
`StreamSession` are removed from the public types. The ports `StreamCaller` and
`CallOptions` replace them. `StreamError` is the same class as `CallError` and
stays only as a deprecated alias. A `ConstraintError` thrown by a decoder is a
contract failure, as it already was for an encoder. `encodeRequest` takes an
optional limit and throws a `corrupt` `CallError` for longer bytes.

[0.19.0]: https://github.com/driftsys/ridl/compare/v0.18.0...v0.19.0
[5394b5a]: https://github.com/driftsys/ridl/commit/5394b5a
[#1262]: https://github.com/driftsys/ridl/issues/1262
[#1375]: https://github.com/driftsys/ridl/issues/1375
[21d425a]: https://github.com/driftsys/ridl/commit/21d425a
[#1374]: https://github.com/driftsys/ridl/issues/1374
[79a0218]: https://github.com/driftsys/ridl/commit/79a0218
[#1372]: https://github.com/driftsys/ridl/issues/1372
[1668507]: https://github.com/driftsys/ridl/commit/1668507
[#1369]: https://github.com/driftsys/ridl/issues/1369
[ee7abbb]: https://github.com/driftsys/ridl/commit/ee7abbb
[#1367]: https://github.com/driftsys/ridl/issues/1367
[fdda9b1]: https://github.com/driftsys/ridl/commit/fdda9b1
[#1363]: https://github.com/driftsys/ridl/issues/1363
[cd98f0d]: https://github.com/driftsys/ridl/commit/cd98f0d
[#1387]: https://github.com/driftsys/ridl/issues/1387
[b1daa56]: https://github.com/driftsys/ridl/commit/b1daa56
[#1377]: https://github.com/driftsys/ridl/issues/1377
[2a0a68b]: https://github.com/driftsys/ridl/commit/2a0a68b
[#1235]: https://github.com/driftsys/ridl/issues/1235
[#1373]: https://github.com/driftsys/ridl/issues/1373
[98f234e]: https://github.com/driftsys/ridl/commit/98f234e
[#1370]: https://github.com/driftsys/ridl/issues/1370
[#1307]: https://github.com/driftsys/ridl/issues/1307
[8dfb382]: https://github.com/driftsys/ridl/commit/8dfb382
[#1302]: https://github.com/driftsys/ridl/issues/1302
[#1365]: https://github.com/driftsys/ridl/issues/1365
[#1308]: https://github.com/driftsys/ridl/issues/1308
[a6506f6]: https://github.com/driftsys/ridl/commit/a6506f6
[#1358]: https://github.com/driftsys/ridl/issues/1358
[590a614]: https://github.com/driftsys/ridl/commit/590a614
[#1355]: https://github.com/driftsys/ridl/issues/1355
[#1319]: https://github.com/driftsys/ridl/issues/1319
[532afa4]: https://github.com/driftsys/ridl/commit/532afa4
[#1386]: https://github.com/driftsys/ridl/issues/1386
[3f6ccef]: https://github.com/driftsys/ridl/commit/3f6ccef
[#1380]: https://github.com/driftsys/ridl/issues/1380
[7d37534]: https://github.com/driftsys/ridl/commit/7d37534
[#1379]: https://github.com/driftsys/ridl/issues/1379
[5a54695]: https://github.com/driftsys/ridl/commit/5a54695
[#1378]: https://github.com/driftsys/ridl/issues/1378
[262cd32]: https://github.com/driftsys/ridl/commit/262cd32
[#1362]: https://github.com/driftsys/ridl/issues/1362
[#1304]: https://github.com/driftsys/ridl/issues/1304
[0dd7ea8]: https://github.com/driftsys/ridl/commit/0dd7ea8
[#1359]: https://github.com/driftsys/ridl/issues/1359
[127d22e]: https://github.com/driftsys/ridl/commit/127d22e
[#1361]: https://github.com/driftsys/ridl/issues/1361

## [0.18.0] (2026-11-11)

### Features

- **ridl-backend-flatbuffers:** emit every enum as a fixed 32-bit int ([#1353])
  ([a583fff]), closes [#1020]
- **ridl-sem:** refuse an enum value outside the int32 range ([#1350])
  ([f7f1f1a])
- **xtask:** add the copilot host to the eval runner and fix the corpus eval
  tasks ([#1344]) ([a9f1f4e])
- **ridl-backend-ts:** reject a lone surrogate in the generated encode ([#1330])
  ([c68773b]), closes [#399]
- **ts-runtime:** reject a lone surrogate in a string scalar constructor
  ([#1322]) ([b6982f2]), refs [#399]
- **ts-transport-ws:** run the cabin web programs through a bounded session with
  checks ([#1306]) ([48e9605])
- **ridl-backend-ts:** decode named scalars unchecked and compare make<Name>
  with verify ([#1309]) ([fe08f0a])
- **ridl-backend-ts:** check the length and pattern in the string and bytes
  constructors ([#1303]) ([dd773ea])
- **ridl-rt:** report caller forgets to stream providers ([#1298]) ([f1007e0]),
  closes [#1170]
- **ridl-backend-ts:** emit signalChecks in the codec module ([#1296])
  ([224976d])
- **ridl-backend-ts:** check the step in the numeric constructors ([#1290])
  ([940cf8e])
- **ts-transport-ws:** check each live signal payload with a registered check
  ([#1286]) ([8a4b064])
- **ridl-backend-ts:** emit checking constructors for numeric named scalars
  ([#1270]) ([adf5f3a]), refs [#923]
- **ridl-transport-ws:** add a bound and an abort signal to connect, subscribe
  and read ([#1272]) ([8e8b98e]), closes [#994]

### Bug Fixes

- **ridl:** correct the RIDL-412 recovery advice and the legacy reset claim
  ([#1348]) ([82ff7e5])
- **ridl-backend-ts:** import the runtime as a namespace so no declaration
  collides ([#1337]) ([5918f6e])
- **ridl:** allow history reset after intentional unit removal ([#1333])
  ([74f683c]), closes [#1324]
- **ridl-backend-ts:** TypeScript lane review fixes ([#1338]) ([e5dd7f4])
- **ridl:** preserve lock files when merging or writing fails ([#1327])
  ([952cb7e]), refs [#1202], [#1202]
- **ridl:** correct baseline refusals for removed units ([#1325]) ([c3d89f3]),
  refs [#797], [#797], [#797], [#797], [#797]
- **ridl:** return exit 2 when stdout writes fail ([#1318]) ([3dccf1a]), refs
  driftsys/ridl#697, driftsys/ridl#697, driftsys/ridl#697, driftsys/ridl#697
- **ridl-backend-proto:** refuse C++ struct accessor collisions ([#1317])
  ([811ec10]), refs driftsys/ridl#1215, driftsys/ridl#1215, driftsys/ridl#1215
- **ridl-descriptor:** reject fixed members without payloads ([#1315])
  ([457a5ff])
- **ridl-core:** report a permission error on a member or entry path ([#1316])
  ([aace863]), refs [#807], [#807]
- **ridl-diff:** list the backend keys of an added or removed system, offers or
  requires line ([#1313]) ([0b9a3d1]), closes [#1000]
- **ridl-transport-ws:** keep the payload limit when insert replaces a member
  ([#1314]) ([6b9c810]), refs [#1101]
- **ridl-diff:** classify widened received constraints as breaking ([#1302])
  ([04ce16b])
- **ridl-backend-rust:** preserve exact float clause comparisons ([#1301])
  ([eac38f7]), closes [#1092]
- **ridl:** require remote evidence for catalog history under flatbuffers and
  proto3 ([#1300]) ([1335344]), closes [#1228]
- **ci:** verify the SHA-256 of the Deno release zip in bootstrap and CI
  ([#1305]) ([9f1a065]), closes [#995]
- **ridl-diff:** report remote strict enum appends ([#1288]) ([96f4c3c])
- **ridl-ir:** translate upload clauses on ordinary parameters ([#1289])
  ([e660964]), closes [#1221]
- **ridl-backend-rust:** refuse podbuf f32 map keys that narrow to one value
  ([#1285]) ([9e21899]), refs [#1280], [#1280], [#1280], [#1280]

### Documentation

- **repo:** record that the ridl-authoring skill stays minimal ([#1343])
  ([d8fa1a6])
- **ridl:** align the CLI reference and ADR-0010 with the exit-2 and
  unreadable-path behaviour ([#1345]) ([6f92664]), closes [#1326], [#1340], refs
  [#1320], [#1328], [#1329]
- **repo:** archive the K3 lane driver ([#1342]) ([3261a55])
- **docs:** garden the TypeScript checking constructor design ([#1311])
  ([fc8065b])
- **repo:** archive the K2 lane driver and name both forget methods ([#1310])
  ([9d10499])
- **ts-transport-ws:** document the signal check and archive its design note
  ([#1299]) ([2872b5b])
- **roadmap:** schedule the stream forget signal for the next release ([#1279])
  ([f4ab0df])

### BREAKING CHANGES

- The FlatBuffers backend emits every enum as `int`, a fixed 32-bit width.
Earlier versions emitted `long`. The bytes of a table field that holds an enum
change from 8 bytes to 4 bytes, and the generated `.fbs` file, Rust code and
TypeScript code change. TypeScript wrappers pass an enum as a number instead of
a `bigint`. Regenerate all generated code and upgrade every peer that reads or
writes these bytes together.
- A package that declares an enum value below -2147483648 or above 2147483647
no longer compiles; the compiler reports the new error `TYPL-225`. Change the
value to fit in int32. An `enumset` is unchanged: its width still comes from its
highest flag, up to 64 bits.
- the proto backend now refuses packages with these
struct field pairs that earlier versions accepted.
- Generated float contract predicates now enforce exact
rational literal bounds. Inexact literal equality and bounds requiring
infinity are refused, so an affected interface has no generated face or
descriptors and carries a refusal note instead.
- Generated TypeScript modules import the `@driftsys/ridl-runtime` package, and
it must be the package of the same release as the generator that wrote the
module. Regenerate every TypeScript module and update the package together.
- The generated `encode<Name>` function of a TypeScript module throws
`ConstraintError` with the rule `utf8` for a string that holds a lone
surrogate. Earlier versions wrote U+FFFD in its place.
- Generated TypeScript modules add the checking constructors `make<Name>`,
which throw `ConstraintError`. A constructor `make<Name>Unchecked` exists only
for a named scalar that has a check, and the decoder uses the unchecked form.
An internal named scalar gets no constructors.
- In the `ridl-transport-ws` TypeScript package, `read` of a publish that the
provider refused, or that is over the payload limit, resolves with an invalid
result instead of rejecting with `corrupt`. The field `Sample.lastGood` is
required.

[0.18.0]: https://github.com/driftsys/ridl/compare/v0.17.0...v0.18.0
[a583fff]: https://github.com/driftsys/ridl/commit/a583fff
[#1353]: https://github.com/driftsys/ridl/issues/1353
[#1020]: https://github.com/driftsys/ridl/issues/1020
[f7f1f1a]: https://github.com/driftsys/ridl/commit/f7f1f1a
[#1350]: https://github.com/driftsys/ridl/issues/1350
[82ff7e5]: https://github.com/driftsys/ridl/commit/82ff7e5
[#1348]: https://github.com/driftsys/ridl/issues/1348
[a9f1f4e]: https://github.com/driftsys/ridl/commit/a9f1f4e
[#1344]: https://github.com/driftsys/ridl/issues/1344
[c68773b]: https://github.com/driftsys/ridl/commit/c68773b
[#1330]: https://github.com/driftsys/ridl/issues/1330
[#399]: https://github.com/driftsys/ridl/issues/399
[b6982f2]: https://github.com/driftsys/ridl/commit/b6982f2
[#1322]: https://github.com/driftsys/ridl/issues/1322
[48e9605]: https://github.com/driftsys/ridl/commit/48e9605
[#1306]: https://github.com/driftsys/ridl/issues/1306
[fe08f0a]: https://github.com/driftsys/ridl/commit/fe08f0a
[#1309]: https://github.com/driftsys/ridl/issues/1309
[dd773ea]: https://github.com/driftsys/ridl/commit/dd773ea
[#1303]: https://github.com/driftsys/ridl/issues/1303
[f1007e0]: https://github.com/driftsys/ridl/commit/f1007e0
[#1298]: https://github.com/driftsys/ridl/issues/1298
[#1170]: https://github.com/driftsys/ridl/issues/1170
[224976d]: https://github.com/driftsys/ridl/commit/224976d
[#1296]: https://github.com/driftsys/ridl/issues/1296
[940cf8e]: https://github.com/driftsys/ridl/commit/940cf8e
[#1290]: https://github.com/driftsys/ridl/issues/1290
[8a4b064]: https://github.com/driftsys/ridl/commit/8a4b064
[#1286]: https://github.com/driftsys/ridl/issues/1286
[adf5f3a]: https://github.com/driftsys/ridl/commit/adf5f3a
[#1270]: https://github.com/driftsys/ridl/issues/1270
[#923]: https://github.com/driftsys/ridl/issues/923
[8e8b98e]: https://github.com/driftsys/ridl/commit/8e8b98e
[#1272]: https://github.com/driftsys/ridl/issues/1272
[#994]: https://github.com/driftsys/ridl/issues/994
[5918f6e]: https://github.com/driftsys/ridl/commit/5918f6e
[#1337]: https://github.com/driftsys/ridl/issues/1337
[74f683c]: https://github.com/driftsys/ridl/commit/74f683c
[#1333]: https://github.com/driftsys/ridl/issues/1333
[#1324]: https://github.com/driftsys/ridl/issues/1324
[e5dd7f4]: https://github.com/driftsys/ridl/commit/e5dd7f4
[#1338]: https://github.com/driftsys/ridl/issues/1338
[952cb7e]: https://github.com/driftsys/ridl/commit/952cb7e
[#1327]: https://github.com/driftsys/ridl/issues/1327
[#1202]: https://github.com/driftsys/ridl/issues/1202
[c3d89f3]: https://github.com/driftsys/ridl/commit/c3d89f3
[#1325]: https://github.com/driftsys/ridl/issues/1325
[#797]: https://github.com/driftsys/ridl/issues/797
[3dccf1a]: https://github.com/driftsys/ridl/commit/3dccf1a
[#1318]: https://github.com/driftsys/ridl/issues/1318
[811ec10]: https://github.com/driftsys/ridl/commit/811ec10
[#1317]: https://github.com/driftsys/ridl/issues/1317
[457a5ff]: https://github.com/driftsys/ridl/commit/457a5ff
[#1315]: https://github.com/driftsys/ridl/issues/1315
[aace863]: https://github.com/driftsys/ridl/commit/aace863
[#1316]: https://github.com/driftsys/ridl/issues/1316
[#807]: https://github.com/driftsys/ridl/issues/807
[0b9a3d1]: https://github.com/driftsys/ridl/commit/0b9a3d1
[#1313]: https://github.com/driftsys/ridl/issues/1313
[#1000]: https://github.com/driftsys/ridl/issues/1000
[6b9c810]: https://github.com/driftsys/ridl/commit/6b9c810
[#1314]: https://github.com/driftsys/ridl/issues/1314
[#1101]: https://github.com/driftsys/ridl/issues/1101
[04ce16b]: https://github.com/driftsys/ridl/commit/04ce16b
[#1302]: https://github.com/driftsys/ridl/issues/1302
[eac38f7]: https://github.com/driftsys/ridl/commit/eac38f7
[#1301]: https://github.com/driftsys/ridl/issues/1301
[#1092]: https://github.com/driftsys/ridl/issues/1092
[1335344]: https://github.com/driftsys/ridl/commit/1335344
[#1300]: https://github.com/driftsys/ridl/issues/1300
[#1228]: https://github.com/driftsys/ridl/issues/1228
[9f1a065]: https://github.com/driftsys/ridl/commit/9f1a065
[#1305]: https://github.com/driftsys/ridl/issues/1305
[#995]: https://github.com/driftsys/ridl/issues/995
[96f4c3c]: https://github.com/driftsys/ridl/commit/96f4c3c
[#1288]: https://github.com/driftsys/ridl/issues/1288
[e660964]: https://github.com/driftsys/ridl/commit/e660964
[#1289]: https://github.com/driftsys/ridl/issues/1289
[#1221]: https://github.com/driftsys/ridl/issues/1221
[9e21899]: https://github.com/driftsys/ridl/commit/9e21899
[#1285]: https://github.com/driftsys/ridl/issues/1285
[#1280]: https://github.com/driftsys/ridl/issues/1280
[d8fa1a6]: https://github.com/driftsys/ridl/commit/d8fa1a6
[#1343]: https://github.com/driftsys/ridl/issues/1343
[6f92664]: https://github.com/driftsys/ridl/commit/6f92664
[#1345]: https://github.com/driftsys/ridl/issues/1345
[#1326]: https://github.com/driftsys/ridl/issues/1326
[#1340]: https://github.com/driftsys/ridl/issues/1340
[#1320]: https://github.com/driftsys/ridl/issues/1320
[#1328]: https://github.com/driftsys/ridl/issues/1328
[#1329]: https://github.com/driftsys/ridl/issues/1329
[3261a55]: https://github.com/driftsys/ridl/commit/3261a55
[#1342]: https://github.com/driftsys/ridl/issues/1342
[fc8065b]: https://github.com/driftsys/ridl/commit/fc8065b
[#1311]: https://github.com/driftsys/ridl/issues/1311
[9d10499]: https://github.com/driftsys/ridl/commit/9d10499
[#1310]: https://github.com/driftsys/ridl/issues/1310
[2872b5b]: https://github.com/driftsys/ridl/commit/2872b5b
[#1299]: https://github.com/driftsys/ridl/issues/1299
[f4ab0df]: https://github.com/driftsys/ridl/commit/f4ab0df
[#1279]: https://github.com/driftsys/ridl/issues/1279

## [0.17.0] (2026-11-09)

### Features

- **ridlc:** let a limits entry raise a member of any kind up to 65280 bytes
  ([#1268]) ([7a1d130])
- **ridl-backend-ts:** export the instance constants from __ridl_instances.ts
  ([#1269]) ([a26ad50]), closes [#1197]

### Documentation

- **docs:** record the TypeScript lane decisions and the A2 design note
  ([#1267]) ([955d78d])
- **docs:** measure encode, verify and decode of the three payload encodings
  ([#1117]) ([#1265]) ([ed18506])
- **docs:** add the driver of the TypeScript lane ([#1263]) ([45b665c])

### Performance

- **ridl-rt:** scan and write podbuf strings in one pass ([#1273]) ([866eb1b])

### Bug Fixes

- **repo:** update the encoding bench pins in release-sync ([#1275]) ([8ce6093])
- **ridl-backend-ts:** import flatc's barrel of a single-component package from
  flatc_out ([#1266]) ([c2f8b1b]), fixes [#1252]

[0.17.0]: https://github.com/driftsys/ridl/compare/v0.16.1...v0.17.0
[7a1d130]: https://github.com/driftsys/ridl/commit/7a1d130
[#1268]: https://github.com/driftsys/ridl/issues/1268
[a26ad50]: https://github.com/driftsys/ridl/commit/a26ad50
[#1269]: https://github.com/driftsys/ridl/issues/1269
[#1197]: https://github.com/driftsys/ridl/issues/1197
[955d78d]: https://github.com/driftsys/ridl/commit/955d78d
[#1267]: https://github.com/driftsys/ridl/issues/1267
[ed18506]: https://github.com/driftsys/ridl/commit/ed18506
[#1117]: https://github.com/driftsys/ridl/issues/1117
[#1265]: https://github.com/driftsys/ridl/issues/1265
[45b665c]: https://github.com/driftsys/ridl/commit/45b665c
[#1263]: https://github.com/driftsys/ridl/issues/1263
[866eb1b]: https://github.com/driftsys/ridl/commit/866eb1b
[#1273]: https://github.com/driftsys/ridl/issues/1273
[8ce6093]: https://github.com/driftsys/ridl/commit/8ce6093
[#1275]: https://github.com/driftsys/ridl/issues/1275
[c2f8b1b]: https://github.com/driftsys/ridl/commit/c2f8b1b
[#1266]: https://github.com/driftsys/ridl/issues/1266
[#1252]: https://github.com/driftsys/ridl/issues/1252

## [0.16.1] (2026-11-07)

### Bug Fixes

- **ridl-backend-rust:** settle a refused query reply again as corrupt ([#1261])
  ([aabdb6a]), fixes [#1260], refs [#1260], [#1260], [#1260]

### Performance

- **ridl-rt:** read a podbuf scalar with one range check and inline the loads
  and stores ([#1259]) ([079a899])

[0.16.1]: https://github.com/driftsys/ridl/compare/v0.16.0...v0.16.1
[aabdb6a]: https://github.com/driftsys/ridl/commit/aabdb6a
[#1261]: https://github.com/driftsys/ridl/issues/1261
[#1260]: https://github.com/driftsys/ridl/issues/1260
[079a899]: https://github.com/driftsys/ridl/commit/079a899
[#1259]: https://github.com/driftsys/ridl/issues/1259

## [0.16.0] (2026-11-05)

### Bug Fixes

- **ridl-ir:** rename PodbufForm.descriptor to tail_descriptor ([#1256])
  ([4a6098f]), closes [#1254]

### Features

- **ridl-backend-ts:** generate TypeScript stream functions ([#1253])
  ([17aa33f]), refs [#1247], [#1247], [#1247], [#1247], [#1240], [#1240],
  [#1240], [#1247], [#1247], [#1247], [#1247], [#1247], [#1247], [#1247],
  [#1247], [#1247], [#1247], [#1247], [#1247], [#1247], [#1247], [#1247],
  [#1247], [#1247], [#1247], [#1247], [#1247]

### Documentation

- **ridl-backend-ts:** archive the streams stage 6 plan ([#1255]) ([06220c1]),
  refs [#1247], [#1247]

### BREAKING CHANGES

- the codegen model JSON key changes from descriptor to
tailDescriptor, and the Rust variant changes from
- generated TypeScript rule unions include utf8;
regenerate TypeScript and wasm codecs together. Sorted payload rule codes
assign utf8 7 and variant 8.

[0.16.0]: https://github.com/driftsys/ridl/compare/v0.15.0...v0.16.0
[4a6098f]: https://github.com/driftsys/ridl/commit/4a6098f
[#1256]: https://github.com/driftsys/ridl/issues/1256
[#1254]: https://github.com/driftsys/ridl/issues/1254
[17aa33f]: https://github.com/driftsys/ridl/commit/17aa33f
[#1253]: https://github.com/driftsys/ridl/issues/1253
[#1247]: https://github.com/driftsys/ridl/issues/1247
[#1240]: https://github.com/driftsys/ridl/issues/1240
[06220c1]: https://github.com/driftsys/ridl/commit/06220c1
[#1255]: https://github.com/driftsys/ridl/issues/1255

## [0.15.0] (2026-11-04)

### Refactoring

- **ridl-rt-conformance:** drop the Factory supertrait of IdentityFactory
  ([#1244]) ([4e080e5])

### Documentation

- **docs:** archive the streams stage 5b plan ([#1243]) ([639e694])
- **docs:** name the pull request that built part 4 of the debug socket
  ([#1238]) ([98a78b5])
- **repo:** name the ridl-rt all-features wasm32 check in the wasm-check entry
  ([#1234]) ([4ea10ed]), refs [#526]
- **docs:** archive the streams stage 5a plan ([#1233]) ([cad1eb0])
- **docs:** archive the streams stage 4 plan ([#1199]) ([a8bb865]), refs [#1116]
- **docs:** record frame version 2 blocks and read their vectors in the wire
  freeze check ([#1169]) ([9168765])
- **docs:** archive the streams stage 1-2 plan ([#1165]) ([1e73b92])
- **adr:** accept ADR-0032 with decisions on the six open questions ([#1145])
  ([fe63b6e])
- **adr:** match ADR-0030 and ADR-0032 to the built size rules ([#1136])
  ([968f72a])
- **adr:** remove the superseded proposals from the postponed ceiling note
  ([#1125]) ([c78af6a])
- **ridl-transport-ws:** design WebSocket blocks for a fixed larger than one
  message ([#1131]) ([55cb1e6]), refs [#1129], [#1129]
- **adr:** amend ADR-0030 with one size rule for every kind ([#1130])
  ([f556028])
- **adr:** amend ADR-0024 with inline lint directives ([#1126]) ([3274b79])
- **roadmap:** add E11.22, measuring the three payload encodings ([#1119])
  ([952ebb2])
- **roadmap:** schedule nested interfaces and a machine partition in the next
  breaking release ([#1086]) ([c9bf466])
- **ridl-backend-rust:** design a generated probe for every interface ([#1008])
  ([2f914fb]), refs [#1007]
- **adr:** propose ADR-0032, byte streams ([#1115]) ([58db427])
- **adr:** amend ADR-0030 with a per-kind payload ceiling ([#1109]) ([d600fab])
- **repo:** garden the payload limits lane ([#1106]) ([d21725c])
- **roadmap:** schedule Epic 18 over two breaking releases and add E18.0
  ([#1094]) ([f37c337])
- **roadmap:** add Epic 18, exact numerics ([#1088]) ([7a432a3])

### Features

- **ridl-transport-ws:** send parameter streams over the WebSocket binding
  ([#1241]) ([8d7d1e3])
- **ridl-transport-ws:** inject through the debug gateway over a reversed-role
  subprotocol ([#1232]) ([6bcde57])
- **ridl-backend-rust:** emit the Rust face for every stream form ([#1222])
  ([2feb58f]), refs [#1116], [#1116], [#1116], [#1116], [#1116], [#1116],
  [#1116], [#1116]
- **ridl-transport-ws:** listen to a machine through a debug gateway ([#1227])
  ([70d7e7e])
- **ridl-loopback:** attach instance identities to a loopback node ([#1220])
  ([6446e43])
- **ridl-diff:** report a podbuf break when an imported struct held inline grows
  ([#1201]) ([063e155]), refs 1163

* docs(docs): record approved remote inline
  design decisions, 1163

* docs(docs): plan remote inline compatibility
  implementation, 1163

* feat(ridl-diff): detect remote podbuf inline growth,
  1163

* fix(ridl-diff): restore fixed offsets within nested arrays, 1163

*
  feat(ridlc): retain versioned remote baseline context, 1163

* fix(ridl):
  compare remote inline heads using each side context, 1163

* fix(ridl): bind
  catalog history to historical remote context, 1163

* fix(ridl): preserve
  incomplete baseline recovery evidence

Refuse missing inline context for
  type-only units and defer same-name rollback restores after failed
  retractions., 1163

* feat(ridl): add baseline context repair and history
  reset, 1163

* docs(docs): record remote inline compatibility and recovery,
  1163

* test(xtask): justify remote growth interface fixtures, 1163

*
  test(ridl-transport-ws): drain responses before teardown, 1163

* docs(docs):
  consolidate remote inline baseline design, 1163

* fix(ridl): resolve catalog
  verdicts through remote context, 1163

* fix(ridl-diff): compare remote inline
  types with each side's holders

* docs(docs): describe remote inline growth
  for every declaration kind

* fix(ridl-diff): report why remote inline
  evidence cannot be used

Each context issue now carries a reason (missing,
  cannot be laid out, kind changed), and each side of the comparison uses its
  own set of local
holder packages.

* fix(ridl): say unusable as well as
  missing in the candidate evidence hint

* fix(ridlc): compile source
  workspaces before reading baseline context

* fix(ridl): preserve snapshots
  during baseline replacement

Each fresh file now replaces its old file in one
  rename after the old
bytes are hard-linked into the backup, removals come
  last, and a
transaction marker beside the baseline makes the next ridl
  baseline
refuse an interrupted publication. The system dump is removed
  from
staging before publication, so it no longer reaches the baseline.

*
  fix(ridl): handle baseline transaction marker failures

A refusal names the
  marker when its backup path is unknown, a failed
marker write or a concurrent
  run leaves no empty backup behind, a marker
that cannot be removed after a
  committed publication is a warning, and
an old file is copied into the backup
  when a hard link is refused.

* test(ridlc): assert specific baseline context
  refusals

* test(ridl): pin baseline evidence and repair checks

*
  refactor(ridl): read diff remotes from their verified context

DiffSide no
  longer keeps a copy of the remote packages beside its remote
context, an
  ordinary ridl build no longer captures fingerprints it
discards, and context
  issues are attributed with the existing change path
accessors.

* docs(docs):
  describe per-side remote contexts and the baseline transaction

*
  fix(ridl-diff): limit remote growth checks to surviving consumer uses

*
  test(ridl): preserve recovery markers after rollback failures

* fix(ridl):
  name the side of unusable baseline evidence

The reachability test of the
  catalog history now holds an earlier hash, so it fails when the chain is
  carried.

* docs(docs): clarify podbuf growth and context contracts

*
  fix(ridl-diff): judge an instance number change breaking with per-side
  contexts

ridl diff now goes through diff_workspaces_with_contexts, which
  listed the
system changes but did not apply the rule from main that an
  instance
number change is breaking.

* test(xtask): justify the unresolved
  payload root interface fixture
- **ridl-descriptor:** emit a deployment descriptor per rsdl deployment
  ([#1179]) ([0b01461])
- **ridl-transport-ws:** carry a query's streamed reply over WebSocket (frame
  version 3) ([#1182]) ([fe60eee])
- **ridl-backend-rust:** carry open enums and enum sets in podbuf ([#1178])
  ([42d04b3]), closes 1168.
- **typl:** the contextual keyword open on enum and enumset ([#1174])
  ([82432db]), refs [#1121], [#1121], [#1121], [#1121], [#1121], [#1121],
  [#1121], [#1121], [#1121], [#1121], [#1121], [#1121], [#1121], [#1121],
  [#1121], [#1121], [#1121], [#1121], [#1121], [#1121], [#1121], [#1121],
  [#1121], [#1121], [#1121], [#1121]
- **ridl-backend-rust:** emit the Rust face for a streamed reply of named
  elements ([#1171]) ([c3a449e])
- **ridl-transport-ws:** send a fixed larger than one message in blocks (frame
  version 2) ([#1156]) ([e748a61]), refs [#1129]
- **ridl-transport-ws:** reassemble blocks in the TypeScript client (frame
  version 2) ([#1155]) ([8e4fd01])
- **ridl-rt:** add the stream port and list a member's streams in every
  descriptor ([#1154]) ([ed336b9])
- **ridl-backend-podbuf:** read a boxed podbuf root from the C header ([#1152])
  ([a244bda])
- **ridl-core:** inline lint directives ([#1147]) ([f348240])
- **ridl-rt:** name a member's rate floor and staleness bound ([#1149])
  ([61eb885]), closes [#1123]
- **ridlc:** one size rule for every kind, and the transport owns payload size
  ([#1132]) ([202fc03])
- **ridl-rt:** add podbuf, the in-place payload encoding ([#1097]) ([6c1d62c])
- **ridl-transport-ws:** payload limits in the descriptor and the transport
  ([#1098]) ([bcca636])

### Bug Fixes

- **ridl-transport-ws:** bound the wait for attach in serve and serve_selected
  ([#1248]) ([d5c9fe4])
- **ridl-rt:** keep a signal's last good value when a payload fails its check
  ([#1237]) ([5536249]), refs [#526], [#526]
- **ridl-diff:** report a remote enum set that widens through an import pin
  ([#1230]) ([c98e934]), closes [#1211]
- **ridl-diff:** report an enum-set flag at bit 32 that widens the proto3 field
  ([#1225]) ([df6fdc3]), closes [#1212]
- **ridlc:** refuse to read a baseline whose publication was interrupted
  ([#1223]) ([6ff3d21]), closes [#1207]
- **docs:** name the frame section of the WebSocket binding without an anchor
  link ([bdacb3c])
- **repo:** anchor the mdBook output pattern to the repository root ([9dffb3a]),
  closes [#1164]
- **ridl-backend-podbuf:** keep tuple member names and refuse presence clashes
  ([#1217]) ([c362dde]), closes [#1114]
- **ridl-diff:** report an enum-set flag that widens the FlatBuffers scalar
  ([#1214]) ([e2057aa]), closes [#1120]
- **ridl-sem:** refuse tuple members that collide under snake_case ([#1210])
  ([d0626d1]), fixes [#1113]
- **ridl-transport-ws:** do not count the server's writes against liveness
  ([#1209]) ([3c683ef]), closes [#1160]
- **ridl-descriptor:** refuse a deployment in which two instances share a number
  ([#1206]) ([27e3706]), closes [#1203]
- **ridl-backend-podbuf:** claim the names that stdint.h and stddef.h define
  ([#1200]) ([1aa9917]), closes 1158

* test(ridl-backend-podbuf): cover every
  standard header name

Exercise collision refusal for an independent C17 name
  inventory and generation refusal for reachable type and limit macro families.
  The tests detect reducing the table to the two previously covered names.

*
  test(ridl-backend-podbuf): pin that two unrelated packages do not clash on the
  fixed names
- **ridl-backend-ts:** refuse an undeclared value of a strict enum ([#1177])
  ([2ef8941]), closes [#1173]
- **ridl-transport-ws:** close three leftovers of the block frames ([#1175])
  ([f023f50])
- **ridl-ir:** name a foreign podbuf tuple head by the declaring package and key
  it by a typed path ([#1166]) ([e0d8abb])
- **ridl-diff:** judge a podbuf inline append whose head reaches a remote type
  ([#1161]) ([db21f81])
- **ridl-backend-podbuf:** refuse C names that collide across headers ([#1157])
  ([beb9994])
- **ridl-ir:** find an inline podbuf tuple head by the tuple's identity
  ([#1148]) ([94b5273])
- **ridl-backend-rust:** lint a generated crate that holds every shape the
  backend emits ([#1146]) ([8d758ce]), closes [#1143]
- **ridl-backend-rust:** put each clippy allow on its generated item, and lint
  as edition 2024 ([#1140]) ([e5e3e7e]), refs 1133 (items 3, 4 and 5)., [#1133]
- **ridl:** judge the catalog history for the root manifest's encodings
  ([#1138]) ([e6c8842])
- **ridl-backend-rust:** write generated doc comments with ///, and skip
  generated files in rustfmt ([#1135]) ([3b51d16]), refs 1133 (items 1 and 2).,
  [#1133]
- **ridl-diff:** narrow the podbuf inline-append break, and clear the podbuf
  review debt ([#1127]) ([8b20552])
- **ridl-diff:** report a podbuf width change for an enum set, and close the
  podbuf test gaps ([#1118]) ([0b4d0d4]), closes [#1107], [#1102]
- **repo:** make the release commit build, and push tags only after CI passes
  ([#1104]) ([079aac1])
- **ridl-backend-podbuf:** name tuple members by their typl names ([#1111])
  ([6d9903d]), closes [#1103]
- **ci:** skip a crate that crates.io reports as already uploaded ([1db5c7d])

### BREAKING CHANGES

- serve and serve_selected return `Ended::LivenessTimeout` for a
client that does not send `attach` within `Config::liveness_timeout` (15 s by
default) after the upgrade, whatever ping and pong traffic there is. A client
that attaches as it connects is not affected.

Part of #1235.
- SignalReader has a required method, check_with. Every
runtime must implement it, and a generated crate needs this ridl-rt.
- ridl diff, ridl build and ridl baseline report new
flatbuffers_width_change and proto3_width_change lines for remote enum sets,
and exit 1 or end a catalog history under those encodings where they did not.
- ridl diff --encoding proto3, and the catalog history of
ridl build and ridl baseline in a workspace that builds proto3, now judge
an open enum-set append at bit 32 as breaking. ridl_diff::Category gains
the variant Proto3WidthChange, and the report gains the category word
proto3_width_change.
- `ridl build --emit podbuf` refuses a tuple that has an
optional member `x` and a member `hasX`; it wrote positional members
before. A member whose snake case ends with an underscore keeps it in
its accessors (`low_` gives `<owner>_low__at`, was `<owner>_low_at`), and
a keyword followed by underscores takes one more (`int_` is the C member
`int__`).
- ridl diff --encoding flatbuffers, and the catalog history
of ridl build and ridl baseline in a workspace that builds flatbuffers,
now judge an open enum-set append that widens the integer as breaking.
- a source that declares a tuple with two members equal
under snake_case, such as (minSpeed : Speed, min_speed : Speed), checked
before and is now refused with RIDL-149. Rename one of the two members.
- `deployment::VerifyError` gains the
`DuplicateInstanceNumber` variant; an exhaustive match on it no longer
compiles.
- a workspace that declares a `system` and has a package
whose first name segment is `instances` built with exit 0 before the
`instances` module was added; `ridl build` now refuses it with exit 1.
Rename the package to build such a workspace.
- a TypeScript reader built from the generated codec throws a
RuleError instead of returning a value that a strict enum or a strict enum
set does not declare.
- an append to an enum or an enum set that is not `open` is now
breaking for every encoding, with or without `--encoding podbuf`. Declare the
enum or the enum set `open` to keep the append compatible.
- generated code and every other builder of a `Member`
literal must set `streams`.
- ridl_rt::port::Interest gains the variants Stream and
ClaimStream; a match over Interest must handle them.
- in the codegen plugin protocol, a call with a stream
parameter now has a request (or a request_tuple) made of its non-stream
parameters, so a codegen plugin that does not read Interaction.streams
sees it as a plain call. Such a plugin must skip every member whose
Interaction.streams is not empty. A query that replies with a stream now
reserves its request alone, where its reservation was unsized.
- ridl_descriptor::Member has a new public field,
streams; a struct literal of Member must set it.
- the `diagnostics` surface loses the line of RIDL-150 and
gains `RIDL-157 error`.
- a payload above the default ceiling of its kind, with no
`[limits.interaction]` entry for it, stops compiling.
- `Loopback::provision_fixed` returns `Result<(), WriteError>`,
and every sending port of the loopback refuses a payload above its member's
limit.
- `MAX_MESSAGE_LIMIT` is 16,164 bytes, not 16,292; a
`Config` whose message limit cannot carry a member of the catalog is
refused by `serve` with `Ended::ConfigRefused`; `Note` and `Ended` gain a
variant each; a reply above the member's limit is answered `corrupt`.
- a `reply`, a `publish` or an `occurrence` whose payload is
longer than its member's limit no longer reaches the application. `Sample`
and `Occurrence` gain the optional field `detected`. The cabin web programs
pass their generated tables to `connect`.
- the generated Member struct has a new public field, limit.
- a request whose arguments are longer than its member's limit in the member table is answered corrupt and does not reach the backend.
- the default message limit is 16,292 bytes instead of 1 MiB; with_max_message_bytes refuses a value above 16,292 with LimitOutOfRange, which replaces LimitTooSmall; with_max_retained_bytes refuses a value below 16,292, and RetainedTooSmall has no message_limit field.

[0.15.0]: https://github.com/driftsys/ridl/compare/v0.14.0...v0.15.0
[4e080e5]: https://github.com/driftsys/ridl/commit/4e080e5
[#1244]: https://github.com/driftsys/ridl/issues/1244
[639e694]: https://github.com/driftsys/ridl/commit/639e694
[#1243]: https://github.com/driftsys/ridl/issues/1243
[98a78b5]: https://github.com/driftsys/ridl/commit/98a78b5
[#1238]: https://github.com/driftsys/ridl/issues/1238
[4ea10ed]: https://github.com/driftsys/ridl/commit/4ea10ed
[#1234]: https://github.com/driftsys/ridl/issues/1234
[#526]: https://github.com/driftsys/ridl/issues/526
[cad1eb0]: https://github.com/driftsys/ridl/commit/cad1eb0
[#1233]: https://github.com/driftsys/ridl/issues/1233
[a8bb865]: https://github.com/driftsys/ridl/commit/a8bb865
[#1199]: https://github.com/driftsys/ridl/issues/1199
[#1116]: https://github.com/driftsys/ridl/issues/1116
[9168765]: https://github.com/driftsys/ridl/commit/9168765
[#1169]: https://github.com/driftsys/ridl/issues/1169
[1e73b92]: https://github.com/driftsys/ridl/commit/1e73b92
[#1165]: https://github.com/driftsys/ridl/issues/1165
[fe63b6e]: https://github.com/driftsys/ridl/commit/fe63b6e
[#1145]: https://github.com/driftsys/ridl/issues/1145
[968f72a]: https://github.com/driftsys/ridl/commit/968f72a
[#1136]: https://github.com/driftsys/ridl/issues/1136
[c78af6a]: https://github.com/driftsys/ridl/commit/c78af6a
[#1125]: https://github.com/driftsys/ridl/issues/1125
[55cb1e6]: https://github.com/driftsys/ridl/commit/55cb1e6
[#1131]: https://github.com/driftsys/ridl/issues/1131
[#1129]: https://github.com/driftsys/ridl/issues/1129
[f556028]: https://github.com/driftsys/ridl/commit/f556028
[#1130]: https://github.com/driftsys/ridl/issues/1130
[3274b79]: https://github.com/driftsys/ridl/commit/3274b79
[#1126]: https://github.com/driftsys/ridl/issues/1126
[952ebb2]: https://github.com/driftsys/ridl/commit/952ebb2
[#1119]: https://github.com/driftsys/ridl/issues/1119
[c9bf466]: https://github.com/driftsys/ridl/commit/c9bf466
[#1086]: https://github.com/driftsys/ridl/issues/1086
[2f914fb]: https://github.com/driftsys/ridl/commit/2f914fb
[#1008]: https://github.com/driftsys/ridl/issues/1008
[#1007]: https://github.com/driftsys/ridl/issues/1007
[58db427]: https://github.com/driftsys/ridl/commit/58db427
[#1115]: https://github.com/driftsys/ridl/issues/1115
[d600fab]: https://github.com/driftsys/ridl/commit/d600fab
[#1109]: https://github.com/driftsys/ridl/issues/1109
[d21725c]: https://github.com/driftsys/ridl/commit/d21725c
[#1106]: https://github.com/driftsys/ridl/issues/1106
[f37c337]: https://github.com/driftsys/ridl/commit/f37c337
[#1094]: https://github.com/driftsys/ridl/issues/1094
[7a432a3]: https://github.com/driftsys/ridl/commit/7a432a3
[#1088]: https://github.com/driftsys/ridl/issues/1088
[8d7d1e3]: https://github.com/driftsys/ridl/commit/8d7d1e3
[#1241]: https://github.com/driftsys/ridl/issues/1241
[6bcde57]: https://github.com/driftsys/ridl/commit/6bcde57
[#1232]: https://github.com/driftsys/ridl/issues/1232
[2feb58f]: https://github.com/driftsys/ridl/commit/2feb58f
[#1222]: https://github.com/driftsys/ridl/issues/1222
[70d7e7e]: https://github.com/driftsys/ridl/commit/70d7e7e
[#1227]: https://github.com/driftsys/ridl/issues/1227
[6446e43]: https://github.com/driftsys/ridl/commit/6446e43
[#1220]: https://github.com/driftsys/ridl/issues/1220
[063e155]: https://github.com/driftsys/ridl/commit/063e155
[#1201]: https://github.com/driftsys/ridl/issues/1201
[0b01461]: https://github.com/driftsys/ridl/commit/0b01461
[#1179]: https://github.com/driftsys/ridl/issues/1179
[fe60eee]: https://github.com/driftsys/ridl/commit/fe60eee
[#1182]: https://github.com/driftsys/ridl/issues/1182
[42d04b3]: https://github.com/driftsys/ridl/commit/42d04b3
[#1178]: https://github.com/driftsys/ridl/issues/1178
[82432db]: https://github.com/driftsys/ridl/commit/82432db
[#1174]: https://github.com/driftsys/ridl/issues/1174
[#1121]: https://github.com/driftsys/ridl/issues/1121
[c3a449e]: https://github.com/driftsys/ridl/commit/c3a449e
[#1171]: https://github.com/driftsys/ridl/issues/1171
[e748a61]: https://github.com/driftsys/ridl/commit/e748a61
[#1156]: https://github.com/driftsys/ridl/issues/1156
[8e4fd01]: https://github.com/driftsys/ridl/commit/8e4fd01
[#1155]: https://github.com/driftsys/ridl/issues/1155
[ed336b9]: https://github.com/driftsys/ridl/commit/ed336b9
[#1154]: https://github.com/driftsys/ridl/issues/1154
[a244bda]: https://github.com/driftsys/ridl/commit/a244bda
[#1152]: https://github.com/driftsys/ridl/issues/1152
[f348240]: https://github.com/driftsys/ridl/commit/f348240
[#1147]: https://github.com/driftsys/ridl/issues/1147
[61eb885]: https://github.com/driftsys/ridl/commit/61eb885
[#1149]: https://github.com/driftsys/ridl/issues/1149
[#1123]: https://github.com/driftsys/ridl/issues/1123
[202fc03]: https://github.com/driftsys/ridl/commit/202fc03
[#1132]: https://github.com/driftsys/ridl/issues/1132
[6c1d62c]: https://github.com/driftsys/ridl/commit/6c1d62c
[#1097]: https://github.com/driftsys/ridl/issues/1097
[bcca636]: https://github.com/driftsys/ridl/commit/bcca636
[#1098]: https://github.com/driftsys/ridl/issues/1098
[d5c9fe4]: https://github.com/driftsys/ridl/commit/d5c9fe4
[#1248]: https://github.com/driftsys/ridl/issues/1248
[5536249]: https://github.com/driftsys/ridl/commit/5536249
[#1237]: https://github.com/driftsys/ridl/issues/1237
[c98e934]: https://github.com/driftsys/ridl/commit/c98e934
[#1230]: https://github.com/driftsys/ridl/issues/1230
[#1211]: https://github.com/driftsys/ridl/issues/1211
[df6fdc3]: https://github.com/driftsys/ridl/commit/df6fdc3
[#1225]: https://github.com/driftsys/ridl/issues/1225
[#1212]: https://github.com/driftsys/ridl/issues/1212
[6ff3d21]: https://github.com/driftsys/ridl/commit/6ff3d21
[#1223]: https://github.com/driftsys/ridl/issues/1223
[#1207]: https://github.com/driftsys/ridl/issues/1207
[bdacb3c]: https://github.com/driftsys/ridl/commit/bdacb3c
[9dffb3a]: https://github.com/driftsys/ridl/commit/9dffb3a
[#1164]: https://github.com/driftsys/ridl/issues/1164
[c362dde]: https://github.com/driftsys/ridl/commit/c362dde
[#1217]: https://github.com/driftsys/ridl/issues/1217
[#1114]: https://github.com/driftsys/ridl/issues/1114
[e2057aa]: https://github.com/driftsys/ridl/commit/e2057aa
[#1214]: https://github.com/driftsys/ridl/issues/1214
[#1120]: https://github.com/driftsys/ridl/issues/1120
[d0626d1]: https://github.com/driftsys/ridl/commit/d0626d1
[#1210]: https://github.com/driftsys/ridl/issues/1210
[#1113]: https://github.com/driftsys/ridl/issues/1113
[3c683ef]: https://github.com/driftsys/ridl/commit/3c683ef
[#1209]: https://github.com/driftsys/ridl/issues/1209
[#1160]: https://github.com/driftsys/ridl/issues/1160
[27e3706]: https://github.com/driftsys/ridl/commit/27e3706
[#1206]: https://github.com/driftsys/ridl/issues/1206
[#1203]: https://github.com/driftsys/ridl/issues/1203
[1aa9917]: https://github.com/driftsys/ridl/commit/1aa9917
[#1200]: https://github.com/driftsys/ridl/issues/1200
[2ef8941]: https://github.com/driftsys/ridl/commit/2ef8941
[#1177]: https://github.com/driftsys/ridl/issues/1177
[#1173]: https://github.com/driftsys/ridl/issues/1173
[f023f50]: https://github.com/driftsys/ridl/commit/f023f50
[#1175]: https://github.com/driftsys/ridl/issues/1175
[e0d8abb]: https://github.com/driftsys/ridl/commit/e0d8abb
[#1166]: https://github.com/driftsys/ridl/issues/1166
[db21f81]: https://github.com/driftsys/ridl/commit/db21f81
[#1161]: https://github.com/driftsys/ridl/issues/1161
[beb9994]: https://github.com/driftsys/ridl/commit/beb9994
[#1157]: https://github.com/driftsys/ridl/issues/1157
[94b5273]: https://github.com/driftsys/ridl/commit/94b5273
[#1148]: https://github.com/driftsys/ridl/issues/1148
[8d758ce]: https://github.com/driftsys/ridl/commit/8d758ce
[#1146]: https://github.com/driftsys/ridl/issues/1146
[#1143]: https://github.com/driftsys/ridl/issues/1143
[e5e3e7e]: https://github.com/driftsys/ridl/commit/e5e3e7e
[#1140]: https://github.com/driftsys/ridl/issues/1140
[#1133]: https://github.com/driftsys/ridl/issues/1133
[e6c8842]: https://github.com/driftsys/ridl/commit/e6c8842
[#1138]: https://github.com/driftsys/ridl/issues/1138
[3b51d16]: https://github.com/driftsys/ridl/commit/3b51d16
[#1135]: https://github.com/driftsys/ridl/issues/1135
[8b20552]: https://github.com/driftsys/ridl/commit/8b20552
[#1127]: https://github.com/driftsys/ridl/issues/1127
[0b4d0d4]: https://github.com/driftsys/ridl/commit/0b4d0d4
[#1118]: https://github.com/driftsys/ridl/issues/1118
[#1107]: https://github.com/driftsys/ridl/issues/1107
[#1102]: https://github.com/driftsys/ridl/issues/1102
[079aac1]: https://github.com/driftsys/ridl/commit/079aac1
[#1104]: https://github.com/driftsys/ridl/issues/1104
[6d9903d]: https://github.com/driftsys/ridl/commit/6d9903d
[#1111]: https://github.com/driftsys/ridl/issues/1111
[#1103]: https://github.com/driftsys/ridl/issues/1103
[1db5c7d]: https://github.com/driftsys/ridl/commit/1db5c7d

## [0.14.0] (2026-10-25)

### Refactoring

- **ridl-diff:** share the append rule with the baseline desk check ([#590])
  ([#1081]) ([ebf7b8f])
- **ridl-backend-rust:** record payload owners during the single codec walk
  ([#1046]) ([245ef22]), closes [#1040]

### Documentation

- **ridl-rt:** state that unobserved wakes are the runtime's choice ([#1077])
  ([4cda629]), refs [#526]
- **adr:** amend ADR-0030 with per-interaction payload limits from one source
  ([#1056]) ([d7068fb]), refs [#1045], [#1045], [#1045]
- **ridl-transport-ws:** archive the catalog descriptor design and plan
  ([#1053]) ([6cf9fc3])

### Features

- record declared payload limits in the IR and report limit changes in ridl diff
  ([#1065]) ([d4ac1cc]), refs [#1058]
- **ridlc:** per-interaction payload limits from the [limits] manifest table
  ([#1063]) ([f434b58]), refs [#1057]
- **ridl-rt:** raise the minimum Rust version of the family to 1.88 ([#1048])
  ([016167c]), refs [#1047], [#1047], [#1047], [#1047]
- **ridl-transport-ws:** run the examples with a member table read from the
  descriptor ([#1043]) ([ec8f29e])
- **ridl-transport-ws:** read the member table from a catalog descriptor under a
  feature ([#1042]) ([ee1c273])
- **ridl-transport-ws:** keep a settled response until its bound, under a
  retained-bytes cap ([#1038]) ([cf907c2])
- **ridl-backend-rust:** transcode between payload encodings ([#1035])
  ([980a569])
- **ridl-transport-ws:** accept a compatible earlier hash at attach ([#1037])
  ([8668aaa])
- **ridl-transport-ws:** refuse an unknown interaction through a member table
  ([#1036]) ([563ff0b])

### Bug Fixes

- **repo:** finish the smaller items of [#347] (install dir, private, line
  index, tests) ([#1080]) ([0580e94])
- **ridl-lsp:** exit 1 when the session ends without shutdown ([#347]) ([#1079])
  ([5ffbaa4])
- **repo:** check docs paths with no extension and no trailing slash in
  doc-path-check ([#428]) ([#1078]) ([8524ad4]), closes [#428]
- **repo:** harden the install scripts, make line_col linear, fix prose drift
  ([#347] slice 2) ([#1075]) ([4200a06]), refs [#347], [#347], [#347]
- **xtask:** fail the freeze check when a runtime crate is not a workspace
  package ([#1062]) ([722ad39]), closes [#1005]
- **xtask:** require a freeze baseline to be an ancestor of HEAD ([#1061])
  ([40a9571]), closes [#897]
- **ridl-core:** skip AppleDouble entries when reading a remote unit ([#1060])
  ([ae61ff6]), closes [#940]
- **ridl-backend-rust:** emit no multiplication for a one-byte vector element
  ([#1055]) ([cb44cb6]), closes [#1052]
- **ridl-transport-ws:** follow-ups from the member-table review ([#1054])
  ([de0ba10])
- **ridl-backend-ts:** emit .js suffixes in the generated module imports
  ([#1034]) ([d3adcc8])
- **ci:** guard the editor publish step against an empty token ([#1033])
  ([2821bec]), refs [#980]

### BREAKING CHANGES

- the runtime crates need Rust 1.88 or later.
- the generated crate declares a minimum of Rust 1.88.
- ridl_backend_rust::generate_pipeline takes a transcode: bool parameter after encodings.

[0.14.0]: https://github.com/driftsys/ridl/compare/v0.13.0...v0.14.0
[ebf7b8f]: https://github.com/driftsys/ridl/commit/ebf7b8f
[#590]: https://github.com/driftsys/ridl/issues/590
[#1081]: https://github.com/driftsys/ridl/issues/1081
[245ef22]: https://github.com/driftsys/ridl/commit/245ef22
[#1046]: https://github.com/driftsys/ridl/issues/1046
[#1040]: https://github.com/driftsys/ridl/issues/1040
[4cda629]: https://github.com/driftsys/ridl/commit/4cda629
[#1077]: https://github.com/driftsys/ridl/issues/1077
[#526]: https://github.com/driftsys/ridl/issues/526
[d7068fb]: https://github.com/driftsys/ridl/commit/d7068fb
[#1056]: https://github.com/driftsys/ridl/issues/1056
[#1045]: https://github.com/driftsys/ridl/issues/1045
[6cf9fc3]: https://github.com/driftsys/ridl/commit/6cf9fc3
[#1053]: https://github.com/driftsys/ridl/issues/1053
[d4ac1cc]: https://github.com/driftsys/ridl/commit/d4ac1cc
[#1065]: https://github.com/driftsys/ridl/issues/1065
[#1058]: https://github.com/driftsys/ridl/issues/1058
[f434b58]: https://github.com/driftsys/ridl/commit/f434b58
[#1063]: https://github.com/driftsys/ridl/issues/1063
[#1057]: https://github.com/driftsys/ridl/issues/1057
[016167c]: https://github.com/driftsys/ridl/commit/016167c
[#1048]: https://github.com/driftsys/ridl/issues/1048
[#1047]: https://github.com/driftsys/ridl/issues/1047
[ec8f29e]: https://github.com/driftsys/ridl/commit/ec8f29e
[#1043]: https://github.com/driftsys/ridl/issues/1043
[ee1c273]: https://github.com/driftsys/ridl/commit/ee1c273
[#1042]: https://github.com/driftsys/ridl/issues/1042
[cf907c2]: https://github.com/driftsys/ridl/commit/cf907c2
[#1038]: https://github.com/driftsys/ridl/issues/1038
[980a569]: https://github.com/driftsys/ridl/commit/980a569
[#1035]: https://github.com/driftsys/ridl/issues/1035
[8668aaa]: https://github.com/driftsys/ridl/commit/8668aaa
[#1037]: https://github.com/driftsys/ridl/issues/1037
[563ff0b]: https://github.com/driftsys/ridl/commit/563ff0b
[#1036]: https://github.com/driftsys/ridl/issues/1036
[0580e94]: https://github.com/driftsys/ridl/commit/0580e94
[#347]: https://github.com/driftsys/ridl/issues/347
[#1080]: https://github.com/driftsys/ridl/issues/1080
[5ffbaa4]: https://github.com/driftsys/ridl/commit/5ffbaa4
[#1079]: https://github.com/driftsys/ridl/issues/1079
[8524ad4]: https://github.com/driftsys/ridl/commit/8524ad4
[#428]: https://github.com/driftsys/ridl/issues/428
[#1078]: https://github.com/driftsys/ridl/issues/1078
[4200a06]: https://github.com/driftsys/ridl/commit/4200a06
[#1075]: https://github.com/driftsys/ridl/issues/1075
[722ad39]: https://github.com/driftsys/ridl/commit/722ad39
[#1062]: https://github.com/driftsys/ridl/issues/1062
[#1005]: https://github.com/driftsys/ridl/issues/1005
[40a9571]: https://github.com/driftsys/ridl/commit/40a9571
[#1061]: https://github.com/driftsys/ridl/issues/1061
[#897]: https://github.com/driftsys/ridl/issues/897
[ae61ff6]: https://github.com/driftsys/ridl/commit/ae61ff6
[#1060]: https://github.com/driftsys/ridl/issues/1060
[#940]: https://github.com/driftsys/ridl/issues/940
[cb44cb6]: https://github.com/driftsys/ridl/commit/cb44cb6
[#1055]: https://github.com/driftsys/ridl/issues/1055
[#1052]: https://github.com/driftsys/ridl/issues/1052
[de0ba10]: https://github.com/driftsys/ridl/commit/de0ba10
[#1054]: https://github.com/driftsys/ridl/issues/1054
[d3adcc8]: https://github.com/driftsys/ridl/commit/d3adcc8
[#1034]: https://github.com/driftsys/ridl/issues/1034
[2821bec]: https://github.com/driftsys/ridl/commit/2821bec
[#1033]: https://github.com/driftsys/ridl/issues/1033
[#980]: https://github.com/driftsys/ridl/issues/980

## [0.13.0] (2026-10-23)

### Features

- **ridl-backend-ts:** generate a plain-object codec table for the wasm codec
  ([#1027]) ([671d639])
- **repo:** verify the cabin temperature through the wasm codec in both demos
  ([#1025]) ([98d2761])
- **repo:** run the cabin temperature check in a headless browser ([#1023])
  ([fc338eb])
- **repo:** serve cabin's temperature over WebSocket and decode it in Deno with
  flatc code ([#1021]) ([ef31abd])
- **ridlc:** warn on bounds and payloads above the transfer limits ([#1013])
  ([c55cd60])
- **ridlc:** export a wasm codec from the generated crate ([#1018]) ([3c9cce0])
- **ts-runtime:** load the wasm codec and verify payloads ([#1017]) ([d3e7f1b])
- **xtask:** freeze ridl-transport-ws as a runtime crate ([#1004]) ([aac0d2e]),
  closes [#987]

### Bug Fixes

- **repo:** drop the cabin server's hold at -40 and make the demo's check
  independent of timing ([#1022]) ([85bd01b])
- **xtask:** close the runtime-crates freeze gaps ([#1011]) ([c079e7b])
- **xtask:** freeze union mappings in the wire dump ([#1006]) ([e5e59bd]),
  closes [#917]

### Documentation

- **roadmap:** record the FlatBuffers-first plan for the web session ([#1019])
  ([6f38ef6])
- **roadmap:** design the TypeScript wasm codec and the runtime package
  ([#1016]) ([4955239])
- **adr:** name the TypeScript runtime package in ADR-0020 ([#1014]) ([4c604f3])
- **adr:** propose ADR-0030, transfer and bound limits ([#1012]) ([bfeefa7])

### BREAKING CHANGES

- @driftsys/ridl-runtime loadCodec requires the ridl_type_id export, so a wasm module built by ridl 0.12 or earlier must be rebuilt, and the Codec interface gains a required typeId member.

[0.13.0]: https://github.com/driftsys/ridl/compare/v0.12.0...v0.13.0
[671d639]: https://github.com/driftsys/ridl/commit/671d639
[#1027]: https://github.com/driftsys/ridl/issues/1027
[98d2761]: https://github.com/driftsys/ridl/commit/98d2761
[#1025]: https://github.com/driftsys/ridl/issues/1025
[fc338eb]: https://github.com/driftsys/ridl/commit/fc338eb
[#1023]: https://github.com/driftsys/ridl/issues/1023
[ef31abd]: https://github.com/driftsys/ridl/commit/ef31abd
[#1021]: https://github.com/driftsys/ridl/issues/1021
[c55cd60]: https://github.com/driftsys/ridl/commit/c55cd60
[#1013]: https://github.com/driftsys/ridl/issues/1013
[3c9cce0]: https://github.com/driftsys/ridl/commit/3c9cce0
[#1018]: https://github.com/driftsys/ridl/issues/1018
[d3e7f1b]: https://github.com/driftsys/ridl/commit/d3e7f1b
[#1017]: https://github.com/driftsys/ridl/issues/1017
[aac0d2e]: https://github.com/driftsys/ridl/commit/aac0d2e
[#1004]: https://github.com/driftsys/ridl/issues/1004
[#987]: https://github.com/driftsys/ridl/issues/987
[85bd01b]: https://github.com/driftsys/ridl/commit/85bd01b
[#1022]: https://github.com/driftsys/ridl/issues/1022
[c079e7b]: https://github.com/driftsys/ridl/commit/c079e7b
[#1011]: https://github.com/driftsys/ridl/issues/1011
[e5e59bd]: https://github.com/driftsys/ridl/commit/e5e59bd
[#1006]: https://github.com/driftsys/ridl/issues/1006
[#917]: https://github.com/driftsys/ridl/issues/917
[6f38ef6]: https://github.com/driftsys/ridl/commit/6f38ef6
[#1019]: https://github.com/driftsys/ridl/issues/1019
[4955239]: https://github.com/driftsys/ridl/commit/4955239
[#1016]: https://github.com/driftsys/ridl/issues/1016
[4c604f3]: https://github.com/driftsys/ridl/commit/4c604f3
[#1014]: https://github.com/driftsys/ridl/issues/1014
[bfeefa7]: https://github.com/driftsys/ridl/commit/bfeefa7
[#1012]: https://github.com/driftsys/ridl/issues/1012

## [0.12.0] (2026-10-20)

### Features

- **ridl-backend-rust:** add the proto3 payload codec ([#998]) ([925946f]), refs
  [#264], [#264], [#264], [#264], [#264], [#264]
- **ts-transport-ws:** add the TypeScript WebSocket transport package ([#993])
  ([fd4808c])
- **ridl-transport-ws:** add the WebSocket transport crate ([#990]) ([0c03255]),
  refs [#265], [#265], [#718], [#718], [#265], [#265]

### Bug Fixes

- **ridl-diff:** report distribution membership changes ([#999]) ([fe2f7ad]),
  closes [#974]

### Documentation

- **roadmap:** reopen E12.2 and E12.5, add E12.11 ([#983]) ([f41e8f9])
- **repo:** garden the release 0.11 plan ([#981]) ([3871f5c])

[0.12.0]: https://github.com/driftsys/ridl/compare/v0.11.0...v0.12.0
[925946f]: https://github.com/driftsys/ridl/commit/925946f
[#998]: https://github.com/driftsys/ridl/issues/998
[#264]: https://github.com/driftsys/ridl/issues/264
[fd4808c]: https://github.com/driftsys/ridl/commit/fd4808c
[#993]: https://github.com/driftsys/ridl/issues/993
[0c03255]: https://github.com/driftsys/ridl/commit/0c03255
[#990]: https://github.com/driftsys/ridl/issues/990
[#265]: https://github.com/driftsys/ridl/issues/265
[#718]: https://github.com/driftsys/ridl/issues/718
[fe2f7ad]: https://github.com/driftsys/ridl/commit/fe2f7ad
[#999]: https://github.com/driftsys/ridl/issues/999
[#974]: https://github.com/driftsys/ridl/issues/974
[f41e8f9]: https://github.com/driftsys/ridl/commit/f41e8f9
[#983]: https://github.com/driftsys/ridl/issues/983
[3871f5c]: https://github.com/driftsys/ridl/commit/3871f5c
[#981]: https://github.com/driftsys/ridl/issues/981

## [0.11.0] (2026-10-16)

### Refactoring

- **ridl-core:** share the MANI-013 walk rules with ridl init ([#942])
  ([94c260d]), closes [#850]

### Bug Fixes

- **ridl-backend-rust:** shorten links resolved in the doc module ([#975])
  ([955d537])
- **ridl-diff:** report distribution changes and shifted grids ([#973])
  ([ed6c0e0])
- **rsdl:** reject predicate attributes with placement diagnostics ([#972])
  ([43b92b2])
- **ridl-backend-rust:** validate inline payload lengths before encoding
  ([#971]) ([7c4ae47])
- **ridl-backend-rust:** support Rust 1.83 without std ([#969]) ([5219f8a])
- **ridl-backend-rust:** compose keyword interaction helper names ([#967])
  ([6708086])

### Features

- **skills:** simplify the ridl-authoring skill to the check instructions, a
  first look and the docs ([#963]) ([ec63c0e])
- reserve vendor/ and add ridl vendor ([#950]) ([4edf558])

### Documentation

- **docs:** point README book contents to SUMMARY.md ([#976]) ([6686b43])
- **family:** ratify the family general form ([#966]) ([224b67f])
- **repo:** garden the step 1 lanes plan and its driver prompts ([#965])
  ([640a687])
- **repo:** garden the release 0.10 design and lanes plan ([#960]) ([eb3f05b])
- **repo:** record ridl vendor as landed and drop a dead spec citation ([#959])
  ([5816f7a])
- **repo:** garden the attribute registry and freeze check records ([#958])
  ([ec69d1c])
- **repo:** garden the remote units and ridl vendor design and plan ([#955])
  ([dd63a94])
- **docs:** add the remote units and ridl vendor chapter to the book ([#957])
  ([1bb870d])
- **docs:** add the onboarding chapter from ridl new to a running program
  ([#956]) ([8753c00])
- **repo:** garden the induced call payload design and plan ([#948]) ([c019f74])

[0.11.0]: https://github.com/driftsys/ridl/compare/v0.10.0...v0.11.0
[94c260d]: https://github.com/driftsys/ridl/commit/94c260d
[#942]: https://github.com/driftsys/ridl/issues/942
[#850]: https://github.com/driftsys/ridl/issues/850
[955d537]: https://github.com/driftsys/ridl/commit/955d537
[#975]: https://github.com/driftsys/ridl/issues/975
[ed6c0e0]: https://github.com/driftsys/ridl/commit/ed6c0e0
[#973]: https://github.com/driftsys/ridl/issues/973
[43b92b2]: https://github.com/driftsys/ridl/commit/43b92b2
[#972]: https://github.com/driftsys/ridl/issues/972
[7c4ae47]: https://github.com/driftsys/ridl/commit/7c4ae47
[#971]: https://github.com/driftsys/ridl/issues/971
[5219f8a]: https://github.com/driftsys/ridl/commit/5219f8a
[#969]: https://github.com/driftsys/ridl/issues/969
[6708086]: https://github.com/driftsys/ridl/commit/6708086
[#967]: https://github.com/driftsys/ridl/issues/967
[ec63c0e]: https://github.com/driftsys/ridl/commit/ec63c0e
[#963]: https://github.com/driftsys/ridl/issues/963
[4edf558]: https://github.com/driftsys/ridl/commit/4edf558
[#950]: https://github.com/driftsys/ridl/issues/950
[6686b43]: https://github.com/driftsys/ridl/commit/6686b43
[#976]: https://github.com/driftsys/ridl/issues/976
[224b67f]: https://github.com/driftsys/ridl/commit/224b67f
[#966]: https://github.com/driftsys/ridl/issues/966
[640a687]: https://github.com/driftsys/ridl/commit/640a687
[#965]: https://github.com/driftsys/ridl/issues/965
[eb3f05b]: https://github.com/driftsys/ridl/commit/eb3f05b
[#960]: https://github.com/driftsys/ridl/issues/960
[5816f7a]: https://github.com/driftsys/ridl/commit/5816f7a
[#959]: https://github.com/driftsys/ridl/issues/959
[ec69d1c]: https://github.com/driftsys/ridl/commit/ec69d1c
[#958]: https://github.com/driftsys/ridl/issues/958
[dd63a94]: https://github.com/driftsys/ridl/commit/dd63a94
[#955]: https://github.com/driftsys/ridl/issues/955
[1bb870d]: https://github.com/driftsys/ridl/commit/1bb870d
[#957]: https://github.com/driftsys/ridl/issues/957
[8753c00]: https://github.com/driftsys/ridl/commit/8753c00
[#956]: https://github.com/driftsys/ridl/issues/956
[c019f74]: https://github.com/driftsys/ridl/commit/c019f74
[#948]: https://github.com/driftsys/ridl/issues/948

## [0.10.0] (2026-10-13)

### Bug Fixes

- **ridl-lsp:** rsdl references, import completion and qualified requires
  completion ([#944]) ([eb088ce]), closes 843.

Review pass 1 of #835 left three
  gaps in the rsdl language server. This pull request fixes all three.

## 1.
  Find-references and rename resolve fewer references
- **ridlc:** write edition 2021 in the generated crate's manifest ([#932])
  ([62546b5]), closes [#881]
- **ridl:** name the siblings and the successor in a RIDL-407 message ([#928])
  ([78f964a]), refs [#590], [#590], [#590]
- **ridl-backend-rust:** check a map whose declared count is exact before
  encoding ([#924]) ([915afe2])
- **ridlc:** close the generated-file header follow-ups ([#913]) ([303ffef]),
  closes [#760]
- **ridl-backend-rust:** close the FlatBuffers default-rule follow-ups ([#912])
  ([64e28e4]), closes [#607]
- **ridl-sem:** read a lone CR as a line break in the doc-comment code ([#905])
  ([bea55f3]), closes [#788]
- **ridlc:** compare each backend table once, and not one that names no codec
  ([#900]) ([2a6a94a]), closes [#853], [#859]
- **ridl-ir:** count a fixed member as zero in the model's two sums ([#904])
  ([a3a0ac2]), closes [#852]
- **ridl:** carry a catalog chain only when its head matches the snapshots
  ([#899]) ([da4a0cb]), closes [#808]
- **ridl-lsp:** reject a rename onto a name an import already binds ([#898])
  ([5c913bc]), closes [#842]
- **ridl-core:** find the root through a manifest that cannot be read ([#894])
  ([855be76]), closes [#845], [#846], [#847]
- **ridl-rt:** implement port::Encoded for &P ([#882]) ([302e4bf]), closes
  [#855]
- **xtask:** index MCP oneOf branches and require a row for each frozen surface
  at release ([#875]) ([3c3301d])

### Refactoring

- **ridl-backend-rust:** drop repr(C) from the generated domain types ([#929])
  ([2e3a3c9])
- **ridl-core:** one source for the encoding names, the option key and the
  feature names ([#885]) ([546c336])

### Features

- **ridl-ir:** induce call payload structs and carry any parameter count
  ([#713]) ([#947]) ([97fecac])
- read remote units from the cache and resolve remote imports ([#941])
  ([627b21b])
- **ridlc:** add --emit codegen-request, the request a build hands a backend
  ([#930]) ([6ff7b75])
- **ridl-rt:** settle the last API questions of [#350] and remove Watermark::seq
  ([#927]) ([69d23ab])
- the generated face reads its encoding from the port, and ridl-loopback is
  typed by it ([#887]) ([80bcb9d]), closes 829., 829., refs driftsys/ridl#486
- **ridl-backend-proto:** review and freeze the proto3 and FlatBuffers mapping
  for 0.10 ([#906]) ([679893a])
- add the eval harness, the gates and the distribution for the ridl-authoring
  skill ([#893]) ([af2d80b]), refs [#73], [#74], [#75], [#87], [#73], [#74],
  [#75], [#87], [#73], [#87], [#73], [#74], [#75], [#87], [#73], [#73], [#73],
  [#73], [#73]
- **ridl-rt:** report a violation that a peer sends with no type name ([#903])
  ([e6f2c0f])
- specify the WebSocket binding and freeze its frame vectors ([#890])
  ([ea30303])
- **ridl-ir:** the interaction family and shape, checked where the IR is read
  ([#892]) ([d64a3bf])
- **ridl-core:** one attribute registry, and a system diff that reports every
  compared key ([#883]) ([ecc2eb0])
- **ridl-syntax:** free the retired uxdl reserved words ([#879]) ([0ea3d97])
- **xtask:** add the freeze check and ADR-0029, the stability policy ([#866])
  ([87dc603])
- carry the documented contract into generated Rust and TypeScript code ([#860])
  ([c0569f7])

### Documentation

- **docs:** correct the catalog open item and the archived citations ([#937])
  ([a3774b9])
- **docs:** garden the WebSocket and payload formats steering note ([#936])
  ([0546106])
- **docs:** garden the WebSocket binding and the lane W plan ([#935])
  ([3223d8a])
- **docs:** the typl and ridl references are no longer drafts ([#922])
  ([d472932]), closes [#255], [#320], [#915]
- **adr:** a language backend checks the typl constraint at construction
  ([#921]) ([6e94618]), closes [#255]
- **docs:** the frame specification is no longer a draft ([#914]) ([e6620b0])
- **ridl-rt:** say which transports leave a violation without a type name
  ([#909]) ([665218b])
- **ridl-ir:** state that a fixed member reserves zero in the model contract
  ([#911]) ([c24952b])
- **ridl:** align three envelope statements with frame specification §7
  ([#907]) ([8392523]), closes [#548]
- **docs:** design and plan the ridl-authoring skill and its evals ([#891])
  ([e6de3d1]), refs [#73], [#74], [#75], [#87], [#73], [#74], [#75], [#87]
- **docs:** design the WebSocket binding of the frame specification for 0.10
  ([#886]) ([b40b1ba])
- **docs:** design and plan the attribute registry and the interaction family
  for 0.10 ([#876]) ([5b7c410]), refs [#268], [#269], [#270], [#370]
- **docs:** add a first-steps chapter to the book ([#872]) ([014545a])

### BREAKING CHANGES

- `ridl_sem::rsdl::references` takes the target declaration as a fifth argument.
- ridl_rt::port::Watermark has no seq field. A struct literal or
pattern that names it no longer compiles; drop the field. Changed::seq is
unchanged.
- a generated struct whose IR fixed_layout flag holds no longer
carries `#[repr(C)]`, so its field order and padding are Rust's own. Nothing
this workspace emits reads that layout: the C header it was for is gone.
- `Loopback` and the six role handles of `ridl-loopback` gain a
type parameter. A program that names the types bare is unchanged: the default
resolves to `FlatBuffers`.
- a port a generated face is bound to must implement
- every emitted `.proto` gains one `<Name>Box` message per
named scalar, enum and enum set; a package that declares a type named
`<Name>Box` beside `<Name>` is refused by the proto backend; the proto3 size
state of those three kinds is now bounded instead of
ABSENT_CAUSE_NO_MESSAGE.
- the proto3 schema of an induced tuple message declares
each `?` field as `optional`, and generation fails for an optional array
or map tuple field.
- a bare `integer` field is declared `sint64` in the
emitted proto3 schema instead of `int64`, which changes its wire encoding.
- ridl_rt::payload::Violation.type_name is
Option<&'static str>. Code that builds a Violation wraps the name in Some;
code that reads it handles None.
- ridl-rt implements Encoded for &P. A crate that
implements Encoded for a shared reference to its own port type no longer
compiles, because that impl overlaps with the blanket one.

[0.10.0]: https://github.com/driftsys/ridl/compare/v0.9.0...v0.10.0
[eb088ce]: https://github.com/driftsys/ridl/commit/eb088ce
[#944]: https://github.com/driftsys/ridl/issues/944
[62546b5]: https://github.com/driftsys/ridl/commit/62546b5
[#932]: https://github.com/driftsys/ridl/issues/932
[#881]: https://github.com/driftsys/ridl/issues/881
[78f964a]: https://github.com/driftsys/ridl/commit/78f964a
[#928]: https://github.com/driftsys/ridl/issues/928
[#590]: https://github.com/driftsys/ridl/issues/590
[915afe2]: https://github.com/driftsys/ridl/commit/915afe2
[#924]: https://github.com/driftsys/ridl/issues/924
[303ffef]: https://github.com/driftsys/ridl/commit/303ffef
[#913]: https://github.com/driftsys/ridl/issues/913
[#760]: https://github.com/driftsys/ridl/issues/760
[64e28e4]: https://github.com/driftsys/ridl/commit/64e28e4
[#912]: https://github.com/driftsys/ridl/issues/912
[#607]: https://github.com/driftsys/ridl/issues/607
[bea55f3]: https://github.com/driftsys/ridl/commit/bea55f3
[#905]: https://github.com/driftsys/ridl/issues/905
[#788]: https://github.com/driftsys/ridl/issues/788
[2a6a94a]: https://github.com/driftsys/ridl/commit/2a6a94a
[#900]: https://github.com/driftsys/ridl/issues/900
[#853]: https://github.com/driftsys/ridl/issues/853
[#859]: https://github.com/driftsys/ridl/issues/859
[a3a0ac2]: https://github.com/driftsys/ridl/commit/a3a0ac2
[#904]: https://github.com/driftsys/ridl/issues/904
[#852]: https://github.com/driftsys/ridl/issues/852
[da4a0cb]: https://github.com/driftsys/ridl/commit/da4a0cb
[#899]: https://github.com/driftsys/ridl/issues/899
[#808]: https://github.com/driftsys/ridl/issues/808
[5c913bc]: https://github.com/driftsys/ridl/commit/5c913bc
[#898]: https://github.com/driftsys/ridl/issues/898
[#842]: https://github.com/driftsys/ridl/issues/842
[855be76]: https://github.com/driftsys/ridl/commit/855be76
[#894]: https://github.com/driftsys/ridl/issues/894
[#845]: https://github.com/driftsys/ridl/issues/845
[#846]: https://github.com/driftsys/ridl/issues/846
[#847]: https://github.com/driftsys/ridl/issues/847
[302e4bf]: https://github.com/driftsys/ridl/commit/302e4bf
[#882]: https://github.com/driftsys/ridl/issues/882
[#855]: https://github.com/driftsys/ridl/issues/855
[3c3301d]: https://github.com/driftsys/ridl/commit/3c3301d
[#875]: https://github.com/driftsys/ridl/issues/875
[2e3a3c9]: https://github.com/driftsys/ridl/commit/2e3a3c9
[#929]: https://github.com/driftsys/ridl/issues/929
[546c336]: https://github.com/driftsys/ridl/commit/546c336
[#885]: https://github.com/driftsys/ridl/issues/885
[97fecac]: https://github.com/driftsys/ridl/commit/97fecac
[#713]: https://github.com/driftsys/ridl/issues/713
[#947]: https://github.com/driftsys/ridl/issues/947
[627b21b]: https://github.com/driftsys/ridl/commit/627b21b
[#941]: https://github.com/driftsys/ridl/issues/941
[6ff7b75]: https://github.com/driftsys/ridl/commit/6ff7b75
[#930]: https://github.com/driftsys/ridl/issues/930
[69d23ab]: https://github.com/driftsys/ridl/commit/69d23ab
[#350]: https://github.com/driftsys/ridl/issues/350
[#927]: https://github.com/driftsys/ridl/issues/927
[80bcb9d]: https://github.com/driftsys/ridl/commit/80bcb9d
[#887]: https://github.com/driftsys/ridl/issues/887
[679893a]: https://github.com/driftsys/ridl/commit/679893a
[#906]: https://github.com/driftsys/ridl/issues/906
[af2d80b]: https://github.com/driftsys/ridl/commit/af2d80b
[#893]: https://github.com/driftsys/ridl/issues/893
[#73]: https://github.com/driftsys/ridl/issues/73
[#74]: https://github.com/driftsys/ridl/issues/74
[#75]: https://github.com/driftsys/ridl/issues/75
[#87]: https://github.com/driftsys/ridl/issues/87
[e6f2c0f]: https://github.com/driftsys/ridl/commit/e6f2c0f
[#903]: https://github.com/driftsys/ridl/issues/903
[ea30303]: https://github.com/driftsys/ridl/commit/ea30303
[#890]: https://github.com/driftsys/ridl/issues/890
[d64a3bf]: https://github.com/driftsys/ridl/commit/d64a3bf
[#892]: https://github.com/driftsys/ridl/issues/892
[ecc2eb0]: https://github.com/driftsys/ridl/commit/ecc2eb0
[#883]: https://github.com/driftsys/ridl/issues/883
[0ea3d97]: https://github.com/driftsys/ridl/commit/0ea3d97
[#879]: https://github.com/driftsys/ridl/issues/879
[87dc603]: https://github.com/driftsys/ridl/commit/87dc603
[#866]: https://github.com/driftsys/ridl/issues/866
[c0569f7]: https://github.com/driftsys/ridl/commit/c0569f7
[#860]: https://github.com/driftsys/ridl/issues/860
[a3774b9]: https://github.com/driftsys/ridl/commit/a3774b9
[#937]: https://github.com/driftsys/ridl/issues/937
[0546106]: https://github.com/driftsys/ridl/commit/0546106
[#936]: https://github.com/driftsys/ridl/issues/936
[3223d8a]: https://github.com/driftsys/ridl/commit/3223d8a
[#935]: https://github.com/driftsys/ridl/issues/935
[d472932]: https://github.com/driftsys/ridl/commit/d472932
[#922]: https://github.com/driftsys/ridl/issues/922
[#255]: https://github.com/driftsys/ridl/issues/255
[#320]: https://github.com/driftsys/ridl/issues/320
[#915]: https://github.com/driftsys/ridl/issues/915
[6e94618]: https://github.com/driftsys/ridl/commit/6e94618
[#921]: https://github.com/driftsys/ridl/issues/921
[e6620b0]: https://github.com/driftsys/ridl/commit/e6620b0
[#914]: https://github.com/driftsys/ridl/issues/914
[665218b]: https://github.com/driftsys/ridl/commit/665218b
[#909]: https://github.com/driftsys/ridl/issues/909
[c24952b]: https://github.com/driftsys/ridl/commit/c24952b
[#911]: https://github.com/driftsys/ridl/issues/911
[8392523]: https://github.com/driftsys/ridl/commit/8392523
[#907]: https://github.com/driftsys/ridl/issues/907
[#548]: https://github.com/driftsys/ridl/issues/548
[e6de3d1]: https://github.com/driftsys/ridl/commit/e6de3d1
[#891]: https://github.com/driftsys/ridl/issues/891
[b40b1ba]: https://github.com/driftsys/ridl/commit/b40b1ba
[#886]: https://github.com/driftsys/ridl/issues/886
[5b7c410]: https://github.com/driftsys/ridl/commit/5b7c410
[#876]: https://github.com/driftsys/ridl/issues/876
[#268]: https://github.com/driftsys/ridl/issues/268
[#269]: https://github.com/driftsys/ridl/issues/269
[#270]: https://github.com/driftsys/ridl/issues/270
[#370]: https://github.com/driftsys/ridl/issues/370
[014545a]: https://github.com/driftsys/ridl/commit/014545a
[#872]: https://github.com/driftsys/ridl/issues/872

## [0.9.0] (2026-10-11)

### Features

- **ridl-backend-rust:** emit payload codecs only when the manifest names them
  ([#851]) ([bc58189])
- **ridl-lsp:** rsdl-aware find-references, rename and completion ([#835])
  ([ff29e08])
- **ridl:** add ridl init and ridl new ([#834]) ([7162331])
- **ci:** check slash-terminated directory citations in doc-path-check ([#836])
  ([e621356]), refs [#428], [#428], [#428]

### Refactoring

- **ridl-ir:** move the .ir.json snapshot loader out of ridl-diff ([#839])
  ([843bb87]), fixes [#786], refs [#786], [#786]

### Bug Fixes

- **ridl-backend-rust:** give an internal interface no face and crate-visible
  descriptors ([#832]) ([f7efbdc]), fixes [#824]
- bare file name in ridl check, regex verdict eviction at the bound ([#827])
  ([68237d2]), fixes [#795], [#648]
- **ridl-sem:** draw no RIDL-101 or RIDL-108 from a bound that drew FORM-102
  ([#826]) ([db081b3]), fixes [#799]

### Documentation

- **ridl:** close the residual Minors from the review of [#828] ([#837])
  ([f457a5b]), refs [#831], [#831], [#831], [#831]
- correct stale statements; put @timing before attributes in R5 and the grammar
  ([#828]) ([249ffc9]), fixes [#688], [#751], [#647], [#649], refs [#276],
  [#276], [#276]
- **docs:** spec and plan for the on-request encodings (stage 1) ([#804])
  ([67e1854])
- **docs:** record the WebSocket and payload format steering note ([#803])
  ([8c064c8])

### BREAKING CHANGES

- every hand-written `impl Payload<E>` must add `type Buffer`
and `const BUFFER`.

[0.9.0]: https://github.com/driftsys/ridl/compare/v0.8.0...v0.9.0
[bc58189]: https://github.com/driftsys/ridl/commit/bc58189
[#851]: https://github.com/driftsys/ridl/issues/851
[ff29e08]: https://github.com/driftsys/ridl/commit/ff29e08
[#835]: https://github.com/driftsys/ridl/issues/835
[7162331]: https://github.com/driftsys/ridl/commit/7162331
[#834]: https://github.com/driftsys/ridl/issues/834
[e621356]: https://github.com/driftsys/ridl/commit/e621356
[#836]: https://github.com/driftsys/ridl/issues/836
[#428]: https://github.com/driftsys/ridl/issues/428
[843bb87]: https://github.com/driftsys/ridl/commit/843bb87
[#839]: https://github.com/driftsys/ridl/issues/839
[#786]: https://github.com/driftsys/ridl/issues/786
[f7efbdc]: https://github.com/driftsys/ridl/commit/f7efbdc
[#832]: https://github.com/driftsys/ridl/issues/832
[#824]: https://github.com/driftsys/ridl/issues/824
[68237d2]: https://github.com/driftsys/ridl/commit/68237d2
[#827]: https://github.com/driftsys/ridl/issues/827
[#795]: https://github.com/driftsys/ridl/issues/795
[#648]: https://github.com/driftsys/ridl/issues/648
[db081b3]: https://github.com/driftsys/ridl/commit/db081b3
[#826]: https://github.com/driftsys/ridl/issues/826
[#799]: https://github.com/driftsys/ridl/issues/799
[f457a5b]: https://github.com/driftsys/ridl/commit/f457a5b
[#828]: https://github.com/driftsys/ridl/issues/828
[#837]: https://github.com/driftsys/ridl/issues/837
[#831]: https://github.com/driftsys/ridl/issues/831
[249ffc9]: https://github.com/driftsys/ridl/commit/249ffc9
[#688]: https://github.com/driftsys/ridl/issues/688
[#751]: https://github.com/driftsys/ridl/issues/751
[#647]: https://github.com/driftsys/ridl/issues/647
[#649]: https://github.com/driftsys/ridl/issues/649
[#276]: https://github.com/driftsys/ridl/issues/276
[67e1854]: https://github.com/driftsys/ridl/commit/67e1854
[#804]: https://github.com/driftsys/ridl/issues/804
[8c064c8]: https://github.com/driftsys/ridl/commit/8c064c8
[#803]: https://github.com/driftsys/ridl/issues/803

## [0.8.0] (2026-10-10)

### Refactoring

- **ridl:** clean up the catalogs path and pin its remaining behaviour ([#823])
  ([2fc34f5])

### Features

- **ridl-descriptor:** put the planus builder caches behind a default dedup
  feature ([#822]) ([a5ab02d]), closes [#820]
- **ridl:** record and emit the compatible catalog hashes per unit ([#810])
  ([c4c3a9a])

### Performance

- **ridl:** compile the workspace once and load the snapshots once on the
  catalogs path ([#818]) ([66d5b65])

### Bug Fixes

- **ridl-backend-rust:** allow dead code on the items of an internal declaration
  ([#825]) ([9a92c5c])
- **ridl-diff:** compare enum members by value, report a frozen or moved
  interface number, refuse a lost service number ([#813]) ([88afd15]), closes
  [#397], [#700], [#809]
- pin gate membership and the CI filter, fix calibrate dump, unreadable-path
  causes and drift guards ([#806]) ([1b59293]), closes [#426], [#687], [#739],
  [#196], [#734], [#646], [#645], refs [#729]
- **ridl-sem:** report .rxdl files, drop false timing diagnostics, resolve
  internal types in the viewing package ([#800]) ([a136a06]), closes [#770],
  [#765], [#643]
- **ridl-backend-rust:** emit code that draws no needless_borrow or
  blocks_in_conditions ([#794]) ([0903f0b]), refs [#782], [#782], [#782]
- **ridl-syntax:** a lone CR is a line break; fmt note for machine comments
  ([#793]) ([3608ef3]), closes [#657], [#623]
- **ridl:** refuse a unit gone from the fresh set at baseline ([#792])
  ([82e83c1]), closes [#778]
- **ridlc:** keep validate-pattern apart from the std feature ([a42a863]), refs
  [#772]
- **ridlc:** make the generated crate no_std with its std feature off
  ([2231383]), closes [#772]
- **ridl-backend-rust:** build a string default with String::from ([751aead]),
  refs [#772]

### Documentation

- **docs:** archive the lane G driver and its rulings ([#815]) ([1a8b907])
- **docs:** add the "Evolving an interface" chapter and archive lane H ([#812])
  ([c76aec2])
- **docs:** add the book chapter Writing a port ([#790]) ([a265dff])
- design the compatible catalogs list and plan its implementation ([#785])
  ([6db0eee])
- **docs:** add lane H for the open items after release 0.7.0 ([#784])
  ([376aa92])
- **docs:** give the reason the alias shares the no_std condition ([9696675]),
  refs [#772]
- **docs:** describe the no_std condition and the alloc alias ([69c9909]), refs
  [#772]
- **repo:** name the corpus crate where the cabin workspace is described
  ([d070b3b]), refs [#772]
- **docs:** say the generated crate is no_std with std off ([09e5c7a]), refs
  [#772]

### BREAKING CHANGES

- a textual reorder of an enum or enum-set body that moves no number is now the compatible category `enum_reordered` (exit 0) instead of breaking; a renumbered value or bit is `member_reordered`, breaking. `ridl diff` compares an interface's number and provisional flag: `interface_frozen` (compatible) for the `ridl lock` freeze at the same number, `interface_number_changed` (breaking) when the number moves. `ridl baseline` now refuses with RIDL-412 a publication that deletes `service X` beside a kept `interface X` and loses the service's number.
- ridl_descriptor::lower takes a third parameter, the
compatible hashes, and the owned Catalog has a new compatible field.
- `ridl_sem::Resolution` has a new public field `package`. A struct literal of `Resolution` outside this repository must set it.

A `.rxdl` or `.rmdl` file in a package directory draws the warning RIDL-417 (`unsupported-source-file`); a lone `.rxdl` or `.rmdl` entry is refused with exit 2. An unreadable RPC range no longer draws RIDL-101 or RIDL-108 from the default maximum. A qualified internal type resolves in the defining package's view.
- a lone CR inside a line comment, a string literal or a regex literal was accepted text and now ends it. A file with lone-CR line endings lexes and reports line numbers differently.
- `ridl baseline` (and `ridl build`, which publishes) now refuses with RIDL-412 a publication that drops every interface number of a package or a whole unit that the published baseline holds. A package removed from a unit that remains is released by retiring its numbers with `ridl lock --retire`; a whole unit removed or renamed on purpose is released by deleting that unit's snapshots from `.ridl/baseline/`.

[0.8.0]: https://github.com/driftsys/ridl/compare/v0.7.0...v0.8.0
[2fc34f5]: https://github.com/driftsys/ridl/commit/2fc34f5
[#823]: https://github.com/driftsys/ridl/issues/823
[a5ab02d]: https://github.com/driftsys/ridl/commit/a5ab02d
[#822]: https://github.com/driftsys/ridl/issues/822
[#820]: https://github.com/driftsys/ridl/issues/820
[c4c3a9a]: https://github.com/driftsys/ridl/commit/c4c3a9a
[#810]: https://github.com/driftsys/ridl/issues/810
[66d5b65]: https://github.com/driftsys/ridl/commit/66d5b65
[#818]: https://github.com/driftsys/ridl/issues/818
[9a92c5c]: https://github.com/driftsys/ridl/commit/9a92c5c
[#825]: https://github.com/driftsys/ridl/issues/825
[88afd15]: https://github.com/driftsys/ridl/commit/88afd15
[#813]: https://github.com/driftsys/ridl/issues/813
[#397]: https://github.com/driftsys/ridl/issues/397
[#700]: https://github.com/driftsys/ridl/issues/700
[#809]: https://github.com/driftsys/ridl/issues/809
[1b59293]: https://github.com/driftsys/ridl/commit/1b59293
[#806]: https://github.com/driftsys/ridl/issues/806
[#426]: https://github.com/driftsys/ridl/issues/426
[#687]: https://github.com/driftsys/ridl/issues/687
[#739]: https://github.com/driftsys/ridl/issues/739
[#196]: https://github.com/driftsys/ridl/issues/196
[#734]: https://github.com/driftsys/ridl/issues/734
[#646]: https://github.com/driftsys/ridl/issues/646
[#645]: https://github.com/driftsys/ridl/issues/645
[#729]: https://github.com/driftsys/ridl/issues/729
[a136a06]: https://github.com/driftsys/ridl/commit/a136a06
[#800]: https://github.com/driftsys/ridl/issues/800
[#770]: https://github.com/driftsys/ridl/issues/770
[#765]: https://github.com/driftsys/ridl/issues/765
[#643]: https://github.com/driftsys/ridl/issues/643
[0903f0b]: https://github.com/driftsys/ridl/commit/0903f0b
[#794]: https://github.com/driftsys/ridl/issues/794
[#782]: https://github.com/driftsys/ridl/issues/782
[3608ef3]: https://github.com/driftsys/ridl/commit/3608ef3
[#793]: https://github.com/driftsys/ridl/issues/793
[#657]: https://github.com/driftsys/ridl/issues/657
[#623]: https://github.com/driftsys/ridl/issues/623
[82e83c1]: https://github.com/driftsys/ridl/commit/82e83c1
[#792]: https://github.com/driftsys/ridl/issues/792
[#778]: https://github.com/driftsys/ridl/issues/778
[a42a863]: https://github.com/driftsys/ridl/commit/a42a863
[#772]: https://github.com/driftsys/ridl/issues/772
[2231383]: https://github.com/driftsys/ridl/commit/2231383
[751aead]: https://github.com/driftsys/ridl/commit/751aead
[1a8b907]: https://github.com/driftsys/ridl/commit/1a8b907
[#815]: https://github.com/driftsys/ridl/issues/815
[c76aec2]: https://github.com/driftsys/ridl/commit/c76aec2
[#812]: https://github.com/driftsys/ridl/issues/812
[a265dff]: https://github.com/driftsys/ridl/commit/a265dff
[#790]: https://github.com/driftsys/ridl/issues/790
[6db0eee]: https://github.com/driftsys/ridl/commit/6db0eee
[#785]: https://github.com/driftsys/ridl/issues/785
[376aa92]: https://github.com/driftsys/ridl/commit/376aa92
[#784]: https://github.com/driftsys/ridl/issues/784
[9696675]: https://github.com/driftsys/ridl/commit/9696675
[69c9909]: https://github.com/driftsys/ridl/commit/69c9909
[d070b3b]: https://github.com/driftsys/ridl/commit/d070b3b
[09e5c7a]: https://github.com/driftsys/ridl/commit/09e5c7a

## [0.7.0] (2026-10-09)

### Features

- **ridl-diff:** match interface numbers within a unit ([fa332aa])
- **ridl-sem:** key the system regions on the unit ([25d80b7])
- **ridl-descriptor:** lower one catalog per unit with qualified interface names
  ([2c06099])
- **ridl-ir:** hash the reduced unit and name the catalog after the unit
  ([36062f6])
- **ridl:** write one interfaces.lock per unit with ridl lock ([36500e8])
- **ridl-sem:** number interfaces once per unit ([618e479])
- **ridl-ir:** record the unit of a package in the IR ([90813aa])
- **ridl-core:** read one interfaces.lock per unit ([839d017])
- **ridl-core:** refuse a source package claimed by two units (MANI-014)
  ([26b31fb])
- **ridl-core:** refuse a manifest inside a unit's tree (MANI-013) ([bbdd43c])
- **ridl-core:** accept a dotted relative name as an interface lock key
  ([83f504d])
- **ridl-core:** record the unit of every loaded package ([455d49f])
- **ridl-descriptor:** add a std feature, off for a no_std reader ([041dc61])
- **ridl-rt-conformance:** publish the port contract suite ([6572d4f])

### Documentation

- **repo:** say unit in the comments the per-unit lock made false ([d48d6ae])
- **docs:** say unit where the catalog is per unit ([eab32cd])
- **docs:** archive the catalog-per-unit spec and plan ([35f9684])
- **docs:** state the gate mechanism in the release note ([d8d5ed9])
- **docs:** draft the Kotlin heads-up and the release note for one catalog per
  unit ([d80bd7e])
- **docs:** qualify the baseline gate's deleted-package refusal ([5d4d44c])
- **docs:** describe one catalog per unit in the book ([7f6689f])
- **ridl:** scope the hash sentence and the number key to the unit ([cd68c1b])
- **adr:** scope the ADR-0015 interface number to the unit ([6e58bad])
- **ridl:** state the unit in the language references and design records
  ([72c1886])
- **adr:** record one catalog per unit in the decision records ([5541663])
- **ridl:** add the catalog-per-unit implementation handoff ([54b6a95])
- **ridl:** apply the plan review ([6475c8c])
- **ridl:** record the author's answers in the catalog-per-unit plan ([24d9ca0])
- **ridl:** plan one catalog per unit ([090539f])
- **ridl:** state that a types-only unit still gets generated types ([2dfacf3])
- **ridl:** note that a future .rxdl file fits a unit ([604aa26])
- **ridl:** fold the design review into the catalog-per-unit spec ([4c04bb5])
- **ridl:** settle baselines, plugins and the empty root package ([95e9ac6])
- **ridl:** design one catalog per unit ([726c1f0])
- **repo:** name the bare-metal target where the pin is quoted ([f8c65c1])
- **adr:** name the decision of the ridl-rt-conformance amendments ([307a9ac])
- **adr:** record that ridl-rt-conformance is published ([827a8c1])
- **docs:** wrap two long lines in the editor setup section ([5bd02f9])
- **docs:** correct install and agent setup details in the book ([d984947])
- **docs:** document installation and editor and agent setup in the book
  ([1cf820d])
- **docs:** correct the Timeout and illustration wording in the book ([e8e015c])
- **docs:** correct the generated-code and catalog-descriptor chapters
  ([ae09bbf])
- **docs:** add book chapters on the generated Rust code and the catalog
  descriptor ([22e70f5])

### Bug Fixes

- **ridl-ir:** keep the full name of a package outside its unit ([fed5f9c])
- **ridl:** compare a legacy baseline snapshot in the unit of its package
  ([04f8dd8])
- **ridl-core:** report MANI-014 for two members with one package name
  ([a84625e])
- **xtask:** count the descriptor round-trip test's three interface reads
  ([b75ba3b])
- **ridl-sem:** spell every retired entry as its lock key in the IR ([9ed0b8a])
- **ridl:** keep a number that moves to another package of its unit ([fe145b9])
- **ridl-descriptor:** pin the no_std surface and name the new checks
  ([b009792])
- **ridl-rt-conformance:** build on the minimum Rust of ridl-rt ([53488c4])
- **repo:** pin both halves of the book-check anchor test with fixtures
  ([e305f35])
- **repo:** make book-check fail on an include anchor that does not resolve
  ([254e5be])
- **repo:** let book-check resolve includes of examples/ sources ([b394dc6])

### BREAKING CHANGES

- ridl diff groups baseline snapshots by unit and matches interface numbers within the unit; a move between sibling packages is InterfaceRenamed.
- a region of the system artifact is one unit; region interface names are catalog names (cluster.Speed), and a plugin finds its region by Catalog.package.
- ridl build --emit catalog writes <unit>.catalog.binfb, one file per unit; interface names in the descriptor are qualified by the source package path relative to the unit.
- the IR's retired entries carry their lock key (catalog name), not the short name.
- every catalog hash changes; the reduced package is now the reduced unit and CATALOG.name is the unit name.
- ridl lock writes one interfaces.lock per unit, in the manifest directory, with catalog-name keys (cluster.Speed); it no longer writes a lock per source package directory.
- interface numbers are one space per unit and a declared interface's lock key is its source package path relative to the unit plus its name (cluster.Speed). Delete the per-package interfaces.lock files, run ridl lock, and publish a new baseline.
- an interfaces.lock in a subdirectory of a unit is no longer read; the unit's lock is the one beside its ridl.toml.

[0.7.0]: https://github.com/driftsys/ridl/compare/v0.6.0...v0.7.0
[fa332aa]: https://github.com/driftsys/ridl/commit/fa332aa
[25d80b7]: https://github.com/driftsys/ridl/commit/25d80b7
[2c06099]: https://github.com/driftsys/ridl/commit/2c06099
[36062f6]: https://github.com/driftsys/ridl/commit/36062f6
[36500e8]: https://github.com/driftsys/ridl/commit/36500e8
[618e479]: https://github.com/driftsys/ridl/commit/618e479
[90813aa]: https://github.com/driftsys/ridl/commit/90813aa
[839d017]: https://github.com/driftsys/ridl/commit/839d017
[26b31fb]: https://github.com/driftsys/ridl/commit/26b31fb
[bbdd43c]: https://github.com/driftsys/ridl/commit/bbdd43c
[83f504d]: https://github.com/driftsys/ridl/commit/83f504d
[455d49f]: https://github.com/driftsys/ridl/commit/455d49f
[041dc61]: https://github.com/driftsys/ridl/commit/041dc61
[6572d4f]: https://github.com/driftsys/ridl/commit/6572d4f
[d48d6ae]: https://github.com/driftsys/ridl/commit/d48d6ae
[eab32cd]: https://github.com/driftsys/ridl/commit/eab32cd
[35f9684]: https://github.com/driftsys/ridl/commit/35f9684
[d8d5ed9]: https://github.com/driftsys/ridl/commit/d8d5ed9
[d80bd7e]: https://github.com/driftsys/ridl/commit/d80bd7e
[5d4d44c]: https://github.com/driftsys/ridl/commit/5d4d44c
[7f6689f]: https://github.com/driftsys/ridl/commit/7f6689f
[cd68c1b]: https://github.com/driftsys/ridl/commit/cd68c1b
[6e58bad]: https://github.com/driftsys/ridl/commit/6e58bad
[72c1886]: https://github.com/driftsys/ridl/commit/72c1886
[5541663]: https://github.com/driftsys/ridl/commit/5541663
[54b6a95]: https://github.com/driftsys/ridl/commit/54b6a95
[6475c8c]: https://github.com/driftsys/ridl/commit/6475c8c
[24d9ca0]: https://github.com/driftsys/ridl/commit/24d9ca0
[090539f]: https://github.com/driftsys/ridl/commit/090539f
[2dfacf3]: https://github.com/driftsys/ridl/commit/2dfacf3
[604aa26]: https://github.com/driftsys/ridl/commit/604aa26
[4c04bb5]: https://github.com/driftsys/ridl/commit/4c04bb5
[95e9ac6]: https://github.com/driftsys/ridl/commit/95e9ac6
[726c1f0]: https://github.com/driftsys/ridl/commit/726c1f0
[f8c65c1]: https://github.com/driftsys/ridl/commit/f8c65c1
[307a9ac]: https://github.com/driftsys/ridl/commit/307a9ac
[827a8c1]: https://github.com/driftsys/ridl/commit/827a8c1
[5bd02f9]: https://github.com/driftsys/ridl/commit/5bd02f9
[d984947]: https://github.com/driftsys/ridl/commit/d984947
[1cf820d]: https://github.com/driftsys/ridl/commit/1cf820d
[e8e015c]: https://github.com/driftsys/ridl/commit/e8e015c
[ae09bbf]: https://github.com/driftsys/ridl/commit/ae09bbf
[22e70f5]: https://github.com/driftsys/ridl/commit/22e70f5
[fed5f9c]: https://github.com/driftsys/ridl/commit/fed5f9c
[04f8dd8]: https://github.com/driftsys/ridl/commit/04f8dd8
[a84625e]: https://github.com/driftsys/ridl/commit/a84625e
[b75ba3b]: https://github.com/driftsys/ridl/commit/b75ba3b
[9ed0b8a]: https://github.com/driftsys/ridl/commit/9ed0b8a
[fe145b9]: https://github.com/driftsys/ridl/commit/fe145b9
[b009792]: https://github.com/driftsys/ridl/commit/b009792
[53488c4]: https://github.com/driftsys/ridl/commit/53488c4
[e305f35]: https://github.com/driftsys/ridl/commit/e305f35
[254e5be]: https://github.com/driftsys/ridl/commit/254e5be
[b394dc6]: https://github.com/driftsys/ridl/commit/b394dc6

## [0.6.0] (2026-10-07)

### Refactoring

- **ridl-core:** carry command and query timing defaults through the manifest
  ([4bcb741])
- **ridl-ir:** move the payload sizer out of ridl-descriptor ([1c7ff96])

### Documentation

- **adr:** record the rejected claim span orders and correct a row ([782e7d7])
- **ridl-rt:** record that trace links std, and state the hook's contract
  ([56dc99c])
- **ridl-rt:** name generated code as the hook's caller ([a7550e1])
- **docs:** add the phase 1 implementation plan for generated observation
  ([92285db]), refs driftsys/ridl#754
- **docs:** record that the case 3 telemetry library consumes tracing spans
  ([3153736]), refs [#754]
- **docs:** resolve the trace context source with an application hook
  ([881000e]), refs [#754]
- **docs:** add the design for observation from the generated Rust face
  ([b7bac2b]), refs [#754]
- **ridl-ir:** state the limit of an in-place enum value in the compatibility
  rule ([48a98fc])
- **ridl-ir:** correct the pascal field comment on which readers are strict
  ([3055c67])
- **ridl-ir:** state that a second-phase request error has no position
  ([210bcf8])
- **ridl-ir:** say a new enum value needs a rebuilt plugin, in every statement
  ([2bce411])
- **docs:** state that an unknown enum name stays an error ([4cefe3d])
- **docs:** record that the codegen request reader ignores unknown keys
  ([855ff18])
- **docs:** garden the generated-file marker and header design and plan
  ([3b63166])
- **docs:** state that a package build names its package in the crate files'
  marker ([137581c])
- **docs:** record the generated-file marker and the codegen header ([234b6e2])
- **docs:** add the generated-file marker and licence header plan ([01d0de1]),
  refs 746.
- **docs:** name the trace field of ShortClaim in the design records
  ([2acef73]), refs [#758]
- **docs:** name the trace context in the loopback, technote and archive records
  ([7844947]), refs [#758]
- **ridl-rt:** list TraceContext under versioning and separate its module
  paragraph ([6398b57]), refs [#758]
- **adr:** record decision 21 as a breaking change under decision 10
  ([e8d482e]), refs [#758]
- **docs:** garden the trace context design and plan into the records
  ([ef59133]), refs [#752]
- **adr:** correct the trace context records after review ([11c8b6c]), refs
  [#752]
- **adr:** record the trace context on calls and events ([c37b8e8]), refs [#752]
- **docs:** add the trace context propagation plan ([74b3fdf])
- **docs:** add the design for trace context propagation in ridl-rt ([3ebe67c])
- **repo:** remove the remaining story references and reflow edited comments
  ([b19c227])
- **repo:** remove story ids of the form "E<n> task <n>" from comments
  ([4bd57fe])
- **docs:** correct stale default-bound comments and record the ADR amendments
  ([20178c7])
- **docs:** garden the default response bound design and plan ([007a72d])
- **docs:** remove the last statements that a command or query has no default
  bound ([3c446ad])
- **ridl-core:** name every [defaults] key in the workspace loader comments
  ([55f7ca5])
- **ridl-rt:** describe call_deadline under the default response bound
  ([dbd2bd4])
- **docs:** describe the default response bound of commands and queries
  ([6d3f4d2])
- **adr:** amend ADR-0015 so commands and queries take a default response bound
  ([a3d6758])
- **ridl-diff:** update RPC bound text for a default that can apply ([cea3440])
- **docs:** add the implementation plan for a default RPC response bound
  ([e01a573])
- **docs:** add the design note for a default RPC response bound ([a21753c])
- **ridlc:** wrap the codegen_request rustdoc at the file's width ([abfd11c])
- **docs:** state what the Rust backend reads in the record's opening and in
  ridlc's rustdoc ([d69c346])
- **docs:** correct what the Rust backend reads and when the request is built
  ([b965add])
- **docs:** match the in-process host's record to the code and state how the
  request nests the model ([836d0ec]), fixes 744., 745.
- **docs:** add the generated-file marker and licence header design ([95ea0c9])
- **docs:** word the schema-copy rule so that it stays true after a release
  ([e129c08])
- **docs:** state which schema files a release tag holds and how the request
  nests the model ([bbae978])
- **docs:** add the chapter "Writing a codegen plugin" to the book ([765cdf4])
- **docs:** correct five book statements that describe an older state
  ([fa8eb36])
- **docs:** bring four records in line with the design lints, the MCP tools and
  evals ([#742]) ([52aac58])
- **docs:** correct the layout-inputs records after the second review
  ([23da72a])
- **docs:** name the layout test plugin as the only plugin that reads the
  deployment section ([b3b4edc])
- **adr:** date the rewrite of ADR-0022's decision 3 note ([dad602c])
- **roadmap:** state that the layout proof's messages carry the proto3 bound
  only ([caba173])
- **docs:** correct the layout-inputs records against the test plugin
  ([8c01bff])
- **docs:** point the archived layout-inputs plan at the archived design
  ([4dd41c7])
- **docs:** garden the layout-inputs design and plan ([fe74aa1])
- **roadmap:** repair the E17.2 row of the landed record ([6ef52bf])
- **roadmap:** record the layout inputs for backend plugins as built ([68647a5])
- **rsdl:** state the depth pass's package dependency and the diff's silence on
  sizing ([fc7bfbb])
- **rsdl:** specify the depth, slots and budget keys ([71614c2])
- **docs:** log the delegated decisions of the two depth warnings ([bd2c62d])
- **docs:** log the delegated decisions of the rsdl sizing keys ([ddaf9cc])
- **docs:** record the deployment section's delegated decisions ([07f6410])
- **docs:** correct the deployment section record after review ([c625070])
- **docs:** record the deployment section of the codegen request ([2617c38])
- **docs:** record the size states' delegated decisions ([ddd9336])
- **docs:** layout inputs for backend plugins, the design and the plan ([#722])
  ([43fbd10])
- **roadmap:** add layout inputs for backend plugins as priority 1 and order the
  P2 devex track ([#721]) ([fac5abc])
- **roadmap:** garden lane E16's working memory into the records and the archive
  ([#702]) ([112da94])
- **roadmap:** point the E16 driver at stage D8 and record D7's decisions
  ([#698]) ([ebad724])
- **docs:** specify design lints and the eval seed ([#694]) ([b49a8c9])
- **roadmap:** point the E16 driver at stage D7 and record D6's decisions
  ([#695]) ([ed6e34d])
- **roadmap:** point the E16 driver at stage D6 and record D5's decisions
  ([#691]) ([c1e6335])
- **adr:** garden the workspace-aware MCP tools (1a) into ADR-0025 ([#689])
  ([d972d68])
- **repo:** list ADR-0024 in the AGENTS.md reading map ([f3f1298])
- **roadmap:** point the E16 driver at stage D5 and record D4's decisions
  ([#685]) ([a622a1f])
- **adr:** garden the lint foundation (spec 0) into ADR-0024 ([#683])
  ([8a57f68])
- **roadmap:** point the E16 driver at stage D4 and record D3's decisions
  ([#680]) ([fffde63])
- **roadmap:** record the E16 decisions taken under delegation ([#674])
  ([4a99c6e])
- **roadmap:** design and plan for the lint foundation (spec 0) ([#671])
  ([69670a8])
- **roadmap:** rsdl uses in the MCP review tools, and the follow-up plan
  ([#673]) ([ac60f62])
- **roadmap:** point the E16 driver at stage D3 ([#672]) ([99cb616])
- **roadmap:** re-baseline the catalog descriptor plan against main (E16 D1)
  ([#667]) ([9995826])
- **roadmap:** record the answers to the E16 driver's eleven questions ([#666])
  ([440dfb5])
- **roadmap:** design and plan for the workspace-aware MCP tools ([#664])
  ([fd05240])
- **roadmap:** add the driver for lane E16, the catalog descriptor ([#662])
  ([472c4f8])
- **roadmap:** add the scope brief for the devex and agent tracks ([#656])
  ([29b221a])

### Features

- **ridl-rt:** add the trace-context propagation hook ([fadd91c])
- **ridlc:** mark the crate files, allow the emitter's two clippy lints, and
  gate the list ([54d1ad9])
- **ridlc:** write the generated-file marker and the project header ([10bbe90])
- **ridl-core:** read the codegen header file named in the manifest ([76c4449])
- **ridl-ir:** carry the generated-file marker and header in the codegen request
  ([7ca995c])
- **ridl-rt:** carry the trace context on ReadError::ShortClaim ([7abf9b0]),
  refs [#758]
- **ridl-loopback:** deliver the sender's trace context on claims and
  occurrences ([3e160c0]), refs [#752]
- **ridl-rt:** carry an optional trace context on calls and events ([85bd8da]),
  refs [#752]
- **ridl-sem:** default the response bound of untimed commands and queries
  ([26c7049])
- **ridl-diff:** classify a defaulted RPC bound made explicit as compatible
  ([9acc91d])
- **ridl-sem:** parse response-bound defaults for commands and queries
  ([35cec3f])
- **ridlc:** calibrate the design lints on the evals corpus and garden piece 1b
  ([#738]) ([54a34bf])
- **ridl-sem:** warn on a depth below the contract bound and on an underivable
  depth ([d99f698])
- **ridl-ir:** resolve the declared sizing values into each consumer link
  ([b7485ba])
- **ridl-ir:** carry the declared sizing values in the system IR ([9dd202d])
- **ridl-sem:** read the depth, slots and budget keys on deployments and
  placement lines ([0cc59b8])
- **ridl-ir:** carry the known transport bindings' overheads in the deployment
  section ([e0c4fb0])
- **ridlc:** select a deployment and carry it in every codegen request
  ([e9000ef])
- **ridl-ir:** emit the deployment section from the lowered system ([36ba6fe])
- **ridl-ir:** derive an event ring depth from its timing bounds ([d4e872f])
- **ridl-ir:** add the deployment section to the codegen request schema
  ([2ac4dd0])
- **repo:** give examples/cabin a system and a deployment ([303fbc0])
- **ridl-ir:** tabulate the reservation and the table budget per encoding
  ([f5d8cb4])
- **ridl-ir:** size every request and reply shape, absent with a cause where no
  codec defines it ([c7b17e4])
- **ridl-ir:** carry a size state per encoding on every payload ([3ffca3f])
- **ridlc:** add workspace design lints and metrics ([#712]) ([8ef2f28])
- **ridl-sem:** documentation in the source (spec 2a) ([#703]) ([5964c8f]),
  closes [#529]
- **repo:** add the design eval corpus and task seed ([#707]) ([d694fba])
- **ridlc:** embed the catalog hash in each region of the lowered system (E6.17)
  ([#699]) ([eaeb3a5]), closes 367.
- **ridl:** ridl describe and the catalog descriptor's JSON view (E16.6)
  ([#696]) ([681e666])
- **ridl-descriptor:** the lowering, --emit catalog and the port's catalog check
  (E16.5) ([#692]) ([a8ad508])
- **ridl-descriptor:** the proto3 and FlatBuffers size state per payload (E16.4)
  ([#686]) ([d317c96])
- **ridl-mcp:** rsdl uses in the review tools, and review follow-ups ([#677])
  ([a87599a])
- **ridl-descriptor:** the size context, the type leaves and the string byte
  capacity (E16.3) ([#681]) ([eb36d16])
- lint foundation — named lints, [lints] in ridl.toml, SARIF (spec 0) ([#678])
  ([fe30c4f])
- **ridl-descriptor:** interface numbers and the catalog hash (E16.2) ([#676])
  ([742c0a3]), refs 378., 378.
- **ridl-descriptor:** the catalog descriptor crate, schema and verifier (E16.1)
  ([#669]) ([004ca06]), refs [#377]
- **ridl-mcp:** workspace-aware MCP tools (1a) ([#668]) ([edeec6e])

### Bug Fixes

- **ridl-ir:** keep an unknown enum name an error in the request reader
  ([5adbe70])
- **ridl-ir:** ignore unknown keys in the codegen request reader ([27c53b1])
- **ridl-ir:** refuse every Unicode control and line-separator character in the
  header file ([b63053d])
- **ridl-core:** refuse a control character in the codegen header file
  ([4b1127a])
- **ridl-lsp:** name only the maximum as defaulted on an RPC hover with a
  minimum ([c7d6f47])
- **ridl-sem:** name the default as the source of a filled maximum ([57d42bd])
- **ridl-sem:** state the RPC default in the IR schema and pin its edges
  ([30e06e9])
- **ridl-sem:** name the deployment in the depth warnings and pin the review
  findings ([1e1e953])
- **ridl-ir:** pin the deployment section's behaviour and select by what the
  source declares ([8982c4d])
- **ridlc:** report a dropped deployment's error and pin the selection
  ([f30826d])
- **ridl-ir:** key a route's interface on its name alone ([31a3a75])
- **ridl-ir:** pin the padded scale and treat a zero depth as not derivable
  ([0f72d7f])
- **repo:** align the cabin service line with the formatter and cite the durable
  record ([bbd6f96])
- **ridl-ir:** pin the size states and mark their breaking changes ([02f632e])

### BREAKING CHANGES

- every ReadError::ShortClaim literal, and every pattern
that names its fields without `..`, gains the `trace` field.
- the three send methods of the port traits take one more
argument, and Claim and RawOccurrence have one more field.
- every command and query now carries a response bound in
the IR. An untimed command lapses after 1 s and an untimed query after 3 s
unless [defaults] command_timing or query_timing says otherwise. Catalogs
with untimed commands or queries get a new catalog hash, so a provider and
its clients must be rebuilt together.
- two public structs of `ridlc` gain a field. `CliRun`
gains `usage_error: bool`, which carries the exit-code-2 outcome a bad
`--deployment` value now has instead of an I/O error, and
`WorkspaceOutput` gains `declared_deployments: Vec<String>`, the
deployment names the source declares. Neither struct is
`#[non_exhaustive]`, so a downstream crate that builds either with a
struct literal, or matches one exhaustively, no longer compiles; adding
the field to the literal is the fix. `UnknownDeployment`, also public,
gains `has_system: bool` for the same reason, and `select_deployment`
takes the declared names as a new second argument — both of those
shipped first in this release series, so only the two structs above
affect code written against `v0.5.1`.
- `ridl_descriptor::size` is gone. Its contents are
- a member entry point now loads its workspace. The
root's `[lints]`, `[defaults].timing` and `[imports]` apply, a member
build fails on another member's error, the generated crate of a member
build is named `ridl_generated`, and the lockfile is the root's.
- a generated Client, blocking Client or Publisher bound
to a port attached to a catalog other than the one the face was
generated from, and a serve over such a handler port, now panics. Until
this change such a face read and wrote another interface's slots with
no error. Attach the runtime to the generated CATALOG, or compare
port.catalog() with <Iface as Interface>::CATALOG before binding.

[0.6.0]: https://github.com/driftsys/ridl/compare/v0.5.1...v0.6.0
[4bcb741]: https://github.com/driftsys/ridl/commit/4bcb741
[1c7ff96]: https://github.com/driftsys/ridl/commit/1c7ff96
[782e7d7]: https://github.com/driftsys/ridl/commit/782e7d7
[56dc99c]: https://github.com/driftsys/ridl/commit/56dc99c
[a7550e1]: https://github.com/driftsys/ridl/commit/a7550e1
[92285db]: https://github.com/driftsys/ridl/commit/92285db
[3153736]: https://github.com/driftsys/ridl/commit/3153736
[#754]: https://github.com/driftsys/ridl/issues/754
[881000e]: https://github.com/driftsys/ridl/commit/881000e
[b7bac2b]: https://github.com/driftsys/ridl/commit/b7bac2b
[48a98fc]: https://github.com/driftsys/ridl/commit/48a98fc
[3055c67]: https://github.com/driftsys/ridl/commit/3055c67
[210bcf8]: https://github.com/driftsys/ridl/commit/210bcf8
[2bce411]: https://github.com/driftsys/ridl/commit/2bce411
[4cefe3d]: https://github.com/driftsys/ridl/commit/4cefe3d
[855ff18]: https://github.com/driftsys/ridl/commit/855ff18
[3b63166]: https://github.com/driftsys/ridl/commit/3b63166
[137581c]: https://github.com/driftsys/ridl/commit/137581c
[234b6e2]: https://github.com/driftsys/ridl/commit/234b6e2
[01d0de1]: https://github.com/driftsys/ridl/commit/01d0de1
[2acef73]: https://github.com/driftsys/ridl/commit/2acef73
[#758]: https://github.com/driftsys/ridl/issues/758
[7844947]: https://github.com/driftsys/ridl/commit/7844947
[6398b57]: https://github.com/driftsys/ridl/commit/6398b57
[e8d482e]: https://github.com/driftsys/ridl/commit/e8d482e
[ef59133]: https://github.com/driftsys/ridl/commit/ef59133
[#752]: https://github.com/driftsys/ridl/issues/752
[11c8b6c]: https://github.com/driftsys/ridl/commit/11c8b6c
[c37b8e8]: https://github.com/driftsys/ridl/commit/c37b8e8
[74b3fdf]: https://github.com/driftsys/ridl/commit/74b3fdf
[3ebe67c]: https://github.com/driftsys/ridl/commit/3ebe67c
[b19c227]: https://github.com/driftsys/ridl/commit/b19c227
[4bd57fe]: https://github.com/driftsys/ridl/commit/4bd57fe
[20178c7]: https://github.com/driftsys/ridl/commit/20178c7
[007a72d]: https://github.com/driftsys/ridl/commit/007a72d
[3c446ad]: https://github.com/driftsys/ridl/commit/3c446ad
[55f7ca5]: https://github.com/driftsys/ridl/commit/55f7ca5
[dbd2bd4]: https://github.com/driftsys/ridl/commit/dbd2bd4
[6d3f4d2]: https://github.com/driftsys/ridl/commit/6d3f4d2
[a3d6758]: https://github.com/driftsys/ridl/commit/a3d6758
[cea3440]: https://github.com/driftsys/ridl/commit/cea3440
[e01a573]: https://github.com/driftsys/ridl/commit/e01a573
[a21753c]: https://github.com/driftsys/ridl/commit/a21753c
[abfd11c]: https://github.com/driftsys/ridl/commit/abfd11c
[d69c346]: https://github.com/driftsys/ridl/commit/d69c346
[b965add]: https://github.com/driftsys/ridl/commit/b965add
[836d0ec]: https://github.com/driftsys/ridl/commit/836d0ec
[95ea0c9]: https://github.com/driftsys/ridl/commit/95ea0c9
[e129c08]: https://github.com/driftsys/ridl/commit/e129c08
[bbae978]: https://github.com/driftsys/ridl/commit/bbae978
[765cdf4]: https://github.com/driftsys/ridl/commit/765cdf4
[fa8eb36]: https://github.com/driftsys/ridl/commit/fa8eb36
[52aac58]: https://github.com/driftsys/ridl/commit/52aac58
[#742]: https://github.com/driftsys/ridl/issues/742
[23da72a]: https://github.com/driftsys/ridl/commit/23da72a
[b3b4edc]: https://github.com/driftsys/ridl/commit/b3b4edc
[dad602c]: https://github.com/driftsys/ridl/commit/dad602c
[caba173]: https://github.com/driftsys/ridl/commit/caba173
[8c01bff]: https://github.com/driftsys/ridl/commit/8c01bff
[4dd41c7]: https://github.com/driftsys/ridl/commit/4dd41c7
[fe74aa1]: https://github.com/driftsys/ridl/commit/fe74aa1
[6ef52bf]: https://github.com/driftsys/ridl/commit/6ef52bf
[68647a5]: https://github.com/driftsys/ridl/commit/68647a5
[fc7bfbb]: https://github.com/driftsys/ridl/commit/fc7bfbb
[71614c2]: https://github.com/driftsys/ridl/commit/71614c2
[bd2c62d]: https://github.com/driftsys/ridl/commit/bd2c62d
[ddaf9cc]: https://github.com/driftsys/ridl/commit/ddaf9cc
[07f6410]: https://github.com/driftsys/ridl/commit/07f6410
[c625070]: https://github.com/driftsys/ridl/commit/c625070
[2617c38]: https://github.com/driftsys/ridl/commit/2617c38
[ddd9336]: https://github.com/driftsys/ridl/commit/ddd9336
[43fbd10]: https://github.com/driftsys/ridl/commit/43fbd10
[#722]: https://github.com/driftsys/ridl/issues/722
[fac5abc]: https://github.com/driftsys/ridl/commit/fac5abc
[#721]: https://github.com/driftsys/ridl/issues/721
[112da94]: https://github.com/driftsys/ridl/commit/112da94
[#702]: https://github.com/driftsys/ridl/issues/702
[ebad724]: https://github.com/driftsys/ridl/commit/ebad724
[#698]: https://github.com/driftsys/ridl/issues/698
[b49a8c9]: https://github.com/driftsys/ridl/commit/b49a8c9
[#694]: https://github.com/driftsys/ridl/issues/694
[ed6e34d]: https://github.com/driftsys/ridl/commit/ed6e34d
[#695]: https://github.com/driftsys/ridl/issues/695
[c1e6335]: https://github.com/driftsys/ridl/commit/c1e6335
[#691]: https://github.com/driftsys/ridl/issues/691
[d972d68]: https://github.com/driftsys/ridl/commit/d972d68
[#689]: https://github.com/driftsys/ridl/issues/689
[f3f1298]: https://github.com/driftsys/ridl/commit/f3f1298
[a622a1f]: https://github.com/driftsys/ridl/commit/a622a1f
[#685]: https://github.com/driftsys/ridl/issues/685
[8a57f68]: https://github.com/driftsys/ridl/commit/8a57f68
[#683]: https://github.com/driftsys/ridl/issues/683
[fffde63]: https://github.com/driftsys/ridl/commit/fffde63
[#680]: https://github.com/driftsys/ridl/issues/680
[4a99c6e]: https://github.com/driftsys/ridl/commit/4a99c6e
[#674]: https://github.com/driftsys/ridl/issues/674
[69670a8]: https://github.com/driftsys/ridl/commit/69670a8
[#671]: https://github.com/driftsys/ridl/issues/671
[ac60f62]: https://github.com/driftsys/ridl/commit/ac60f62
[#673]: https://github.com/driftsys/ridl/issues/673
[99cb616]: https://github.com/driftsys/ridl/commit/99cb616
[#672]: https://github.com/driftsys/ridl/issues/672
[9995826]: https://github.com/driftsys/ridl/commit/9995826
[#667]: https://github.com/driftsys/ridl/issues/667
[440dfb5]: https://github.com/driftsys/ridl/commit/440dfb5
[#666]: https://github.com/driftsys/ridl/issues/666
[fd05240]: https://github.com/driftsys/ridl/commit/fd05240
[#664]: https://github.com/driftsys/ridl/issues/664
[472c4f8]: https://github.com/driftsys/ridl/commit/472c4f8
[#662]: https://github.com/driftsys/ridl/issues/662
[29b221a]: https://github.com/driftsys/ridl/commit/29b221a
[#656]: https://github.com/driftsys/ridl/issues/656
[fadd91c]: https://github.com/driftsys/ridl/commit/fadd91c
[54d1ad9]: https://github.com/driftsys/ridl/commit/54d1ad9
[10bbe90]: https://github.com/driftsys/ridl/commit/10bbe90
[76c4449]: https://github.com/driftsys/ridl/commit/76c4449
[7ca995c]: https://github.com/driftsys/ridl/commit/7ca995c
[7abf9b0]: https://github.com/driftsys/ridl/commit/7abf9b0
[3e160c0]: https://github.com/driftsys/ridl/commit/3e160c0
[85bd8da]: https://github.com/driftsys/ridl/commit/85bd8da
[26c7049]: https://github.com/driftsys/ridl/commit/26c7049
[9acc91d]: https://github.com/driftsys/ridl/commit/9acc91d
[35cec3f]: https://github.com/driftsys/ridl/commit/35cec3f
[54a34bf]: https://github.com/driftsys/ridl/commit/54a34bf
[#738]: https://github.com/driftsys/ridl/issues/738
[d99f698]: https://github.com/driftsys/ridl/commit/d99f698
[b7485ba]: https://github.com/driftsys/ridl/commit/b7485ba
[9dd202d]: https://github.com/driftsys/ridl/commit/9dd202d
[0cc59b8]: https://github.com/driftsys/ridl/commit/0cc59b8
[e0c4fb0]: https://github.com/driftsys/ridl/commit/e0c4fb0
[e9000ef]: https://github.com/driftsys/ridl/commit/e9000ef
[36ba6fe]: https://github.com/driftsys/ridl/commit/36ba6fe
[d4e872f]: https://github.com/driftsys/ridl/commit/d4e872f
[2ac4dd0]: https://github.com/driftsys/ridl/commit/2ac4dd0
[303fbc0]: https://github.com/driftsys/ridl/commit/303fbc0
[f5d8cb4]: https://github.com/driftsys/ridl/commit/f5d8cb4
[c7b17e4]: https://github.com/driftsys/ridl/commit/c7b17e4
[3ffca3f]: https://github.com/driftsys/ridl/commit/3ffca3f
[8ef2f28]: https://github.com/driftsys/ridl/commit/8ef2f28
[#712]: https://github.com/driftsys/ridl/issues/712
[5964c8f]: https://github.com/driftsys/ridl/commit/5964c8f
[#703]: https://github.com/driftsys/ridl/issues/703
[#529]: https://github.com/driftsys/ridl/issues/529
[d694fba]: https://github.com/driftsys/ridl/commit/d694fba
[#707]: https://github.com/driftsys/ridl/issues/707
[eaeb3a5]: https://github.com/driftsys/ridl/commit/eaeb3a5
[#699]: https://github.com/driftsys/ridl/issues/699
[681e666]: https://github.com/driftsys/ridl/commit/681e666
[#696]: https://github.com/driftsys/ridl/issues/696
[a8ad508]: https://github.com/driftsys/ridl/commit/a8ad508
[#692]: https://github.com/driftsys/ridl/issues/692
[d317c96]: https://github.com/driftsys/ridl/commit/d317c96
[#686]: https://github.com/driftsys/ridl/issues/686
[a87599a]: https://github.com/driftsys/ridl/commit/a87599a
[#677]: https://github.com/driftsys/ridl/issues/677
[eb36d16]: https://github.com/driftsys/ridl/commit/eb36d16
[#681]: https://github.com/driftsys/ridl/issues/681
[fe30c4f]: https://github.com/driftsys/ridl/commit/fe30c4f
[#678]: https://github.com/driftsys/ridl/issues/678
[742c0a3]: https://github.com/driftsys/ridl/commit/742c0a3
[#676]: https://github.com/driftsys/ridl/issues/676
[004ca06]: https://github.com/driftsys/ridl/commit/004ca06
[#669]: https://github.com/driftsys/ridl/issues/669
[#377]: https://github.com/driftsys/ridl/issues/377
[edeec6e]: https://github.com/driftsys/ridl/commit/edeec6e
[#668]: https://github.com/driftsys/ridl/issues/668
[5adbe70]: https://github.com/driftsys/ridl/commit/5adbe70
[27c53b1]: https://github.com/driftsys/ridl/commit/27c53b1
[b63053d]: https://github.com/driftsys/ridl/commit/b63053d
[4b1127a]: https://github.com/driftsys/ridl/commit/4b1127a
[c7d6f47]: https://github.com/driftsys/ridl/commit/c7d6f47
[57d42bd]: https://github.com/driftsys/ridl/commit/57d42bd
[30e06e9]: https://github.com/driftsys/ridl/commit/30e06e9
[1e1e953]: https://github.com/driftsys/ridl/commit/1e1e953
[8982c4d]: https://github.com/driftsys/ridl/commit/8982c4d
[f30826d]: https://github.com/driftsys/ridl/commit/f30826d
[31a3a75]: https://github.com/driftsys/ridl/commit/31a3a75
[0f72d7f]: https://github.com/driftsys/ridl/commit/0f72d7f
[bbd6f96]: https://github.com/driftsys/ridl/commit/bbd6f96
[02f632e]: https://github.com/driftsys/ridl/commit/02f632e

## [0.5.1] (2026-10-03)

### Bug Fixes

- **family:** enforce payload constraints and initial value validity ([#654])
  ([6c3def2]), closes [#469], 421
  M2 of #172 is fixed; the remaining roll-up items stay open.
- **ridl-fmt:** preserve colliding annotation comments ([#635]) ([0bc48da])
- **ridl-sem:** cache the regex crate's TYPL-220 verdict by pattern text
  ([#621]) ([d534ed2])
- RIDL-149 citation, Spellings field numbers, typl and ridl
  catalogue-to-reference test ([#618]) ([d4a0007]), closes [#456], refs [#561],
  closes [#575], [#561], refs [#575]
- **ridl-lsp:** treat a bare carriage return as a line break ([#622])
  ([f045b8f])
- **ridl:** accept --stdio and --clientProcessId on ridl lsp ([#620])
  ([5df89ac])

### Performance

- **ridl-fmt:** render tuple breaks incrementally ([#651]) ([d9aa42c])
- **ridl-fmt:** index break candidates by physical line ([#640]) ([85a2d01])

### Features

- **ridl-fmt:** complete RIDL and RSDL canonical formatting ([#638]) ([1caf85a])
- **ridl-fmt:** format RIDL interfaces, attributes and services ([#634])
  ([c9c7c0e])
- **ridl-fmt:** apply per-file EditorConfig width and document layout ([#630])
  ([037256d])
- **ridl-fmt:** resolve width options from EditorConfig ([#628]) ([9f0b953])
- **ridl-fmt:** add formatting options and tuple line width ([#626]) ([43debd6])
- **ridl-lsp:** format a document with the ridl fmt engine ([#617]) ([bf389b4])

### Documentation

- **roadmap:** capture prioritized issue backlog ([#655]) ([4a3d470])
- **repo:** design portable typl match patterns ([#597]) ([#615]) ([aeb46c8]),
  refs [#597]
- **ridl-fmt:** design the layout of the ridl and rsdl declarations ([#624])
  ([169dc4c])

[0.5.1]: https://github.com/driftsys/ridl/compare/v0.5.0...v0.5.1
[6c3def2]: https://github.com/driftsys/ridl/commit/6c3def2
[#654]: https://github.com/driftsys/ridl/issues/654
[#469]: https://github.com/driftsys/ridl/issues/469
[0bc48da]: https://github.com/driftsys/ridl/commit/0bc48da
[#635]: https://github.com/driftsys/ridl/issues/635
[d534ed2]: https://github.com/driftsys/ridl/commit/d534ed2
[#621]: https://github.com/driftsys/ridl/issues/621
[d4a0007]: https://github.com/driftsys/ridl/commit/d4a0007
[#618]: https://github.com/driftsys/ridl/issues/618
[#456]: https://github.com/driftsys/ridl/issues/456
[#561]: https://github.com/driftsys/ridl/issues/561
[#575]: https://github.com/driftsys/ridl/issues/575
[f045b8f]: https://github.com/driftsys/ridl/commit/f045b8f
[#622]: https://github.com/driftsys/ridl/issues/622
[5df89ac]: https://github.com/driftsys/ridl/commit/5df89ac
[#620]: https://github.com/driftsys/ridl/issues/620
[d9aa42c]: https://github.com/driftsys/ridl/commit/d9aa42c
[#651]: https://github.com/driftsys/ridl/issues/651
[85a2d01]: https://github.com/driftsys/ridl/commit/85a2d01
[#640]: https://github.com/driftsys/ridl/issues/640
[1caf85a]: https://github.com/driftsys/ridl/commit/1caf85a
[#638]: https://github.com/driftsys/ridl/issues/638
[c9c7c0e]: https://github.com/driftsys/ridl/commit/c9c7c0e
[#634]: https://github.com/driftsys/ridl/issues/634
[037256d]: https://github.com/driftsys/ridl/commit/037256d
[#630]: https://github.com/driftsys/ridl/issues/630
[9f0b953]: https://github.com/driftsys/ridl/commit/9f0b953
[#628]: https://github.com/driftsys/ridl/issues/628
[43debd6]: https://github.com/driftsys/ridl/commit/43debd6
[#626]: https://github.com/driftsys/ridl/issues/626
[bf389b4]: https://github.com/driftsys/ridl/commit/bf389b4
[#617]: https://github.com/driftsys/ridl/issues/617
[4a3d470]: https://github.com/driftsys/ridl/commit/4a3d470
[#655]: https://github.com/driftsys/ridl/issues/655
[aeb46c8]: https://github.com/driftsys/ridl/commit/aeb46c8
[#597]: https://github.com/driftsys/ridl/issues/597
[#615]: https://github.com/driftsys/ridl/issues/615
[169dc4c]: https://github.com/driftsys/ridl/commit/169dc4c
[#624]: https://github.com/driftsys/ridl/issues/624

## [0.5.0] (2026-10-01)

### Features

- **ridl-backend-rust:** refuse two ridl-derived names that one Rust namespace
  cannot hold ([#612]) ([0df98ff]), closes [#449], [#453], [#455]
- **ridl-backend-rust:** rename backend-chosen names a ridl name could reach
  ([#608]) ([b325a38]), closes [#583], [#587], [#588], [#423]
- **ridl-loopback:** add Loopback::attach, a second aggregate on the same store
  ([#593]) ([c3cb412]), refs [#488], [#488], [#488], [#488], [#488]

### Refactoring

- **repo:** run the cabin example over one runtime with long-lived faces
  ([#599]) ([b859634]), closes [#488], [#484]

### Bug Fixes

- **ridl-backend-rust:** name a type hidden by its child package through
  __ridl_package ([#611]) ([02b3401]), closes 416
Part of #424
- **ridl-diff:** classify an appended field breaking unless an old payload stays
  readable ([#609]) ([1efc4e6]), closes [#598]
- **ridl-sem:** refuse a tuple field name declared twice (TYPL-215) ([#606])
  ([623975c]), refs [#449]
- **ridl-backend-flatbuffers:** read an omitted FlatBuffers default as the
  default and give an optional scalar `= null` ([#604]) ([ea92239])
- **ridl-sem:** refuse a match pattern the Rust regex crate cannot compile
  (TYPL-220) ([#601]) ([a776736]), refs [#437], closes [#437], refs [#437],
  [#437], [#437]
- **ridl-ir:** measure Closure.reaches_foreign from Scope.package ([#600])
  ([c624bd2])
- **ridl-ir:** set TypeRef.foreign from the declaring package, not the reference
  text ([#592]) ([255938e]), closes [#586]
- **ridl-sem:** refuse a non-integer enumset bit position (TYPL-219) ([#591])
  ([68e0c57]), closes [#579]
- **ci:** make link-check fail closed on a broken or empty file listing ([#595])
  ([4045f74]), closes 427.

### Documentation

- **repo:** garden the generated-name collision design ([#613]) ([73e37cc])
- **ridl-backend-rust:** design the generated-name collision fix ([#596])
  ([fd87978]), refs [#583], [#587], [#588], [#423], [#449], [#453], [#455],
  [#416], [#424]

### BREAKING CHANGES

- `ridl diff` now exits 1 on a non-optional struct field
appended whose type does not allow the value 0 (a string, bytes, struct,
union, tuple, array or map field, a scalar whose range or step excludes
0, an enum with no zero member, or an unresolved type). Such a diff
exited 0 before. Declare the new field optional to keep it compatible.
- a consumer that calls `view.bytes()` on a generated
FlatBuffers view adds `use ridl_rt::payload::View;`. The `Wire` alias is
removed; a consumer writes `ridl_rt::encoding::FlatBuffers`. A source name
`self_`, `Self_`, `super_` or `crate_` now emits one more `_` (`self__`).
- `ridl check` and `ridl build` now refuse a tuple that
declares the same field name twice, such as `(a : Speed, a : Speed)`.
The generated Rust (E0124) and TypeScript (TS2300) for such a source
already failed to compile, but `ridl build --emit proto`, `--emit
flatbuffers` and `--emit ir-json` succeeded, because those backends
name a tuple's fields by position. Rename one of the two fields.
- the emitted `.fbs` text changes for every optional
scalar or enum field. Code a foreign consumer generates from the schema
reads such a field as an optional value (planus: `Option<T>`), and
reads an old buffer whose field was omitted at 0 as absent rather than
as 0. The bytes this codec writes do not change.

[0.5.0]: https://github.com/driftsys/ridl/compare/v0.4.0...v0.5.0
[0df98ff]: https://github.com/driftsys/ridl/commit/0df98ff
[#612]: https://github.com/driftsys/ridl/issues/612
[#449]: https://github.com/driftsys/ridl/issues/449
[#453]: https://github.com/driftsys/ridl/issues/453
[#455]: https://github.com/driftsys/ridl/issues/455
[b325a38]: https://github.com/driftsys/ridl/commit/b325a38
[#608]: https://github.com/driftsys/ridl/issues/608
[#583]: https://github.com/driftsys/ridl/issues/583
[#587]: https://github.com/driftsys/ridl/issues/587
[#588]: https://github.com/driftsys/ridl/issues/588
[#423]: https://github.com/driftsys/ridl/issues/423
[c3cb412]: https://github.com/driftsys/ridl/commit/c3cb412
[#593]: https://github.com/driftsys/ridl/issues/593
[#488]: https://github.com/driftsys/ridl/issues/488
[b859634]: https://github.com/driftsys/ridl/commit/b859634
[#599]: https://github.com/driftsys/ridl/issues/599
[#484]: https://github.com/driftsys/ridl/issues/484
[02b3401]: https://github.com/driftsys/ridl/commit/02b3401
[#611]: https://github.com/driftsys/ridl/issues/611
[1efc4e6]: https://github.com/driftsys/ridl/commit/1efc4e6
[#609]: https://github.com/driftsys/ridl/issues/609
[#598]: https://github.com/driftsys/ridl/issues/598
[623975c]: https://github.com/driftsys/ridl/commit/623975c
[#606]: https://github.com/driftsys/ridl/issues/606
[ea92239]: https://github.com/driftsys/ridl/commit/ea92239
[#604]: https://github.com/driftsys/ridl/issues/604
[a776736]: https://github.com/driftsys/ridl/commit/a776736
[#601]: https://github.com/driftsys/ridl/issues/601
[#437]: https://github.com/driftsys/ridl/issues/437
[c624bd2]: https://github.com/driftsys/ridl/commit/c624bd2
[#600]: https://github.com/driftsys/ridl/issues/600
[255938e]: https://github.com/driftsys/ridl/commit/255938e
[#592]: https://github.com/driftsys/ridl/issues/592
[#586]: https://github.com/driftsys/ridl/issues/586
[68e0c57]: https://github.com/driftsys/ridl/commit/68e0c57
[#591]: https://github.com/driftsys/ridl/issues/591
[#579]: https://github.com/driftsys/ridl/issues/579
[4045f74]: https://github.com/driftsys/ridl/commit/4045f74
[#595]: https://github.com/driftsys/ridl/issues/595
[73e37cc]: https://github.com/driftsys/ridl/commit/73e37cc
[#613]: https://github.com/driftsys/ridl/issues/613
[fd87978]: https://github.com/driftsys/ridl/commit/fd87978
[#596]: https://github.com/driftsys/ridl/issues/596
[#416]: https://github.com/driftsys/ridl/issues/416
[#424]: https://github.com/driftsys/ridl/issues/424

## [0.4.0] (2026-09-28)

### Refactoring

- **ridl-backend-rust:** split face.rs into submodules and move the fixture's
  regeneration guard ([#574]) ([6f3f446])

### Features

- **ridl-backend-rust:** move the face's fixed and derived methods behind traits
  ([#582]) ([46df3cf])
- **ridl-backend-rust:** emit the blocking client and blocking::serve (E11.21,
  second half) ([#577]) ([1eb0fba])

### Bug Fixes

- **ridl:** warn RIDL-407 on a struct field or union arm inserted or removed
  ([#589]) ([99adfe7]), closes [#533]
- **ridl-sem:** refuse an enumset bit name declared twice (TYPL-218) ([#578])
  ([82b1e43]), closes [#565]
- **ridl-rt:** report an oversized claim with its id so serve can settle it
  ([#585]) ([14a487a]), closes [#569]
- **ridl-backend-rust:** bound the claims one serve poll takes ([#584])
  ([9b98a6a]), closes [#568]
- **ridl-backend-rust:** bind dispatch's decoded argument as __arg ([#581])
  ([b1fae74])
- **ridl-sem:** refuse a union arm name declared twice (TYPL-217) ([#573])
  ([93da335]), closes [#452]
- **ridl-backend-rust:** emit only the bit constants in an enum set's impl
  ([#572]) ([fced988]), closes [#562]

### BREAKING CHANGES

- a consumer of a generated crate adds
`use <crate>::<iface>::prelude::*;` for each interface whose face it uses;
without it every fixed method is E0599. When a member of the interface
shares a fixed name, the consumer writes the trait's path for the face's
method, `<Client<_> as Bind>::new(port)`. The emitted crate needs
`ridl-rt` with the `face` module, which the 0.4.0 release carries.
- the manifest ridl build emits declares
std = ["ridl-rt/std"] in place of std = [], so a consumer that builds
the emitted crate with its default features now links ridl-rt with its
std feature, and one that disables the emitted crate's std has no
blocking module. The generated face gains items and changes none.
- generated enum sets no longer have the associated
const `DECLARED_MASK` or the method `get`. Use `i64::from(set)` to
read the bits. `i64::from` is not a `const fn`, so the bits can no
longer be read in a const context.

[0.4.0]: https://github.com/driftsys/ridl/compare/v0.3.0...v0.4.0
[6f3f446]: https://github.com/driftsys/ridl/commit/6f3f446
[#574]: https://github.com/driftsys/ridl/issues/574
[46df3cf]: https://github.com/driftsys/ridl/commit/46df3cf
[#582]: https://github.com/driftsys/ridl/issues/582
[1eb0fba]: https://github.com/driftsys/ridl/commit/1eb0fba
[#577]: https://github.com/driftsys/ridl/issues/577
[99adfe7]: https://github.com/driftsys/ridl/commit/99adfe7
[#589]: https://github.com/driftsys/ridl/issues/589
[#533]: https://github.com/driftsys/ridl/issues/533
[82b1e43]: https://github.com/driftsys/ridl/commit/82b1e43
[#578]: https://github.com/driftsys/ridl/issues/578
[#565]: https://github.com/driftsys/ridl/issues/565
[14a487a]: https://github.com/driftsys/ridl/commit/14a487a
[#585]: https://github.com/driftsys/ridl/issues/585
[#569]: https://github.com/driftsys/ridl/issues/569
[9b98a6a]: https://github.com/driftsys/ridl/commit/9b98a6a
[#584]: https://github.com/driftsys/ridl/issues/584
[#568]: https://github.com/driftsys/ridl/issues/568
[b1fae74]: https://github.com/driftsys/ridl/commit/b1fae74
[#581]: https://github.com/driftsys/ridl/issues/581
[93da335]: https://github.com/driftsys/ridl/commit/93da335
[#573]: https://github.com/driftsys/ridl/issues/573
[#452]: https://github.com/driftsys/ridl/issues/452
[fced988]: https://github.com/driftsys/ridl/commit/fced988
[#572]: https://github.com/driftsys/ridl/issues/572
[#562]: https://github.com/driftsys/ridl/issues/562

## [0.3.0] (2026-09-27)

### Documentation

- **docs:** archive the bug lanes driver and close the lanes ([#559])
  ([75e7c28])
- **docs:** plan the PascalCase enum variant change ([#556]) ([9841cdf])
- **docs:** design PascalCase enum variants and amend ADR-0016 ([#555])
  ([2eb0e29])
- **docs:** route AGENTS.md reading by task and keep one ADR index ([#547])
  ([adc7bd3])
- **ridl:** align the call sequence scope and the invalid event with the frame
  specification ([#544]) ([2b8b904]), closes [#308], [#309]
- **adr:** amend ADR-0023 and ADR-0021 for the async face, and add the F3 to F5
  plan ([#541]) ([26f590a])
- **docs:** add the async face design note for lane F stage F2 ([#530])
  ([e4507db])
- **docs:** rename the bug lane from F to D ([#524]) ([479f13e])
- **ridl:** state that ridl specifies no Binder layout ([#521]) ([ddd56fd]),
  refs [#516], [#516], [#516], [#516]
- **docs:** add the driver prompt for bug lanes F and Q ([#508]) ([2202639])
- **roadmap:** add lane F, the async face and the runtime substrate ([#505])
  ([f846f4f])

### Bug Fixes

- **ridl-sem:** refuse an enum value name declared twice (TYPL-216) ([#563])
  ([44d4b28]), closes [#554]
- **ridl-sem:** give an unresolved type path a diagnostic code (TYPL-011)
  ([#564]) ([8231aaa]), closes [#543]
- **ridl-backend-rust:** spell enum variants through pascal_case ([#560])
  ([a32f72c])
- **ridl-loopback:** withdraw a forgotten call no handler has claimed ([#557])
  ([5ac7082])
- **ridl-loopback:** store one waker per kind of key and return a dropped
  handler's claims (E11.16) ([#551]) ([c2543c2])
- **repo:** fail book-check when SUMMARY.md names a chapter file that does not
  exist ([#540]) ([cf7dca5]), closes [#201], [#201], [#201], [#201]
- **editors:** retry a failed language client start and restart safely ([#539])
  ([997a770]), closes [#344], refs [#344]
- **ridl-syntax:** bound the depth of an operator chain in an expression
  ([#536]) ([0a7aecb])
- **ridl-sem:** reject a negative default timing bound and code a primitive
  query return ([#537]) ([aaa4010])
- **ridl:** stop the empty --baseline refusal from suggesting a publish into the
  source tree ([#535]) ([a12e9fc]), closes [#340]
- **ridlc:** run the service catalog in ridl_check and the language server
  ([#532]) ([d54da37]), closes [#345], [#386]
- **ridl:** warn at the desk when a struct field or union arm moves ([#527])
  ([2af7cc9]), closes [#335]
- **ridl:** refuse to publish when the RIDL-408 gate cannot resolve the
  published side ([#528]) ([ae0301a])
- **ridl-lsp:** show the workspace load error and load from the opened file
  ([#525]) ([fd0008a]), closes [#384]
- **ridl-backend-rust:** read a never-published signal as Init, not Corrupt
  ([#519]) ([a5e6e1b]), fixes 517., refs [#517]
- **ridl-backend-rust:** compile the FlatBuffers codec for a vector of booleans
  ([#520]) ([7342dc2]), fixes [#518]
- **repo:** make main green again after the 0.2.1 release ([#504]) ([a2a8fbd])

### Features

- **ridl-backend-rust:** emit the async client, the named futures and serve
  (E11.21, first half) ([#566]) ([1604b5c])
- **ridl-rt:** add the correlation table and the composed errors, and move the
  loopback onto them (E11.18) ([#553]) ([eb41a7a])
- **ridl-rt:** add the Wakeable port extension and Transport::Busy (E11.16)
  ([#545]) ([c0fa57c])
- **ridl-rt-conformance:** add the port contract suite as a crate (E11.20)
  ([#531]) ([83214a1])
- **ridl-rt:** add freshness, event loss, budget and deadline helpers (E11.19)
  ([#523]) ([87de8c6]), refs [#513], [#513], [#513], [#513], [#513], [#513],
  [#513]
- **ridl-rt:** add the std feature with block_on and noop_waker (E11.17)
  ([#522]) ([3f2cfb3]), refs [#511]

### BREAKING CHANGES

- Client::<command>, Client::<query> and
- every generated enum variant whose pascal_case differs
from its typl spelling is renamed (A and X2 keep theirs). Code that
names a variant, as in Health::WARN, must use the new spelling,

[0.3.0]: https://github.com/driftsys/ridl/compare/v0.2.1...v0.3.0
[75e7c28]: https://github.com/driftsys/ridl/commit/75e7c28
[#559]: https://github.com/driftsys/ridl/issues/559
[9841cdf]: https://github.com/driftsys/ridl/commit/9841cdf
[#556]: https://github.com/driftsys/ridl/issues/556
[2eb0e29]: https://github.com/driftsys/ridl/commit/2eb0e29
[#555]: https://github.com/driftsys/ridl/issues/555
[adc7bd3]: https://github.com/driftsys/ridl/commit/adc7bd3
[#547]: https://github.com/driftsys/ridl/issues/547
[2b8b904]: https://github.com/driftsys/ridl/commit/2b8b904
[#544]: https://github.com/driftsys/ridl/issues/544
[#308]: https://github.com/driftsys/ridl/issues/308
[#309]: https://github.com/driftsys/ridl/issues/309
[26f590a]: https://github.com/driftsys/ridl/commit/26f590a
[#541]: https://github.com/driftsys/ridl/issues/541
[e4507db]: https://github.com/driftsys/ridl/commit/e4507db
[#530]: https://github.com/driftsys/ridl/issues/530
[479f13e]: https://github.com/driftsys/ridl/commit/479f13e
[#524]: https://github.com/driftsys/ridl/issues/524
[ddd56fd]: https://github.com/driftsys/ridl/commit/ddd56fd
[#521]: https://github.com/driftsys/ridl/issues/521
[#516]: https://github.com/driftsys/ridl/issues/516
[2202639]: https://github.com/driftsys/ridl/commit/2202639
[#508]: https://github.com/driftsys/ridl/issues/508
[f846f4f]: https://github.com/driftsys/ridl/commit/f846f4f
[#505]: https://github.com/driftsys/ridl/issues/505
[44d4b28]: https://github.com/driftsys/ridl/commit/44d4b28
[#563]: https://github.com/driftsys/ridl/issues/563
[#554]: https://github.com/driftsys/ridl/issues/554
[8231aaa]: https://github.com/driftsys/ridl/commit/8231aaa
[#564]: https://github.com/driftsys/ridl/issues/564
[#543]: https://github.com/driftsys/ridl/issues/543
[a32f72c]: https://github.com/driftsys/ridl/commit/a32f72c
[#560]: https://github.com/driftsys/ridl/issues/560
[5ac7082]: https://github.com/driftsys/ridl/commit/5ac7082
[#557]: https://github.com/driftsys/ridl/issues/557
[c2543c2]: https://github.com/driftsys/ridl/commit/c2543c2
[#551]: https://github.com/driftsys/ridl/issues/551
[cf7dca5]: https://github.com/driftsys/ridl/commit/cf7dca5
[#540]: https://github.com/driftsys/ridl/issues/540
[#201]: https://github.com/driftsys/ridl/issues/201
[997a770]: https://github.com/driftsys/ridl/commit/997a770
[#539]: https://github.com/driftsys/ridl/issues/539
[#344]: https://github.com/driftsys/ridl/issues/344
[0a7aecb]: https://github.com/driftsys/ridl/commit/0a7aecb
[#536]: https://github.com/driftsys/ridl/issues/536
[aaa4010]: https://github.com/driftsys/ridl/commit/aaa4010
[#537]: https://github.com/driftsys/ridl/issues/537
[a12e9fc]: https://github.com/driftsys/ridl/commit/a12e9fc
[#535]: https://github.com/driftsys/ridl/issues/535
[#340]: https://github.com/driftsys/ridl/issues/340
[d54da37]: https://github.com/driftsys/ridl/commit/d54da37
[#532]: https://github.com/driftsys/ridl/issues/532
[#345]: https://github.com/driftsys/ridl/issues/345
[#386]: https://github.com/driftsys/ridl/issues/386
[2af7cc9]: https://github.com/driftsys/ridl/commit/2af7cc9
[#527]: https://github.com/driftsys/ridl/issues/527
[#335]: https://github.com/driftsys/ridl/issues/335
[ae0301a]: https://github.com/driftsys/ridl/commit/ae0301a
[#528]: https://github.com/driftsys/ridl/issues/528
[fd0008a]: https://github.com/driftsys/ridl/commit/fd0008a
[#525]: https://github.com/driftsys/ridl/issues/525
[#384]: https://github.com/driftsys/ridl/issues/384
[a5e6e1b]: https://github.com/driftsys/ridl/commit/a5e6e1b
[#519]: https://github.com/driftsys/ridl/issues/519
[#517]: https://github.com/driftsys/ridl/issues/517
[7342dc2]: https://github.com/driftsys/ridl/commit/7342dc2
[#520]: https://github.com/driftsys/ridl/issues/520
[#518]: https://github.com/driftsys/ridl/issues/518
[a2a8fbd]: https://github.com/driftsys/ridl/commit/a2a8fbd
[#504]: https://github.com/driftsys/ridl/issues/504
[1604b5c]: https://github.com/driftsys/ridl/commit/1604b5c
[#566]: https://github.com/driftsys/ridl/issues/566
[eb41a7a]: https://github.com/driftsys/ridl/commit/eb41a7a
[#553]: https://github.com/driftsys/ridl/issues/553
[c0fa57c]: https://github.com/driftsys/ridl/commit/c0fa57c
[#545]: https://github.com/driftsys/ridl/issues/545
[83214a1]: https://github.com/driftsys/ridl/commit/83214a1
[#531]: https://github.com/driftsys/ridl/issues/531
[87de8c6]: https://github.com/driftsys/ridl/commit/87de8c6
[#523]: https://github.com/driftsys/ridl/issues/523
[#513]: https://github.com/driftsys/ridl/issues/513
[3f2cfb3]: https://github.com/driftsys/ridl/commit/3f2cfb3
[#522]: https://github.com/driftsys/ridl/issues/522
[#511]: https://github.com/driftsys/ridl/issues/511

## [0.2.1] (2026-09-23)

### Bug Fixes

- **repo:** stop matching sha256sum's localized message in install-check
  ([#503]) ([e53ee4d])
- **ridlc:** bound plugin response collection ([7886ea5])
- **editors:** rename the extension to ridl-lang, its Marketplace name is taken
  ([#499]) ([43e1cf1])

### Documentation

- **ridlc:** describe plugin response timeout ([591c32c])
- **roadmap:** close the Kotlin Binder runtime scope item ([817e0bb])
- **docs:** add the codegen model design note, lane P stage P2a ([fe3ce8e])
- **adr:** make canonical protobuf JSON the canonical IR encoding ([243dc49])
- **docs:** add the frame specification, story E11.1 ([975fae2])
- **docs:** add the IR stability design note, lane P stage P1a ([6644f82])
- **roadmap:** move the plugin protocol ahead of the remaining codecs and
  TypeScript ([bbae0ed])
- **editors:** lead the vscode README with features, not dev commands ([#500])
  ([b7859fc])
- **docs:** add the lane P driver, the codegen plugin system toward Kotlin
  ([#494]) ([3f0a65d])

### Features

- **repo:** merge lane P codegen plugin system ([7fc417e])
- **ridl-ir:** add the backend contract over the codegen model ([86f5fa6])
- **ridl-ir:** add the lowered codegen model, its schema and its lowering
  ([5eb7f8e])
- **editors:** add RIDL extension icon ([#497]) ([c338f9c])
- **ci:** release ridlc alongside ridl on the editor-v* train ([#495])
  ([2632e1d])

### Refactoring

- **ridl-backend-rust:** read the domain types from the lowered model
  ([8d015e5])

[0.2.1]: https://github.com/driftsys/ridl/compare/v0.2.0...v0.2.1
[e53ee4d]: https://github.com/driftsys/ridl/commit/e53ee4d
[#503]: https://github.com/driftsys/ridl/issues/503
[7886ea5]: https://github.com/driftsys/ridl/commit/7886ea5
[43e1cf1]: https://github.com/driftsys/ridl/commit/43e1cf1
[#499]: https://github.com/driftsys/ridl/issues/499
[591c32c]: https://github.com/driftsys/ridl/commit/591c32c
[817e0bb]: https://github.com/driftsys/ridl/commit/817e0bb
[fe3ce8e]: https://github.com/driftsys/ridl/commit/fe3ce8e
[243dc49]: https://github.com/driftsys/ridl/commit/243dc49
[975fae2]: https://github.com/driftsys/ridl/commit/975fae2
[6644f82]: https://github.com/driftsys/ridl/commit/6644f82
[bbae0ed]: https://github.com/driftsys/ridl/commit/bbae0ed
[b7859fc]: https://github.com/driftsys/ridl/commit/b7859fc
[#500]: https://github.com/driftsys/ridl/issues/500
[3f0a65d]: https://github.com/driftsys/ridl/commit/3f0a65d
[#494]: https://github.com/driftsys/ridl/issues/494
[7fc417e]: https://github.com/driftsys/ridl/commit/7fc417e
[86f5fa6]: https://github.com/driftsys/ridl/commit/86f5fa6
[5eb7f8e]: https://github.com/driftsys/ridl/commit/5eb7f8e
[c338f9c]: https://github.com/driftsys/ridl/commit/c338f9c
[#497]: https://github.com/driftsys/ridl/issues/497
[2632e1d]: https://github.com/driftsys/ridl/commit/2632e1d
[#495]: https://github.com/driftsys/ridl/issues/495
[8d015e5]: https://github.com/driftsys/ridl/commit/8d015e5

## 0.2.0 (2026-09-22)

### Bug Fixes

- **ridl-backend-rust:** send the encoded subslice, and settle
  driftsys/ridl[#448] ([#471]) ([83bcc10]), closes [#448]
- **repo:** clear the whole compat-check build directory each run ([#464])
  ([d36e97c]), fixes 442.
- **ridl-sem:** give a bare string or bytes map key the length default ([#459])
  ([86526be]), closes [#457]
- **ridl-backend-rust:** project struct, tuple and union names to their target
  namespaces ([#451]) ([5b5a0ce])
- **ridl-core:** refuse a package named for one the compiler provides ([#407])
  ([f7882b3]), closes 203.
- **ridl-sem:** report an exact duplicate name before RIDL-149 checks a
  collision ([#406]) ([1d43aa4])
- **ci:** give the git-std install a fallback and a post-install check ([#402])
  ([e3a1071]), closes [#395]
- **repo:** close a fence in link-check only at a fence as long as its opener
  ([#359]) ([a7ac5c8])
- **ridl:** refuse to publish an untombstoned removal or an explicit baseline
  with no snapshot ([#330]) ([2a4a47d]), closes 235. Addresses #315 at the
  interaction level. Pass-2 review debt is #339, [#340], #341 and #342.
- **ridl:** describe a snapshot directory whose snapshots are nested ([#233])
  ([21a41f4]), closes [#230]
- **ridl:** refuse unrecognised IR paths instead of compiling them ([#228])
  ([4cf2a51])
- **repo:** clear three recorded debt items ([#227]) ([0f5a712])
- **ridl-ir:** move the IR's JSON encoding onto pbjson-generated impls ([#226])
  ([4762d28])
- **ridl-ir:** contain the prototext reader behind the crate's tests ([#225])
  ([a31bcd2])
- **ci:** stop the pages deploy being skipped by a skipped ancestor ([#214])
  ([ec96247])
- **ridlc:** emit ridl.std so generated code compiles standalone ([#200])
  ([8daf58d]), refs 190.

* fix(ridl-ir): make the reference-walk depth test
  discriminate per path

The recursion test for referenced_packages used the
  same qualifier
(ridl.std) for a direct reference and for the array-element
  reference
it claimed to exercise, so the array arm's body could be
  deleted
without failing the test. Verified: gutting that arm still
  passed.

Give every recursive path through walk_field_type its own
  distinct
qualifier (array, tuple, map key, map value, stream element) plus
  the
direct and bare-reference cases, and assert the exact expected set
instead
  of contains plus a length check, so a missing arm names itself
in the failure
  output.

Proved the fix discriminates: for each of the five recursive arms,
  temporarily replaced its body with an empty block, ran the test, and
confirmed
  it failed naming exactly the qualifier that arm was
responsible for, then
  restored the arm. All five reproduced the
expected single-qualifier omission.,
  190.

* fix(ridlc): emit ridl.std when the workspace references it

`ridlc
  build` writes each checked package's generated code, but
`ridl.std` is
  deliberately absent from `checked` because it is not a
workspace member. A
  consumer's generated code can still reference it
(for example a duration field
  lowers to `ridl.std.Timestamp`), so the
raw build output did not compile
  (issue #190).

`run_build` now checks, after the per-package emit loop,
  whether any
checked package's IR references `ridl.std` (task 1's, 190.

*
  fix(ridlc): keep ridl.std out of the ir-json emit

`run_build` passed the
  caller's full `emits` slice to the standard package's
`write_emits`, so
  `--emit ir-json` wrote `ridl.std.ir.json`. `ridl baseline`
is that call with
  `&[Emit::IrJson]` and publishes every `.ir.json` it finds, while `ridl diff`
  compiles its current side through `compile_workspace`, which
excludes
  `ridl.std` because the standard package is not a workspace member.
The two
  sides were asymmetric, so `ridl baseline` followed by `ridl diff`
over an
  unedited workspace that names a standard type reported

    breaking
     
  [breaking] decl_removed ridl.std: package ridl.std -> (removed)

and exited 1.
  `ridl check --baseline` did not show it: the desk check reports
ordinal drift
  only, and a whole removed package moves no ordinal.

The standard package is
  version-locked to the compiler binary (ADR-0007
decision 15), so it is not
  part of a workspace's contract snapshot — a
baseline holds the packages the
  workspace declares. Issue #190 is about
generated code failing to compile, and
  a `.ir.json` is not code. The three
code targets keep the emit: `rust`,
  `c-header` (its header already names
`ridl_std_*` typedefs) and `typescript`.
- **typl:** scope ridl.std by an inclusion criterion, drop Vin ([#198])
  ([2ba8690])
- close three ridl/ridlc CLI defects, record ADR-0010 ([#195]) ([fa62c08])
- **adr:** discharge ADR-0008 decision 19 and sweep the document ([#192])
  ([c40f65e])
- **repo:** five small items from the E2/E1 debt triage ([#189]) ([499ec32])
- **repo:** make the local gate and CI the same gate ([#186]) ([75c02c2])
- **ridl-backend-ts:** parenthesise an object literal in a concise arrow body
  ([#185]) ([519ad66]), closes [#177]
- **repo:** make the local gate enforce every member decision 11 names ([#184])
  ([dc8cad0]), closes [#182]
- **ridl-sem:** description-first diagnostics across the RIDL namespace ([#178])
  ([da3d246])
- **backends:** two codegen defects — an internal tuple and a constant
  reference ([#176]) ([af7ef7c]), closes 167

* fix(ridl-sem): a constant
  reference lowers as the referenced value

`ConstDef.value` and a declared init
  carried the written text of a constant
reference instead of the constant's
  value. `ridlc check` exits 0 on

    const SECRET : Tick = 7
    const PUB   
  : Tick = SECRET

and the Rust backend then emits `pub const PUB: Tick =
  Tick(SECRET);`, which
rustc rejects.

The repair belongs at lowering, not in a
  backend, and the IR says why:
`ConstDef.value` is a bare string with no
  discriminator, so `const A : string =
"B"` and `const A : string = B` lower to
  identical IR. No consumer can tell a
value from a reference, and each one
  failed differently — the Rust backend
emitted uncompilable code for a named
  scalar, a wrong value for a string or a
boolean, and `PI.0` for a float; the
  TypeScript backend refused the package
outright with a message about
  `Number.MAX_SAFE_INTEGER`. A backend also holds
one package's IR at a time, so
  it could not resolve an imported constant at
all.

The chain is followed
  through the existing `const_value`, which already serves
the range bounds, the
  `match` patterns and `declared_type_init`: one
resolution, cycle-guarded, and
  correct across packages. A reference that does
not resolve still lowers as the
  written text — the diagnostic for an unknown
name belongs to the
  resolver.

The declared-init path had the same rule in a second
  implementation, and the
two diverged where it was hardest to see: a numeric
  reference resolved, so
`type T : integer [0..100] = SEVEN` was right, while
  `type T : string [1..20] =
GREETING` lowered the *name* as the string value
  and the generated `Default`
returned `"GREETING"`. Both now resolve every
  kind, and the resolved value is
checked against the declared bounds exactly as
  a direct literal is.

Fixing it here fixes both backends from one change,
  which is what the E2 exit
criterion asks of the IR., 170

* fix(backends):
  refuse a tuple-name collision instead of deduplicating it

A tuple generates a
  struct named for the CamelCase of the path that reaches it, and nothing
  upstream keeps two paths from spelling one name:

    internal struct A  { bC
  : (y : Tock) }
    struct AB          { c  : (x : Tick) }

both reach `ABC`,
  and `ridlc check` exits 0. The worklist kept the first
discovery, so the
  second declaration got the first one's shape — a module that
compiles and
  states the wrong contract.

Carrying the inducing declaration's visibility
  made that corner worse rather
than better. With one declaration `internal` and
  the other public — and no
`internal` payload type anywhere, so TYPL-005 has
  nothing to see — first-wins
put a `pub(crate)` struct in a `pub` struct's
  field, and rustc reported
`private_interfaces` on a program that built before.
  Keeping the widest
visibility instead would publish the package-private
  declaration's shape, which
is the defect the previous commit fixed.

Neither
  dedup rule is sound under collision; only rejection is. The refusal is
what
  every other generated-name clash already gets from
- **ridl-sem:** three parser and resolver defects from the E2 close-out ([#174])
  ([ebebaf7])
- **ridl-sem:** apply the visibility rule to interfaces and services ([#168])
  ([8705450]), closes 161

* fix(ridl-sem): ask the resolver which names a
  contract clause binds

Review of the previous commit found the exposure check
  for `require`/
`ensure` clauses re-deriving the contract binding order from
  the syntax
tree. It matched a `SignalDef` anywhere under the enclosing
  interface, whatever the clause kind — but `lower_contracts` builds an
  `ensure` scope
with `signals: &[]` (ridl §13), so an interface signal spelled
  like an
`internal` constant suppressed a diagnostic the resolver binds to
  the
constant. `signal MAX_LEVEL` beside `internal const MAX_LEVEL`
  made
`ensure result > MAX_LEVEL` compile with zero diagnostics while the
  IR
published the clause text naming the package-private constant.

The check
  now runs inside `lower_contracts`, reading `collect_refs`
against the very
  scope `check_contract_expr` was run with, so the binding
order has one
  implementation and this reads its answer instead of
guessing it. `ExprRefs`
  gains `enum_types` — the head of an `Enum.MEMBER`
access is not a read, so
  the observer stubs do not want it, but it is a
package declaration the
  published clause names. Re-deriving a rule that
already has an owner is the
  same shape as the defect this branch fixes, where the rule lived in one place
  and its application in another.

Review also found a twentieth exposure
  position: a collection length
`Bound` is a direct child of the
  `ArrayType`/`MapType` rather than a
`Constraint`, so `[Tick; 1..MAXLEN]` never
  matched the walk while
`string [1..MAXLEN]` did — two structurally identical
  positions with one
flagged and one silent, in the typl layer as well as the
  ridl one. typl
§3.3 says "bounds constants", so this was an
  under-implementation of the
section cited as authority for the init-value
  exclusion. Both node kinds
are now named. There is no practical leak — the
  bound resolves to a value
and the constant's name does not survive into the IR
  — but a table
asserting completeness it does not have is how the next person
  stops
looking, which is what produced #161.

The corpus carries both:
  `exposure.ridl` now holds the signal/constant
collision that separates the two
  clause kinds, with the `require` half
silent and the `ensure` half reporting,
  and a length bound in both the
public interface and the `internal` control.
  The legal-direction unit
fixture gains a clause and a bound so that removing
  the clause-level
visibility guard is observable — it was not
  before.

Recorded rather than fixed: duplicate declarations now report
  the
exposure once per duplicate where the lowering loop consulted
`is_winner`;
  the RIDL-143 branch tests for a `ServiceDef` parent with no
`else`, so a later
  interface-naming position inherits TYPL-005 but not
RIDL-143; and an attribute
  value's constant reference is invisible to the
pass, unreachable today only
  because every attribute key draws
FORM-106/107. ADR-0008's allocation ledger
  needs a ninth entry for
RIDL-143 — issue #169, since a PR-body note is what
  #161 said would not
survive the merge.
- **backends:** TypeScript emits interaction ordinals and tombstones ([#164])
  ([3dc6f30])
- **ridl:** resolve contract names the way the checker does ([#162]) ([516dff0])
- **backends:** internal interfaces map to package-private in both backends
  ([#160]) ([4230fd8])
- **ridl-sem:** skip lowering a nameless interaction member ([#158]) ([0c8f3ab])

### Features

- **repo:** give every crate a version, and publish it to crates.io on a tag
  ([#489]) ([8eb3421])
- **repo:** run the cabin example with just demo ([#483]) ([9069d2c])
- **ridlc:** emit the interaction face from ridl build ([#479]) ([330e962])
- **ridl-backend-rust:** move the generated face onto the FlatBuffers codec
  ([#475]) ([5deab17])
- **ridl-backend-flatbuffers:** root every declaration in a table ([#474])
  ([5f05bdc])
- **ridl-backend-rust:** check the typl constraint beside new in verify ([#468])
  ([80773b8]), closes [#463]
- **ridl-loopback:** the in-process reference runtime ([#466]) ([c5c582c])
- **ridl-backend-rust:** emit the FlatBuffers payload codec ([#465]) ([261724f])
- **ridl-backend-rust:** construct vacuous named scalars infallibly ([0ade5b1])
- **ridl-backend-rust:** refuse a struct or union with no finite FlatBuffers
  bound ([#462]) ([20c5f1e])
- **ridl-ir:** the shared FlatBuffers projection facts and the size bound
  ([#458]) ([196989a])
- **ridl-rt:** lane K stage K3 — the FlatBuffers helpers, the subslice, and
  the proof mechanism ([#461]) ([77c5e59])
- **ridl-backend-rust:** derive the sound traits on the typl surface ([#443])
  ([8e5a552])
- **ridl-backend-rust:** hold the port by value and type each correlation
  ([#439]) ([f9b2904])
- **ridl-backend-rust:** check match patterns under validate-pattern ([#436])
  ([61a6c35])
- **ridl-rt:** implement every port trait for a borrow of a port ([#438])
  ([3fdb631])
- **ridl-backend-rust:** validate enum and enum-set conversion from i64 ([#433])
  ([7c9d9c4])
- **ridl-backend-rust:** make constrained named scalars value objects ([#420])
  ([ddcbe85])
- **ridl-backend-rust:** generate the interaction face over ridl-rt ([#418])
  ([2d26b38])
- **rsdl:** lower the system to the IR, with ridl diff and the book chapter
  ([#417]) ([fe4c44b])
- **ridlc:** emit a compiling crate from --emit rust ([#415]) ([564bc14]),
  closes [#252]
- **ridl-backend-rust:** name the runtime by absolute path, not a generated
  error ([#413]) ([529d93e]), closes [#247]
- **ridl-ir:** add the vacuous-constraint classifier ([#412]) ([d8b7a59]),
  closes [#246]
- **ridl:** number every interface from interfaces.lock and add ridl lock
  ([#391]) ([fdcf2ca])
- **rsdl:** parse and check .rsdl, with editor support ([#388]) ([0504220])
- **ridl-rt:** revise the port and error API before 0.1 ([#351]) ([5f24ea7]),
  refs [#350], [#316]
- **ridl-rt:** add ridl-rt 0.1.0, the runtime library ([#348]) ([91e6b62]), refs
  [#316]
- **repo:** add the MCP server and the editor distribution train ([#327])
  ([2fa924c])
- **ridl-diff:** give a composite body reorder its own category ([#331])
  ([f2efb61])
- **ridl-backend-flatbuffers:** project the typl surface and the ordinals onto
  FlatBuffers ([#303]) ([0199406])
- **repo:** retract the interaction layer and record the runtime architecture
  ([#241]) ([7d539bc])
- **ridl-backend-proto:** project the typl surface and the ordinals onto proto3
  ([#242]) ([1e674fe])
- **ridl:** pin one name transform and reject collisions after it ([#238])
  ([b4c420f])
- **ridl:** a service may carry more than one interface ([#223]) ([89b8604])
- **ridl:** give command and query the RPC bounds ([#221]) ([c560e3d])
- **ridlc:** add the ir-text and ir-binary emits ([#219]) ([9a5eb49])
- **ridl-ir:** render canonical protobuf JSON on every IR surface ([#217])
  ([ef3c9a5])
- **ridl:** the interaction boundary model — retire uxdl, add rxdl ([#204])
  ([ded42ef])
- **ridl-syntax:** rename the provisioned-constant keyword to fixed ([#199])
  ([2513e70])
- **ridlc:** emit TypeScript from `ridlc build --emit` ([#188]) ([a3a4700]),
  refs [#172], driftsys/ridl#172
- **ridl:** ridl test — subset evaluator + property runs (E2.11a) ([#157])
  ([96efb74])
- **backends:** Rust backend — interactions and services (E2 exit criterion)
  ([#156]) ([364dc4b])
- **backends:** TypeScript backend — interactions + services (E2.6b) ([#155])
  ([99fe470])
- **ridl:** baseline-aware desk check (E2.9) ([#153]) ([6e6abe5])
- **ridl-sem:** the ridl lint pass (E2.10a) ([#154]) ([3729961])
- **ridl-sem:** observer-stub lowering (E2.5) ([#152]) ([7b3c831])
- **tools:** ridl diff — breaking/compatible classifier (E2.8b) ([#150])
  ([450f2b9])
- **ridl-sem:** expr subset type checking for require/ensure (E2.4) ([#149])
  ([dfcc83b])
- **ridl-lsp:** LSP + editor support for ridl (E2.10b) ([#151]) ([5266ccb])
- **ridl-sem:** services — grammar, resolution, catalog, IR (E2.13) ([#148])
  ([00e666a])
- **tools:** ridl diff — IR-snapshot compare engine + CLI (E2.8a) ([#146])
  ([62bc8ed])
- **ridl-sem:** timing — validity, defaults, resolved IR (E2.2) ([#147])
  ([469047a])

### Refactoring

- **ridlc:** classify emits exhaustively for the ridl.std filter ([#220])
  ([20fba18])
- **repo:** every crate lives at crates/<crate-name>/ ([#181]) ([4cffb74]), refs
  [#180], [#180], [#180]
- **ridl-core:** declare each diagnostic code once (ADR-0008 d21) ([#175])
  ([6f15e77]), refs #172

* fix(ridl-core): correct three guard claims and
  enforce clippy locally

Review of d6f6c9e found three guard doc comments
  asserting a reach the
guards do not have, and one deliverable ADR-0008
  decision 21 binds that
was missing from the repository.

The "invocable
  exactly once" claim was false. A generated `ALL_CATALOGS`
collides only within
  one module, so a second `diag_codes!` inside a child
module of `diag`
  compiles. The safety outcome held, but through a
different guard than the one
  named: the literal scan caught the injected
code, and it did so structurally
  rather than by luck, because, [#172]
- **ridl-ir:** one walk over every interface shape ([#171]) ([2f8ff9b])

### Documentation

- **docs:** correct four lines the face's move onto the codec made false
  ([#478]) ([9684914])
- **docs:** archive the lane K driver, and close the lane ([#477]) ([26214fd])
- **docs:** finish K1 — the plan's task shape and the driver's stages ([#454])
  ([982c8d8])
- **docs:** the FlatBuffers payload codec design and plan ([#446]) ([a7c8051])
- **docs:** lane K stage K0 — split E11.9, file E11.14 and E11.15, add the
  lane prompt ([#447]) ([e44e885])
- **docs:** archive the face and port ergonomics note ([#440]) ([512a478])
- **docs:** design the face and port ergonomics to settle before E11.9 ([#429])
  ([6fb3456])
- **docs:** add the lane R driver prompt ([#435]) ([0b3e69f])
- **adr:** record the face and port ergonomics decisions ([#432]) ([f6b749e])
- **typl:** correct the value objects plan to the code Task 3 landed ([#431])
  ([3504a90])
- **ridl-rt:** document the traits progressively, and garden lane M ([#419])
  ([b6544fe]), closes [#393]
- **docs:** plan the interaction face MVP ([#411]) ([566f024])
- **typl:** take decision D, so a colliding union arm is refused ([#410])
  ([8746585])
- **docs:** give stage C4 its own driver prompt ([#409]) ([3988701])
- **docs:** record the model substitution while Fable is unavailable ([#408])
  ([25db3a3])
- **ridl:** dispose of every ridl §17 open question ([#401]) ([6d21c59]), refs
  319

* docs(docs): archive the lock design and plan

Lane L's work has landed,
  so its working memory moves to `docs/archive/` with
an entry in the archive
  README naming the durable records it gardened into:
ADR-0015's 2026-09-15
  amendment, ADR-0010's `ridl lock` rows, the ridl
reference §11 and §14.5,
  RIDL-409 to RIDL-412, and the CLI reference.

Every inbound link is repointed,
  and the links inside the two moved files now
reach `docs/wip/` from their new
  directory. Two of the repointed links are in
`docs/ROADMAP.md`, which pull
  request #394 also has open; the two lines are far
from its hunks, and the
  coordination issue records that L5 touched the file., 319

* docs(ridl):
  repair what review pass 1 found

Eight findings, three of them Important.

-
  §17.7 said the catalog descriptor and `ridl describe` had landed. They have
 
  not: Epic 16 is unstarted, `ridlc` has no `catalog` emit and `ridl` has no
 
  `describe`. The record now names the descriptor as specified and scheduled,
  which is what the disposition actually rests on, and the family overview says

   the same.
- Appendix G still defined quarantine as withholding an invalid
  stream element
  and continuing, citing §12.4 — the behaviour §12.4 now
  rules out. The entry is
  restated over both §12.4 and §4.5.
- ADR-0015
  decision 9 still quoted the coherence rule with the group identified
  by the
  interface name, and said the text transplants as it stands, while the
 
  reference now identifies the group by its lock number. Decision 9 carries a
 
  dated amendment, the record's amendment header names it, and "Documents to
 
  amend" carries the row.
- §12.4 gave a result-union element type two opposite
  meanings: a terminal error
  element that closes the stream, and a failure the
  consumer reads past. It now
  says what the element type does record — which
  stratum a failure lands in —
  and puts what the producer does after an
  error element where it belongs, in
  behaviour rather than in the contract.
-
  Appendix F's SOME/IP eventgroups row still called the ridl equivalent
 
  interface-level subscription granularity, which §5.1 contradicts.
- §17.14
  named RIDL-409 for a dropped lock entry; RIDL-409 is for an entry left
 
  behind with no declaration, which is the shape a form switch leaves.
- rxdl
  §11's acquisition/query row now names the same version and the same
 
  reopening observation as ridl §17.10, which owns it.
- Three figures of
  speech removed, against the plain-and-literal prose rule., 319

* docs(docs):
  restate the stream clause in the open-question index

Review pass 2 found the
  family overview's §17 summary still carrying the
framing the previous commit
  removed from the ridl reference's §12.4: that
continuing past a failing
  element is what a result-union element type declares.
What it declares is
  which stratum the failure lands in — with a plain element
type a constraint
  violation ends the call, and a failure declared as data is
Stratum 1, which
  does not., [#319]
- **typl:** take the constraint error from ridl-rt, not from codegen ([#404])
  ([b638e63])
- **docs:** list lane M in the step 1 lanes plan ([#405]) ([d3248a1])
- **ridl-rt:** read an absent EncodedSizes field as unsized, not uncarriable
  ([#403]) ([f3b3b14])
- **docs:** design the interaction face MVP ([#394]) ([a720d6c])
- **typl:** dispose of every open question in typl §17 ([#400]) ([f45ea99]),
  closes 245.
- **typl:** refresh the value-objects plan against the code ([#396]) ([72bb9da])
- **docs:** correct the lane C driver and the lanes plan for drift ([#392])
  ([86e10d7])
- **docs:** drive the interaction-face MVP as lane M ([#390]) ([d2e9d41])
- **ridl-rt:** state the port contracts that the signatures cannot ([#389])
  ([4405950])
- **roadmap:** sequence the lock and the catalog descriptor into step 1 ([#383])
  ([cc00580])
- **rsdl:** plan the rsdl parse, check and lowering, and refile Epic 6 ([#360])
  ([f44d475])
- **docs:** plan the lock file and ridl lock ([#358]) ([389e7f0])
- **adr:** state how the toolchain pin follows the latest stable release
  ([#357]) ([4b11633])
- **docs:** plan ridl-rt 0.1 ([#343]) ([bcb2855]), refs [#316]
- **rsdl:** rewrite the rsdl reference ([#333]) ([ab5e0c6])
- **docs:** design the lock file and ridl lock ([#334]) ([05e3100])
- **docs:** design ridl-rt 0.1 ([#332]) ([052ec5f]), refs [#316], [#308],
  [#309], [#328], [#316], [#328], [#316]
- **docs:** plan the step 1 lanes and write a driver prompt per lane ([#329])
  ([c94191a])
- **docs:** settle D-7's two internal tensions and record the rename consequence
  ([#325]) ([b1c43fa])
- **docs:** plan the catalog descriptor implementation ([#324]) ([ee3c57d])
- **docs:** design the runtime descriptors an engine reads ([#323]) ([fe3e918])
- **adr:** record ADR-0020 and amend the records the re-scope changed ([#312])
  ([52952b3])
- **docs:** record the rsdl rewrite decisions of 2026-09-12 ([#313]) ([0228902])
- **roadmap:** rewrite the roadmap as a two-step forward plan ([#310])
  ([69def56])
- **docs:** archive the superseded working notes and record the re-scope
  ([505914e])
- **docs:** garden the E9.7 working memory into the archive ([#240]) ([e1b55db])
- **adr:** field absence is declared once and realised per target ([#239])
  ([8a5b960])
- **roadmap:** put the canonical-encoding question in front of E4.5 ([#232])
  ([851bf99])
- **docs:** repair a mangled heading and the drift the pbjson move left ([#229])
  ([374bdd7])
- **repo:** close out the E9.1 to E9.6 block ([#224]) ([a90962a])
- **ridl:** state the coherence rule beside the service definition ([#222])
  ([899b8da])
- **adr:** ratify ADR-0014 and ADR-0015, and plan E9.1 to E9.6 ([#215])
  ([3d76965])
- **repo:** add status badges and link the published book ([#216]) ([8fae995])
- **docs:** align the book's front matter with ADR-0012 and the README ([#210])
  ([da5ca78])
- **repo:** bring the README and CONTRIBUTING in line with ADR-0012 ([#209])
  ([7e6c4e5])
- **roadmap:** link ADRs and design notes from prose, leave tables plain
  ([#208]) ([361cac0])
- **roadmap:** fold the wip designs into epics 9 and 10 ([#207]) ([c853c27])
- **rmdl:** cite GRust by author and thesis, not by industrial affiliation
  ([#206]) ([4ab9dd9])
- **docs:** add the language reference section to the book ([#197]) ([6440194])
- **docs:** write the CLI reference page ([#193]) ([886f4d7])
- **docs:** build the book foundation with compiled examples ([#187])
  ([58b404b])
- **repo:** garden epic E2 working memory and sync docs as-built ([#183])
  ([b4f7809]), refs 172

* docs(adr): correct four stale sentences found by
  reviewing the fix

Verification of the correction round on this branch found
  four more stale
sentences in ADR-0008's Status section, three of them written
  by that round.

- The fourth extension claimed the falsifying evidence for its
  own miss
  "again" sat inside the correcting commit. It did not:
 
  crates/ridl-syntax/src/keywords.rs is in no commit of this pull request.
  The
  claim inverted the mechanism, asserting the easy case where the
  document had
  just lived the hard one.
- The CI reading said every run completes "in five to
  eight seconds", which is false for 19 of the 247 runs, one of them by 65
  minutes. The
  duration was never load-bearing; the sentence now carries what
  is, which is that no job starts.
- Two sentences said the retired timing
  characterisation was gone from
  "the repository" when docs/archive/ still
  carries it. Both now name the
  live tree.

The running total moves to
  twenty-two, eight of which were found by
reviewing a correction rather than by
  making one.
- **adr:** sweep ADR-0008 against the shipped repository ([#179]) ([06c3f7a]),
  closes [#169]
- **ridl:** reconcile the reference with the shipped toolchain (E2 close-out)
  ([#173]) ([256bb52]), refs ADR-0008 decisions 1, 16-21, #172

* docs(ridl):
  close review findings on the E2 close-out reconciliation

Two blockers and
  three rulings from the review of fa9b731.

**The deferral of two RIDL-108
  sites rested on a false cost.** The PR body
and issue #172 claimed that
  editing the doc comment on
`ridl-diag-showcase/main/timing.ridl` regenerates
  the IR, Rust and TypeScript
snapshots. It does not: that entry carries error
  diagnostics, so all three
snapshots are one-line placeholders and `grep -rl
  "Equal bounds"` over
`crates/ridlc/tests/snapshots/` returns nothing. Editing
  it regenerates zero
snapshots — confirmed by running the suite, which passes
  with no snapshot
written. With the cost gone the deferral has no basis, so
  both sites are
fixed here: the corpus comment ("the same thing as `@250ms`"
  — the worked
example of RIDL-108 asserting the claim decision 17 retires)
  and the
`RIDL_108` doc comment in `crates/ridl-core/src/diag.rs`. Decision
  17's fix
is now four of four sites in code and text; correcting the ADR's
  own
"those are the only sites" sentence is deferred to a dedicated ADR-sweep
  PR, because ADR-0008's Status makes a whole-document sweep a precondition
  for
editing it.

**The new overview §7 opened with a closed enumeration that
  is false.** It
read "Four namespaces are in play. Two belong to a profile"
  while naming five
languages two sentences later; the specification set carries
  five profile
namespaces — `UXDL-` (uxdl §15), `RMDL-` (rmdl §11) and
  `RSDL-` (rsdl §12)
besides `TYPL-` and `RIDL-`. Restated as one namespace per
  profile, with the
two implemented today distinguished from the three specified
  ahead of their
layers.

**ridl §6.1's tuple clause is wrong, and so is typl
  §11's.** ridl §6.1 said
"tuples of parameters as in typl §11"; typl §11
  said higher profiles use
tuples as "interaction parameters and query returns".
  Verified:
`command setRange(w: (min: Speed, max: Speed))` is, ADR-0008
  decisions 17, [#18], [#172]
- **adr:** E2 close-out amendments — ADR-0008 decisions 16 to 21 ([#165])
  ([b32a171])

### BREAKING CHANGES

- an enum set's inner value is now private; read it with
get().
- generated code no longer exposes the inner field. Read it
with get() or From, and construct with new() or new_unchecked().
- --emit rust writes two additional files in package and
workspace mode. Single-file mode is unchanged.
- `ridlc build --emit c-header` is removed, and generated Rust and
TypeScript no longer carry interfaces, services or the five interaction kinds.

[83bcc10]: https://github.com/driftsys/ridl/commit/83bcc10
[#448]: https://github.com/driftsys/ridl/issues/448
[#471]: https://github.com/driftsys/ridl/issues/471
[d36e97c]: https://github.com/driftsys/ridl/commit/d36e97c
[#464]: https://github.com/driftsys/ridl/issues/464
[86526be]: https://github.com/driftsys/ridl/commit/86526be
[#459]: https://github.com/driftsys/ridl/issues/459
[#457]: https://github.com/driftsys/ridl/issues/457
[5b5a0ce]: https://github.com/driftsys/ridl/commit/5b5a0ce
[#451]: https://github.com/driftsys/ridl/issues/451
[f7882b3]: https://github.com/driftsys/ridl/commit/f7882b3
[#407]: https://github.com/driftsys/ridl/issues/407
[1d43aa4]: https://github.com/driftsys/ridl/commit/1d43aa4
[#406]: https://github.com/driftsys/ridl/issues/406
[e3a1071]: https://github.com/driftsys/ridl/commit/e3a1071
[#402]: https://github.com/driftsys/ridl/issues/402
[#395]: https://github.com/driftsys/ridl/issues/395
[a7ac5c8]: https://github.com/driftsys/ridl/commit/a7ac5c8
[#359]: https://github.com/driftsys/ridl/issues/359
[2a4a47d]: https://github.com/driftsys/ridl/commit/2a4a47d
[#330]: https://github.com/driftsys/ridl/issues/330
[#340]: https://github.com/driftsys/ridl/issues/340
[21a41f4]: https://github.com/driftsys/ridl/commit/21a41f4
[#233]: https://github.com/driftsys/ridl/issues/233
[#230]: https://github.com/driftsys/ridl/issues/230
[4cf2a51]: https://github.com/driftsys/ridl/commit/4cf2a51
[#228]: https://github.com/driftsys/ridl/issues/228
[0f5a712]: https://github.com/driftsys/ridl/commit/0f5a712
[#227]: https://github.com/driftsys/ridl/issues/227
[4762d28]: https://github.com/driftsys/ridl/commit/4762d28
[#226]: https://github.com/driftsys/ridl/issues/226
[a31bcd2]: https://github.com/driftsys/ridl/commit/a31bcd2
[#225]: https://github.com/driftsys/ridl/issues/225
[ec96247]: https://github.com/driftsys/ridl/commit/ec96247
[#214]: https://github.com/driftsys/ridl/issues/214
[8daf58d]: https://github.com/driftsys/ridl/commit/8daf58d
[#200]: https://github.com/driftsys/ridl/issues/200
[2ba8690]: https://github.com/driftsys/ridl/commit/2ba8690
[#198]: https://github.com/driftsys/ridl/issues/198
[fa62c08]: https://github.com/driftsys/ridl/commit/fa62c08
[#195]: https://github.com/driftsys/ridl/issues/195
[c40f65e]: https://github.com/driftsys/ridl/commit/c40f65e
[#192]: https://github.com/driftsys/ridl/issues/192
[499ec32]: https://github.com/driftsys/ridl/commit/499ec32
[#189]: https://github.com/driftsys/ridl/issues/189
[75c02c2]: https://github.com/driftsys/ridl/commit/75c02c2
[#186]: https://github.com/driftsys/ridl/issues/186
[519ad66]: https://github.com/driftsys/ridl/commit/519ad66
[#185]: https://github.com/driftsys/ridl/issues/185
[#177]: https://github.com/driftsys/ridl/issues/177
[dc8cad0]: https://github.com/driftsys/ridl/commit/dc8cad0
[#184]: https://github.com/driftsys/ridl/issues/184
[#182]: https://github.com/driftsys/ridl/issues/182
[da3d246]: https://github.com/driftsys/ridl/commit/da3d246
[#178]: https://github.com/driftsys/ridl/issues/178
[af7ef7c]: https://github.com/driftsys/ridl/commit/af7ef7c
[#176]: https://github.com/driftsys/ridl/issues/176
[ebebaf7]: https://github.com/driftsys/ridl/commit/ebebaf7
[#174]: https://github.com/driftsys/ridl/issues/174
[8705450]: https://github.com/driftsys/ridl/commit/8705450
[#168]: https://github.com/driftsys/ridl/issues/168
[3dc6f30]: https://github.com/driftsys/ridl/commit/3dc6f30
[#164]: https://github.com/driftsys/ridl/issues/164
[516dff0]: https://github.com/driftsys/ridl/commit/516dff0
[#162]: https://github.com/driftsys/ridl/issues/162
[4230fd8]: https://github.com/driftsys/ridl/commit/4230fd8
[#160]: https://github.com/driftsys/ridl/issues/160
[0c8f3ab]: https://github.com/driftsys/ridl/commit/0c8f3ab
[#158]: https://github.com/driftsys/ridl/issues/158
[8eb3421]: https://github.com/driftsys/ridl/commit/8eb3421
[#489]: https://github.com/driftsys/ridl/issues/489
[9069d2c]: https://github.com/driftsys/ridl/commit/9069d2c
[#483]: https://github.com/driftsys/ridl/issues/483
[330e962]: https://github.com/driftsys/ridl/commit/330e962
[#479]: https://github.com/driftsys/ridl/issues/479
[5deab17]: https://github.com/driftsys/ridl/commit/5deab17
[#475]: https://github.com/driftsys/ridl/issues/475
[5f05bdc]: https://github.com/driftsys/ridl/commit/5f05bdc
[#474]: https://github.com/driftsys/ridl/issues/474
[80773b8]: https://github.com/driftsys/ridl/commit/80773b8
[#468]: https://github.com/driftsys/ridl/issues/468
[#463]: https://github.com/driftsys/ridl/issues/463
[c5c582c]: https://github.com/driftsys/ridl/commit/c5c582c
[#466]: https://github.com/driftsys/ridl/issues/466
[261724f]: https://github.com/driftsys/ridl/commit/261724f
[#465]: https://github.com/driftsys/ridl/issues/465
[0ade5b1]: https://github.com/driftsys/ridl/commit/0ade5b1
[20c5f1e]: https://github.com/driftsys/ridl/commit/20c5f1e
[#462]: https://github.com/driftsys/ridl/issues/462
[196989a]: https://github.com/driftsys/ridl/commit/196989a
[#458]: https://github.com/driftsys/ridl/issues/458
[77c5e59]: https://github.com/driftsys/ridl/commit/77c5e59
[#461]: https://github.com/driftsys/ridl/issues/461
[8e5a552]: https://github.com/driftsys/ridl/commit/8e5a552
[#443]: https://github.com/driftsys/ridl/issues/443
[f9b2904]: https://github.com/driftsys/ridl/commit/f9b2904
[#439]: https://github.com/driftsys/ridl/issues/439
[61a6c35]: https://github.com/driftsys/ridl/commit/61a6c35
[#436]: https://github.com/driftsys/ridl/issues/436
[3fdb631]: https://github.com/driftsys/ridl/commit/3fdb631
[#438]: https://github.com/driftsys/ridl/issues/438
[7c9d9c4]: https://github.com/driftsys/ridl/commit/7c9d9c4
[#433]: https://github.com/driftsys/ridl/issues/433
[ddcbe85]: https://github.com/driftsys/ridl/commit/ddcbe85
[#420]: https://github.com/driftsys/ridl/issues/420
[2d26b38]: https://github.com/driftsys/ridl/commit/2d26b38
[#418]: https://github.com/driftsys/ridl/issues/418
[fe4c44b]: https://github.com/driftsys/ridl/commit/fe4c44b
[#417]: https://github.com/driftsys/ridl/issues/417
[564bc14]: https://github.com/driftsys/ridl/commit/564bc14
[#415]: https://github.com/driftsys/ridl/issues/415
[#252]: https://github.com/driftsys/ridl/issues/252
[529d93e]: https://github.com/driftsys/ridl/commit/529d93e
[#413]: https://github.com/driftsys/ridl/issues/413
[#247]: https://github.com/driftsys/ridl/issues/247
[d8b7a59]: https://github.com/driftsys/ridl/commit/d8b7a59
[#412]: https://github.com/driftsys/ridl/issues/412
[#246]: https://github.com/driftsys/ridl/issues/246
[fdcf2ca]: https://github.com/driftsys/ridl/commit/fdcf2ca
[#391]: https://github.com/driftsys/ridl/issues/391
[0504220]: https://github.com/driftsys/ridl/commit/0504220
[#388]: https://github.com/driftsys/ridl/issues/388
[5f24ea7]: https://github.com/driftsys/ridl/commit/5f24ea7
[#351]: https://github.com/driftsys/ridl/issues/351
[#350]: https://github.com/driftsys/ridl/issues/350
[#316]: https://github.com/driftsys/ridl/issues/316
[91e6b62]: https://github.com/driftsys/ridl/commit/91e6b62
[#348]: https://github.com/driftsys/ridl/issues/348
[2fa924c]: https://github.com/driftsys/ridl/commit/2fa924c
[#327]: https://github.com/driftsys/ridl/issues/327
[f2efb61]: https://github.com/driftsys/ridl/commit/f2efb61
[#331]: https://github.com/driftsys/ridl/issues/331
[0199406]: https://github.com/driftsys/ridl/commit/0199406
[#303]: https://github.com/driftsys/ridl/issues/303
[7d539bc]: https://github.com/driftsys/ridl/commit/7d539bc
[#241]: https://github.com/driftsys/ridl/issues/241
[1e674fe]: https://github.com/driftsys/ridl/commit/1e674fe
[#242]: https://github.com/driftsys/ridl/issues/242
[b4c420f]: https://github.com/driftsys/ridl/commit/b4c420f
[#238]: https://github.com/driftsys/ridl/issues/238
[89b8604]: https://github.com/driftsys/ridl/commit/89b8604
[#223]: https://github.com/driftsys/ridl/issues/223
[c560e3d]: https://github.com/driftsys/ridl/commit/c560e3d
[#221]: https://github.com/driftsys/ridl/issues/221
[9a5eb49]: https://github.com/driftsys/ridl/commit/9a5eb49
[#219]: https://github.com/driftsys/ridl/issues/219
[ef3c9a5]: https://github.com/driftsys/ridl/commit/ef3c9a5
[#217]: https://github.com/driftsys/ridl/issues/217
[ded42ef]: https://github.com/driftsys/ridl/commit/ded42ef
[#204]: https://github.com/driftsys/ridl/issues/204
[2513e70]: https://github.com/driftsys/ridl/commit/2513e70
[#199]: https://github.com/driftsys/ridl/issues/199
[a3a4700]: https://github.com/driftsys/ridl/commit/a3a4700
[#188]: https://github.com/driftsys/ridl/issues/188
[#172]: https://github.com/driftsys/ridl/issues/172
[96efb74]: https://github.com/driftsys/ridl/commit/96efb74
[#157]: https://github.com/driftsys/ridl/issues/157
[364dc4b]: https://github.com/driftsys/ridl/commit/364dc4b
[#156]: https://github.com/driftsys/ridl/issues/156
[99fe470]: https://github.com/driftsys/ridl/commit/99fe470
[#155]: https://github.com/driftsys/ridl/issues/155
[6e6abe5]: https://github.com/driftsys/ridl/commit/6e6abe5
[#153]: https://github.com/driftsys/ridl/issues/153
[3729961]: https://github.com/driftsys/ridl/commit/3729961
[#154]: https://github.com/driftsys/ridl/issues/154
[7b3c831]: https://github.com/driftsys/ridl/commit/7b3c831
[#152]: https://github.com/driftsys/ridl/issues/152
[450f2b9]: https://github.com/driftsys/ridl/commit/450f2b9
[#150]: https://github.com/driftsys/ridl/issues/150
[dfcc83b]: https://github.com/driftsys/ridl/commit/dfcc83b
[#149]: https://github.com/driftsys/ridl/issues/149
[5266ccb]: https://github.com/driftsys/ridl/commit/5266ccb
[#151]: https://github.com/driftsys/ridl/issues/151
[00e666a]: https://github.com/driftsys/ridl/commit/00e666a
[#148]: https://github.com/driftsys/ridl/issues/148
[62bc8ed]: https://github.com/driftsys/ridl/commit/62bc8ed
[#146]: https://github.com/driftsys/ridl/issues/146
[469047a]: https://github.com/driftsys/ridl/commit/469047a
[#147]: https://github.com/driftsys/ridl/issues/147
[20fba18]: https://github.com/driftsys/ridl/commit/20fba18
[#220]: https://github.com/driftsys/ridl/issues/220
[4cffb74]: https://github.com/driftsys/ridl/commit/4cffb74
[#181]: https://github.com/driftsys/ridl/issues/181
[#180]: https://github.com/driftsys/ridl/issues/180
[6f15e77]: https://github.com/driftsys/ridl/commit/6f15e77
[#175]: https://github.com/driftsys/ridl/issues/175
[2f8ff9b]: https://github.com/driftsys/ridl/commit/2f8ff9b
[#171]: https://github.com/driftsys/ridl/issues/171
[9684914]: https://github.com/driftsys/ridl/commit/9684914
[#478]: https://github.com/driftsys/ridl/issues/478
[26214fd]: https://github.com/driftsys/ridl/commit/26214fd
[#477]: https://github.com/driftsys/ridl/issues/477
[982c8d8]: https://github.com/driftsys/ridl/commit/982c8d8
[#454]: https://github.com/driftsys/ridl/issues/454
[a7c8051]: https://github.com/driftsys/ridl/commit/a7c8051
[#446]: https://github.com/driftsys/ridl/issues/446
[e44e885]: https://github.com/driftsys/ridl/commit/e44e885
[#447]: https://github.com/driftsys/ridl/issues/447
[512a478]: https://github.com/driftsys/ridl/commit/512a478
[#440]: https://github.com/driftsys/ridl/issues/440
[6fb3456]: https://github.com/driftsys/ridl/commit/6fb3456
[#429]: https://github.com/driftsys/ridl/issues/429
[0b3e69f]: https://github.com/driftsys/ridl/commit/0b3e69f
[#435]: https://github.com/driftsys/ridl/issues/435
[f6b749e]: https://github.com/driftsys/ridl/commit/f6b749e
[#432]: https://github.com/driftsys/ridl/issues/432
[3504a90]: https://github.com/driftsys/ridl/commit/3504a90
[#431]: https://github.com/driftsys/ridl/issues/431
[b6544fe]: https://github.com/driftsys/ridl/commit/b6544fe
[#419]: https://github.com/driftsys/ridl/issues/419
[#393]: https://github.com/driftsys/ridl/issues/393
[566f024]: https://github.com/driftsys/ridl/commit/566f024
[#411]: https://github.com/driftsys/ridl/issues/411
[8746585]: https://github.com/driftsys/ridl/commit/8746585
[#410]: https://github.com/driftsys/ridl/issues/410
[3988701]: https://github.com/driftsys/ridl/commit/3988701
[#409]: https://github.com/driftsys/ridl/issues/409
[25db3a3]: https://github.com/driftsys/ridl/commit/25db3a3
[#408]: https://github.com/driftsys/ridl/issues/408
[6d21c59]: https://github.com/driftsys/ridl/commit/6d21c59
[#401]: https://github.com/driftsys/ridl/issues/401
[#319]: https://github.com/driftsys/ridl/issues/319
[b638e63]: https://github.com/driftsys/ridl/commit/b638e63
[#404]: https://github.com/driftsys/ridl/issues/404
[d3248a1]: https://github.com/driftsys/ridl/commit/d3248a1
[#405]: https://github.com/driftsys/ridl/issues/405
[f3b3b14]: https://github.com/driftsys/ridl/commit/f3b3b14
[#403]: https://github.com/driftsys/ridl/issues/403
[a720d6c]: https://github.com/driftsys/ridl/commit/a720d6c
[#394]: https://github.com/driftsys/ridl/issues/394
[f45ea99]: https://github.com/driftsys/ridl/commit/f45ea99
[#400]: https://github.com/driftsys/ridl/issues/400
[72bb9da]: https://github.com/driftsys/ridl/commit/72bb9da
[#396]: https://github.com/driftsys/ridl/issues/396
[86e10d7]: https://github.com/driftsys/ridl/commit/86e10d7
[#392]: https://github.com/driftsys/ridl/issues/392
[d2e9d41]: https://github.com/driftsys/ridl/commit/d2e9d41
[#390]: https://github.com/driftsys/ridl/issues/390
[4405950]: https://github.com/driftsys/ridl/commit/4405950
[#389]: https://github.com/driftsys/ridl/issues/389
[cc00580]: https://github.com/driftsys/ridl/commit/cc00580
[#383]: https://github.com/driftsys/ridl/issues/383
[f44d475]: https://github.com/driftsys/ridl/commit/f44d475
[#360]: https://github.com/driftsys/ridl/issues/360
[389e7f0]: https://github.com/driftsys/ridl/commit/389e7f0
[#358]: https://github.com/driftsys/ridl/issues/358
[4b11633]: https://github.com/driftsys/ridl/commit/4b11633
[#357]: https://github.com/driftsys/ridl/issues/357
[bcb2855]: https://github.com/driftsys/ridl/commit/bcb2855
[#343]: https://github.com/driftsys/ridl/issues/343
[ab5e0c6]: https://github.com/driftsys/ridl/commit/ab5e0c6
[#333]: https://github.com/driftsys/ridl/issues/333
[05e3100]: https://github.com/driftsys/ridl/commit/05e3100
[#334]: https://github.com/driftsys/ridl/issues/334
[052ec5f]: https://github.com/driftsys/ridl/commit/052ec5f
[#332]: https://github.com/driftsys/ridl/issues/332
[#308]: https://github.com/driftsys/ridl/issues/308
[#309]: https://github.com/driftsys/ridl/issues/309
[#328]: https://github.com/driftsys/ridl/issues/328
[c94191a]: https://github.com/driftsys/ridl/commit/c94191a
[#329]: https://github.com/driftsys/ridl/issues/329
[b1c43fa]: https://github.com/driftsys/ridl/commit/b1c43fa
[#325]: https://github.com/driftsys/ridl/issues/325
[ee3c57d]: https://github.com/driftsys/ridl/commit/ee3c57d
[#324]: https://github.com/driftsys/ridl/issues/324
[fe3e918]: https://github.com/driftsys/ridl/commit/fe3e918
[#323]: https://github.com/driftsys/ridl/issues/323
[52952b3]: https://github.com/driftsys/ridl/commit/52952b3
[#312]: https://github.com/driftsys/ridl/issues/312
[0228902]: https://github.com/driftsys/ridl/commit/0228902
[#313]: https://github.com/driftsys/ridl/issues/313
[69def56]: https://github.com/driftsys/ridl/commit/69def56
[#310]: https://github.com/driftsys/ridl/issues/310
[505914e]: https://github.com/driftsys/ridl/commit/505914e
[e1b55db]: https://github.com/driftsys/ridl/commit/e1b55db
[#240]: https://github.com/driftsys/ridl/issues/240
[8a5b960]: https://github.com/driftsys/ridl/commit/8a5b960
[#239]: https://github.com/driftsys/ridl/issues/239
[851bf99]: https://github.com/driftsys/ridl/commit/851bf99
[#232]: https://github.com/driftsys/ridl/issues/232
[374bdd7]: https://github.com/driftsys/ridl/commit/374bdd7
[#229]: https://github.com/driftsys/ridl/issues/229
[a90962a]: https://github.com/driftsys/ridl/commit/a90962a
[#224]: https://github.com/driftsys/ridl/issues/224
[899b8da]: https://github.com/driftsys/ridl/commit/899b8da
[#222]: https://github.com/driftsys/ridl/issues/222
[3d76965]: https://github.com/driftsys/ridl/commit/3d76965
[#215]: https://github.com/driftsys/ridl/issues/215
[8fae995]: https://github.com/driftsys/ridl/commit/8fae995
[#216]: https://github.com/driftsys/ridl/issues/216
[da5ca78]: https://github.com/driftsys/ridl/commit/da5ca78
[#210]: https://github.com/driftsys/ridl/issues/210
[7e6c4e5]: https://github.com/driftsys/ridl/commit/7e6c4e5
[#209]: https://github.com/driftsys/ridl/issues/209
[361cac0]: https://github.com/driftsys/ridl/commit/361cac0
[#208]: https://github.com/driftsys/ridl/issues/208
[c853c27]: https://github.com/driftsys/ridl/commit/c853c27
[#207]: https://github.com/driftsys/ridl/issues/207
[4ab9dd9]: https://github.com/driftsys/ridl/commit/4ab9dd9
[#206]: https://github.com/driftsys/ridl/issues/206
[6440194]: https://github.com/driftsys/ridl/commit/6440194
[#197]: https://github.com/driftsys/ridl/issues/197
[886f4d7]: https://github.com/driftsys/ridl/commit/886f4d7
[#193]: https://github.com/driftsys/ridl/issues/193
[58b404b]: https://github.com/driftsys/ridl/commit/58b404b
[#187]: https://github.com/driftsys/ridl/issues/187
[b4f7809]: https://github.com/driftsys/ridl/commit/b4f7809
[#183]: https://github.com/driftsys/ridl/issues/183
[06c3f7a]: https://github.com/driftsys/ridl/commit/06c3f7a
[#179]: https://github.com/driftsys/ridl/issues/179
[#169]: https://github.com/driftsys/ridl/issues/169
[256bb52]: https://github.com/driftsys/ridl/commit/256bb52
[#173]: https://github.com/driftsys/ridl/issues/173
[#18]: https://github.com/driftsys/ridl/issues/18
[b32a171]: https://github.com/driftsys/ridl/commit/b32a171
[#165]: https://github.com/driftsys/ridl/issues/165

# Compare the remote types a workspace uses

Status: implemented. Approved by the owner on 2026-12-24. Short design, for one
pull request.

## Why

`ridl diff` compares the packages of a workspace. When only an import pin moves,
the workspace's own packages are equal, and a change inside a remote type is
seen only where a rule was written for it. Seven rules exist, added one at a
time. Each review of one of them found the next gap. Still unreported today, and
breaking for the same change of a local type:

- a struct field removed, renamed, reordered or inserted, and a field retyped
  where the consumer's own snapshot does not show it;
- an enum value or an enum-set flag removed, renamed or renumbered;
- a union arm removed, renamed, retyped or reordered.

Nothing else catches these for the consumer. The catalog hash covers each remote
declaration that an interface reaches, so it changes, but the verdict was not
breaking, so `ridl build` kept the earlier catalog in the compatible list. The
remote package's own `ridl diff` reports the change to its author, not to the
workspace that moves the pin.

## Goal

A change of a remote declaration that a surviving use of the workspace reaches
is breaking exactly when the same change of a local declaration is breaking.

## Not in scope

- Compatible changes stay without a line. A field appended to a remote struct
  still gives `identical`, except where an encoding rule reports it now, or
  where the local rule makes the append breaking because an old payload without
  the field is not legal (driftsys/ridl#598).
- A remote declaration that nothing uses draws no line.
- No new category, no change of the catalog hash, no change of what is required
  when remote evidence is missing.

## Approaches

|               | Approach                                                                                                                         | Trade-off                                                                                                                        |
| ------------- | -------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------- |
| **A, chosen** | Run the existing local comparison on each remote declaration that is reached, and report its breaking lines at the consumer path | One rule for both sides, so no gap is left to find. One line per use of a changed type                                           |
| B             | Write one more remote rule per missing case                                                                                      | Small steps, but this is how the gaps came about                                                                                 |
| C             | Compare the remote packages as if they were local, with their own paths                                                          | Least code and one line per change, but it reports types that nothing uses, and the paths differ from every remote line of today |

The owner chose to compare every used remote type by the local rules
(2026-12-23). The choice of A over C is a proposal.

## Design

1. **What is compared.** The walk in `remote_inline.rs` already visits each
   remote declaration that an old use reaches, with the rule for a surviving use
   and the pairing of renamed interfaces. For each declaration it finds, the
   pass calls `walk::diff_decl` on the old and the new declaration, folds strict
   appends, and classifies with `classify_in`, each side with its own packages.
2. **What is reported.** Each change that classifies breaking, once per consumer
   path, remote declaration, member and category. The path is the consumer path,
   as for every remote line. The values name the remote member, for example
   `dep.types.Reading/unit: ordinal 2` and `dep.types.Reading/unit: ordinal 3`.
3. **What is replaced.** The hand-written comparisons for a changed kind, a
   closed enum and a strict append are removed, because the local comparison
   gives them. Their categories, paths and values stay as they are now, and
   their tests stay unchanged.
4. **What stays separate.** The encoding rules (inline growth, FlatBuffers and
   proto3 widths) and the scalar rule with its direction (a widened limit of a
   value that is only sent is compatible). A scalar is not compared twice.
5. **Changes that are left out.** Documentation, and visibility: a remote
   declaration that becomes `internal` fails the consumer's compile already.
6. **Two lines for one change.** Where a local struct holds the remote type, the
   consumer's own snapshot can already differ and give `constraint_changed` at
   the struct. That line stays. The new line beside it says which remote member
   changed.

## Effect

More comparisons exit 1 after a pin moves, and the affected unit's compatible
catalog history ends. ADR-0029 freezes these verdicts by policy, so this ships
in 0.26.0 with the other stricter verdicts and a release note.

A field or value that a remote package retires with `reserved` is breaking, as
it is locally. That is a known strictness of the local rule, and this design
copies it.

## Done when

- A test takes each kind of declaration and each kind of change, applies it once
  to a local and once to a remote type, and asserts that both are breaking or
  neither is. The test covers each consumer position the walk visits.
- No line appears for a remote type that is not used, for a rename alone, or for
  a pin that moves without a change of a used type.
- The catalog history ends for one case of each kind, and `ridl diff` exits 1.
- ADR-0031 decision 13 states the one rule in place of the list of exceptions,
  and the book no longer names the removed limits.

# ADR-0010: CLI Conventions

## Status

Accepted — 2026-07-27. Scope: the command-line surface of `ridl` and `ridlc` —
exit codes, `--version`, `--help`, and doc-comment parity between the two
binaries' shared flags. Not epic-scoped: it binds the CLI contract for every
future subcommand until superseded, the way ADR-0009 binds the gate. It follows
the ADR-0006 / ADR-0007 / ADR-0008 / ADR-0009 pattern of recording an
agent-taken decision for after-the-fact maintainer review. This PR both records
this ADR and fixes the three defects it rules on, and closes issue
driftsys/ridl#194.

Amended 2026-10-04 by the lint foundation design (spec 0,
[ADR-0024](ADR-0024-lint-registry-and-levels.md)): decision 1 states that a lint
raised to `deny` exits 1 in `ridl check`, `ridl build`, `ridlc check` and
`ridlc build`, and that of the other subcommands only the `ridl lsp` and
`ridl mcp` servers apply lint levels, with no effect on their exit code.

Amended 2026-10-04 (issue driftsys/ridl#708): decision 8, the consequence that
repeats it, and the ADR-0007 entry in References describe the `0.0.0` version as
the state when the ADR was written. [ADR-0007](ADR-0007-e1-execution.md)
decision 14's 2026-09-21 amendment retired the `0.0.0` pin, so each of the three
now carries an amendment note that states what `--version` prints today.

Amended 2026-10-10: decision 1 gained a row for `ridl init` and `ridl new`.

Amended 2026-10-13: decision 1 gained a row for `ridl vendor`.

Amended 2026-10-25: the `ridl lsp` row of decision 1 gained an exit 1 outcome
(issue driftsys/ridl#347). The LSP specification ties the exit code to
`shutdown`, so exit 0 follows `shutdown` then `exit` only; `exit` with no
`shutdown`, and stdin closed after the handshake with no `shutdown`, exit 1.

Amended 2026-10-11 by [ADR-0029](ADR-0029-stability-policy.md): the exit codes,
flags and output shapes of this record are a frozen surface from 0.10.0.
`just freeze-check` checks the flags, the output shapes of `ridl check`, and the
exit codes of `ridl check` only; the exit codes of the other subcommands are
frozen by policy.

Amended 2026-11-11: decision 1 permits history reset after intentional unit
removal, with a note for each dropped unit that held allocated interface
numbers. A snapshot published before the IR recorded the unit follows the
[legacy snapshot rule](../book/cli-reference.md#legacy-snapshots-and-the-publication-gate).

Amended 2026-11-11: decision 1 includes exit 2 when a command report cannot be
written to stdout, and when lock merge renumbering exhausts the available
numbers. `crates/ridl/tests/closed_stdout.rs` and
`crates/ridl/tests/lock_merge.rs` verify these outcomes.

Amended 2026-11-22: a failed write to stderr, such as a closed pipe, is ignored,
so a command returns the exit code it intended instead of panicking with 101.
`crates/ridl/tests/closed_stderr.rs` verifies this for `ridl check`,
`ridl describe` and `ridl fmt`, and `crates/ridlc/tests/closed_stderr.rs` for
`ridlc check`.

Amended 2026-11-11: driftsys/ridl#196 is closed. Decision 6, the Context
paragraph and the Positive and Negative consequences that cite it record the
state on 2026-07-27. `crates/ridl/tests/unreadable_paths.rs` now verifies that
`ridl check`, `ridl build`, `ridl baseline` and `ridl test` name the unreadable
path and its cause. Until driftsys/ridl#1320 was fixed, `ridl baseline` over an
unreadable directory (the root, or an ancestor of the entry) reported an
unreadable baseline-publication marker instead of the directory; it now probes
the entry first. The probes that decide whether a path exists use
`ridl_core::fs_probe`, which returns an error other than "not found" instead of
treating the path as absent.

Amended 2026-11-25 by [ADR-0036](ADR-0036-workspace-toolchain-pins.md): decision
1 gains the four `ridl toolchain` rows and the root release refusal clause.
Their dated construction and tests are recorded under that decision.

Amended 2026-11-25 by [ADR-0036](ADR-0036-workspace-toolchain-pins.md) decision
11: decision 1 states the exit status of a command that hands off to another
release.

Amended 2026-12-26 (issue driftsys/ridl#1577): decision 1's exit 2 includes a
file that the command line names and whose extension is not `.typl`, `.ridl` or
`.rsdl`, in every subcommand that reads source files; `ridl fmt` does not write
it. Before, the file was read as typl, or was ignored inside a package. A
`.rxdl` or `.rmdl` file keeps its earlier treatment, except that `ridl fmt`
refuses it. A `path` or a `ridl_diff` side of `ridl mcp` that names a file with
an extension other than these five, or with none, is a tool error. The
[CLI reference](../book/cli-reference.md#source-file-extensions) states the rule
and what it accepts besides the three extensions.

## Context

Issue driftsys/ridl#194, found while writing the book's CLI reference (PR
driftsys/ridl#193) and confirmed independently by running the binaries, named
three defects:

1. **`ridl fmt` fails open, in two places.** `ridl fmt /nonexistent` exited 0 —
   confirmed on this branch before the fix. Every other subcommand exits 2 on
   the same input. The deeper instance: `collect_source_files`
   (`crates/ridl/src/main.rs`) discarded a directory's `read_dir` error with
   `let Ok(entries) = … else { continue }`, so an unreadable directory reached
   mid-walk was silently treated as zero files. Confirmed before the fix: a tree
   holding one file that would be reformatted exits 1 under `ridl fmt --check`;
   `chmod 000` on the directory holding that file made the same command exit 0,
   with no output on either stream. `ridl fmt --check` is how the CI gate would
   have caught a would-reformat file — a permissions change on the tree it walks
   flipped that gate from failing to passing without saying why.
2. **Neither binary accepted `--version`.** `ridl --version`, `ridl -V`, and
   `ridlc --version` all exited 2 (clap's "unexpected argument" usage error) —
   confirmed before the fix.
3. **`--frozen` had no description under `ridl`.** `ridl check --help` and
   `ridl build --help` rendered the flag with a blank line where its description
   belongs; `ridlc check --help` and `ridlc build --help` rendered the same flag
   with "Verify remote imports against `ridl.lock` without fetching or
   regenerating it (CI mode, ADR-0002 §7)." The flag is forwarded unchanged
   (`crates/ridl/src/main.rs` passes `frozen.into()` straight to the same
   `ridlc` functions), so the two binaries were documenting one flag two ways.

The three are one family: places where the CLI surface diverged from a
convention that was otherwise already in force. This ADR writes that convention
down — the exit-code taxonomy, which clig.dev guidance applies and which does
not, and the fail-closed rule this repository already states for its other
gate-relevant tooling — so a future subcommand can be checked against a recorded
rule instead of house custom, and so defect 1 (the one substantive behavior
change) has a stated reason rather than being read as a stray bug fix.

Review of the first draft of this ADR (before it merged) constructed further
`chmod 000` scenarios beyond the ones issue #194 raised, and found that the
fail-closed property this ADR set out to describe — a message naming the actual
cause, not only exit 2 — holds for fewer subcommands than the first draft
claimed. Decision 6 below is scoped to what that review proved; the two message
defects it found are recorded as issue driftsys/ridl#196 rather than fixed here.

## Decision

1. **The exit-code taxonomy is 0 / 1 / 2. Every subcommand fits it today; before
   this PR, `ridl fmt` had two exceptions to it — a missing path, and an
   unreadable directory reached mid-walk, which issue driftsys/ridl#194 itself
   calls "the serious one," because it is what let `ridl fmt --check` in CI flip
   from failing to passing silently — this ADR names the taxonomy, it does not
   invent it.**

   - **0** — succeeded, or the verdict is affirmative.
   - **1** — a real answer that happens to be negative: a breaking change
     (`ridl diff`), a test or evaluation failure (`ridl test`), a file that
     would be reformatted (`ridl fmt --check`), or a diagnostic error over the
     checked source (`check`, `build`, `baseline`).
   - **2** — the tool could not answer: a missing or unreadable path, a bad
     flag, an I/O failure while reading or writing, or a root release refusal
     (MANI-024, MANI-025 or MANI-026), except a MANI-026 refusal that is handed
     off to another release (the paragraph below).

   A command that hands off to another release (ADR-0036 decision 11) is
   replaced by that release or waits for it, so its exit code and output are the
   selected release's, except for the lines of an automatic install. When the
   hand-off cannot start the release, the command prints
   `error: could not run ridl <version> at <path>: <error>` and exits 2.

   In `ridl check`, `ridl build`, `ridlc check` and `ridlc build`, a lint raised
   to `deny` in `[lints]` is a diagnostic error, so it exits 1. The other
   subcommands of both binaries do not apply lint levels, except the `ridl lsp`
   and `ridl mcp` servers, which apply them to the diagnostics they report and
   have no exit code that depends on them.

   The paragraph above was added on 2026-10-04 (lint foundation design,
   ADR-0024) and is verified by tests, not by the direct construction below:
   `text_deny_exits_1` and `build_fails_on_deny` in `crates/ridl/tests/lints.rs`
   run the `ridl` binary, and `diff_ignores_deny`, `baseline_ignores_deny` and
   `test_ignores_deny` in the same file pin that the other subcommands apply no
   level; `deny_turns_a_lint_into_an_error` and `deny_blocks_build` in
   `crates/ridlc/tests/lint_levels.rs` call `ridlc::run_check` and
   `ridlc::run_build`, and `binary_build_fails_on_deny` in the same file runs
   the `ridlc build` binary.

   Verified by direct construction against the built `ridl` and `ridlc` binaries
   on this branch (2026-07-27), one input per cell, across the eight subcommands
   the two binaries expose today:

   | Subcommand                 | 0                                                                                                                                           | 1                                                                                                                                                                                                                                                                                                                                            | 2                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
   | -------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
   | `ridl check`               | a clean package checks with no diagnostic                                                                                                   | a diagnostic error (`TYPL-104`, min exceeds max)                                                                                                                                                                                                                                                                                             | the given path does not exist, or a baseline problem, named with `--baseline` or found by default (absent, wrongly encoded, unreadable, nested one level too deep, empty when named explicitly, or a snapshot that fails to parse); a JSON or SARIF report write to stdout fails; a root release refusal (MANI-024, MANI-025 or MANI-026)                                                                                                                                                     |
   | `ridl build`               | a clean package builds                                                                                                                      | the same diagnostic error                                                                                                                                                                                                                                                                                                                    | the given path does not exist; a root release refusal (MANI-024, MANI-025 or MANI-026)                                                                                                                                                                                                                                                                                                                                                                                                        |
   | `ridl baseline`            | a clean package publishes                                                                                                                   | a package with a diagnostic error publishes nothing; a replacement that drops an interaction with no `reserved` tombstone is refused (RIDL-408); a provisional interface number (RIDL-411), or a published number the fresh snapshot neither carries nor retires (RIDL-412), except a whole unit removed under `--reset-history`, is refused | the workspace cannot be found, the output directory cannot be read or written, a published `.ir.json` snapshot fails to parse, two published snapshots declare one package, a snapshot-named entry of the output directory cannot be stat'ed, context or history evidence is invalid, historical or current remote evidence does not meet ADR-0031 decision 13, or a transaction marker records an active or interrupted publication; a root release refusal (MANI-024, MANI-025 or MANI-026) |
   | `ridl test`                | every `require` clause evaluates or is a documented skip                                                                                    | a clause whose evaluation faults (`100 / (d - d)`, division by zero)                                                                                                                                                                                                                                                                         | the workspace does not compile, or the path does not exist; a report write to stdout fails; a root release refusal (MANI-024, MANI-025 or MANI-026)                                                                                                                                                                                                                                                                                                                                           |
   | `ridl fmt`                 | nothing under `--check` would change                                                                                                        | a file under `--check` would change, or has a parse error                                                                                                                                                                                                                                                                                    | the path does not exist, or a directory the walk reaches is unreadable (fixed by this PR — see Decision 6); a path that is `vendor/` at the manifest root or lies under it (added 2026-10-13); a root release refusal (MANI-024, MANI-025 or MANI-026)                                                                                                                                                                                                                                        |
   | `ridl diff`                | the two sides are identical or compatible; `--explain <CATEGORY>` also exits 0, printing the classification rule without comparing anything | the change is breaking                                                                                                                                                                                                                                                                                                                       | one side fails to compile, or the path does not exist; a report write to stdout fails; a root release refusal (MANI-024, MANI-025 or MANI-026)                                                                                                                                                                                                                                                                                                                                                |
   | `ridlc check`              | a clean package checks with no diagnostic                                                                                                   | the same diagnostic error                                                                                                                                                                                                                                                                                                                    | the given path does not exist; a root release refusal (MANI-024, MANI-025 or MANI-026)                                                                                                                                                                                                                                                                                                                                                                                                        |
   | `ridlc build`              | a clean package builds                                                                                                                      | the same diagnostic error                                                                                                                                                                                                                                                                                                                    | the given path does not exist; a root release refusal (MANI-024, MANI-025 or MANI-026)                                                                                                                                                                                                                                                                                                                                                                                                        |
   | `ridl lsp`                 | a clean shutdown — the client sends `shutdown` then `exit`                                                                                  | the client sends `exit` with no `shutdown`, or closes stdin after the handshake with no `shutdown`                                                                                                                                                                                                                                           | the transport ends before the `initialize` handshake, or fails for any other reason                                                                                                                                                                                                                                                                                                                                                                                                           |
   | `ridl mcp`                 | a clean shutdown — the host closes stdin after the `initialize` handshake                                                                   |                                                                                                                                                                                                                                                                                                                                              | the Tokio runtime fails to build, or the transport ends before the `initialize` handshake, or a task the SDK runs for the session fails after it                                                                                                                                                                                                                                                                                                                                              |
   | `ridl lock`                | the file is written, or there is nothing to change                                                                                          | a diagnostic error over the source, nothing written: a live entry with no declaration when plain `ridl lock` is asked to allocate (RIDL-409); a malformed lock file, conflict markers included (RIDL-410)                                                                                                                                    | the path is missing or unreadable; a bad flag — `--rename` naming no live entry, or a `NEW` that is not a declaration without an entry; `--retire` naming a still-declared interface; either flag over more than one unit; an I/O failure writing; a report write to stdout fails; a root release refusal (MANI-024, MANI-025 or MANI-026)                                                                                                                                                    |
   | `ridl lock merge`          | the three sides merge clean, and the result is written to OURS                                                                              | entries disagree: OURS is written with git conflict markers of MARKER_SIZE around only the disagreeing entries, and is malformed (RIDL-410) until an author resolves it                                                                                                                                                                      | an input cannot be read or does not parse, or renumbering has no number left (OURS is left as it was); MARKER_SIZE is not a number from 1 up; an I/O failure writing OURS                                                                                                                                                                                                                                                                                                                     |
   | `ridl describe`            | the descriptor was printed                                                                                                                  |                                                                                                                                                                                                                                                                                                                                              | a missing or unreadable path; a file that is not a catalog descriptor; a version this toolchain does not read; a malformed buffer; an I/O failure writing to stdout; a root release refusal (MANI-024, MANI-025 or MANI-026)                                                                                                                                                                                                                                                                  |
   | `ridl init` / `ridl new`   | the files are written                                                                                                                       |                                                                                                                                                                                                                                                                                                                                              | a target file exists, `new` was given an existing path, the path is not a directory, the name is not a legal package name or holds a reserved word, or a `ridl.toml` above or below the package directory would make a manifest inside a unit (MANI-013); nothing is written (added 2026-10-10)                                                                                                                                                                                               |
   | `ridl vendor`              | `vendor/` was written, or there was nothing to change; with `--check`, `vendor/` matches                                                    | a diagnostic error (including MANI-102, MANI-105, MANI-106, MANI-107 and a source error in a remote unit), with `vendor/` left untouched and `ridl.lock` possibly updated; with `--check`, drift (MANI-107, MANI-109, MANI-110), or a unit that `ridl.lock` does not verify (MANI-103, MANI-108)                                             | a missing or unreadable path, a path with no `ridl.toml` at or above it, a bad flag, an I/O failure, or a fetch failure (MANI-101) (added 2026-10-13); a report write to stdout fails; a root release refusal (MANI-024, MANI-025 or MANI-026)                                                                                                                                                                                                                                                |
   | `ridl toolchain install`   | installed binary path printed                                                                                                               |                                                                                                                                                                                                                                                                                                                                              | usage, pin, target, download, integrity, damaged-directory or I/O error                                                                                                                                                                                                                                                                                                                                                                                                                       |
   | `ridl toolchain uninstall` | removed directory printed                                                                                                                   | release not installed                                                                                                                                                                                                                                                                                                                        | invalid or below-floor version, running release, lock or I/O failure                                                                                                                                                                                                                                                                                                                                                                                                                          |
   | `ridl toolchain list`      | inventory printed, also when empty                                                                                                          |                                                                                                                                                                                                                                                                                                                                              | directory read or stdout error                                                                                                                                                                                                                                                                                                                                                                                                                                                                |
   | `ridl toolchain which`     | compatible or unpinned                                                                                                                      | missing or invalid pin                                                                                                                                                                                                                                                                                                                       | missing entry, unreadable or malformed manifest, unsupported installed target, or I/O error                                                                                                                                                                                                                                                                                                                                                                                                   |

   The claim is scoped to these eight, constructed this way, on this date — not
   asserted as a property that holds by design of every subcommand a future PR
   might add. A later subcommand earns a row here when it is added and checked,
   not by inheriting this table. The same discipline applies within a cell. A
   clause added to a cell after 2026-07-27 is not covered by that date: it
   carries its own date and its own verification, constructed the same way as
   the original eight — by direct construction against the built binary. The
   following clauses postdate the original construction:

   - 2026-11-25: root release refusals (MANI-024 through MANI-026) exit 2 before
     command work, except a MANI-026 refusal that a command hands off to another
     release (the exit-2 paragraph above). `crates/ridl/tests/release_pin.rs`
     and `crates/ridlc/tests/release_pin.rs` construct invalid, below-floor and
     incompatible roots against the built binaries, including member entries,
     and assert exclusive refusals and preserved outputs. The fmt tests also
     assert that preflight checks all roots and reports each root once.
   - 2026-11-10: stdout report write failures for `ridl check` JSON and SARIF,
     `ridl test`, `ridl diff`, `ridl lock` and `ridl vendor`, verified in
     `crates/ridl/tests/closed_stdout.rs`;
   - the `ridl baseline` exit-1 cell's `reserved`-tombstone clause, added when
     `ridl baseline` gained the RIDL-408 publication gate, verified via
     `baseline_refuses_to_publish_an_untombstoned_removal` in
     `crates/ridl/tests/baseline_gate.rs`, which asserts the refusal exits 1;
   - the `ridl check` exit-2 cell's empty-baseline clause, added when an
     explicit `--baseline` holding no snapshot became an input error
     (driftsys/ridl#235), verified via
     `an_explicit_baseline_holding_no_snapshot_is_an_input_error` in
     `crates/ridl/tests/baseline_desk.rs`, which asserts the refusal exits 2;
   - the `ridl baseline` exit-1 cell's lock clause, added on 2026-09-15 when
     `ridl baseline` gained the interface level of its gate (lock design §8),
     verified via `baseline_refuses_a_provisional_number` (RIDL-411) and
     `baseline_refuses_a_number_dropped_without_a_retired_entry` (RIDL-412) in
     `crates/ridl/tests/baseline_gate.rs`, each of which asserts the refusal
     exits 1 and the published snapshot stays byte-identical;
   - intentional unit removal and history reset, added on 2026-11-11, verified
     in `crates/ridl/tests/baseline_gate.rs` by
     `a_current_baseline_refuses_a_gone_unit_and_names_history_reset`,
     `resetting_a_current_baseline_publishes_after_a_unit_is_removed`,
     `reset_still_refuses_a_number_lost_in_a_remaining_unit`,
     `reset_still_refuses_a_package_removed_from_a_remaining_unit`,
     `resetting_a_legacy_package_removed_from_a_remaining_unit_prints_a_unit_note`,
     `resetting_after_two_units_are_removed_prints_separate_notes` and
     `reset_with_a_gone_unit_still_refuses_a_provisional_number_without_a_note`;
     the
     [CLI reference](../book/cli-reference.md#baseline-publication-and-recovery)
     owns the recovery procedure. A package removed from a remaining unit still
     refuses under reset when its snapshot records the unit; a snapshot
     published before the IR recorded the unit follows the
     [legacy snapshot rule](../book/cli-reference.md#legacy-snapshots-and-the-publication-gate);
   - the `ridl fmt` exit-2 cell's `vendor/` clause, added on 2026-10-13 when
     `vendor/` became the directory `ridl vendor` writes, verified via
     `fmt_never_touches_vendor` in `crates/ridl/tests/vendor_cli.rs`, which
     asserts that an explicit path that is `vendor/` or lies under it exits 2
     and leaves the vendored file unchanged.

   **`ridl lsp` and `ridl mcp` earned their rows on 2026-09-13, when they were
   added and checked** by `crates/ridl/tests/servers.rs`, which drives both
   outcomes above against the built `ridl` binary. The one exception is the
   session-task failure in the `ridl mcp` row, which cannot be provoked through
   the server: `crates/ridl-mcp` tests its mapping on its own. The 1 column of
   `ridl mcp` is empty: it answers no question that can come back negative and
   serves until its client disconnects, so it has two outcomes. The 1 column of
   `ridl lsp` was empty until 2026-10-25, when it gained the outcome in the
   amendment note at the top of this record.

   **`ridl lsp` gained `--stdio` and `--clientProcessId` on 2026-10-01.** The
   LSP specification (3.17, "Implementation Considerations") recommends that a
   server accept both, and `vscode-languageclient` appends `--stdio` whenever
   the transport is stdio. Until then clap refused the flag with exit 2, so the
   VS Code extension never started its server. Both flags are accepted and
   change nothing: stdio is the only transport, and `initialize` carries the
   client's process id. `--clientProcessId` keeps the specification's spelling,
   because that is what clients send. Any other transport flag (`--pipe`,
   `--socket`) is still refused with exit 2. Checked by
   `ridl_lsp_accepts_the_stdio_flag_an_editor_client_passes`,
   `ridl_lsp_accepts_the_client_process_id_the_lsp_specification_recommends` and
   `ridl_lsp_refuses_a_transport_other_than_stdio` in
   `crates/ridl/tests/servers.rs`.

   **`ridl lock` earned its row on 2026-09-15, when it was added and checked**
   by `crates/ridl/tests/lock_cli.rs`, one test per clause of its three cells
   against the built `ridl` binary: the two exit-0 outcomes
   (`plain_lock_allocates_every_provisional_interface_and_exits_zero`,
   `plain_lock_with_nothing_to_change_exits_zero_and_writes_nothing`), the two
   exit-1 diagnostics
   (`plain_lock_refuses_an_orphan_entry_with_ridl_409_and_writes_nothing`,
   `a_malformed_lock_is_ridl_410_and_nothing_is_written`), and the exit-2 cases
   (`a_missing_path_exits_two`, `a_flag_that_does_not_parse_exits_two`,
   `rename_naming_no_live_entry_exits_two`,
   `rename_to_a_name_that_is_not_an_unentered_declaration_exits_two`,
   `retire_of_a_still_declared_interface_exits_two`,
   `rename_over_more_than_one_unit_exits_two`,
   `an_unwritable_lock_file_exits_two`, which makes the containing directory
   read-only). Each test that must write nothing asserts the lock file
   byte-identical afterwards. `--rename` and `--retire` run with RIDL-409
   present, since they are that diagnostic's fix; any other compile error, in
   any package of the workspace, still exits 1 and writes nothing
   (`rename_with_another_compile_error_exits_one`,
   `a_compile_error_in_one_package_writes_no_package_file`).

   **`ridl lock merge` earned its row on 2026-09-15, when it was added and
   checked** by `crates/ridl/tests/lock_merge.rs` against the built `ridl`
   binary. Exit 0: the five clean rows of the lock design's merge table, each
   run with the two branches swapped (`both_add_one_number_renumbers_theirs`,
   `rename_plus_add_merges_clean`, `the_same_change_on_both_sides_is_kept_once`,
   `both_retire_and_both_re_add_merges_clean`,
   `retire_versus_add_merges_clean`), plus `an_empty_base_reads_as_next_one` and
   `next_is_the_maximum_of_the_three_sides_plus_renumbering`. Exit 1: the three
   conflict rows (`retire_versus_rename_conflicts_on_the_entry`,
   `two_different_renames_conflict`, `a_live_name_on_two_numbers_conflicts`) and
   `a_conflict_marks_only_the_disagreeing_entries_and_is_ridl_410_until_resolved`,
   which also runs `ridl check` over the written file and sees RIDL-410. Exit 2:
   `an_unreadable_input_exits_two` and
   `an_input_that_does_not_parse_exits_two_and_leaves_ours_unchanged` and
   `exhausted_renumbering_exits_two_and_leaves_ours_unchanged`, each asserting
   OURS byte-identical afterwards; a MARKER_SIZE of 0 or a non-number is refused
   by the argument parser before any file is read.
   `the_registered_driver_merges_two_branches_through_git` registers the driver
   in a temporary repository the way the CLI reference documents it and merges
   two branches through git itself.

   **`ridl describe` earned its row on 2026-10-04, when it was added and
   checked** by the six `describe` tests in `crates/ridl/tests/describe_cli.rs`
   against the built `ridl` binary: `describe_prints_the_descriptor_as_json`
   (exit 0), `describe_reports_a_missing_path_with_exit_2`,
   `describe_rejects_a_foreign_file_before_any_read`,
   `describe_rejects_a_truncated_and_a_flipped_descriptor` (a malformed buffer,
   three fixtures: truncated, a root offset past the end, and one byte flipped
   inside the body; the test checks the exit code and the `malformed` cause, not
   which check rejected the buffer, and `crates/ridl-descriptor/tests/verify.rs`
   pins the whole-buffer walk),
   `describe_rejects_a_version_this_toolchain_does_not_read` (a descriptor that
   `ridl_descriptor::finish` writes with the next schema version, because the
   built `ridl` writes only the version it reads), and
   `describe_exits_2_when_the_stdout_reader_has_gone` (a write I/O failure on a
   pipe whose reader has gone). The other four exit-2 tests also check that
   stdout is empty. A missing path and an unreadable path take the same
   read-error path, and every `ridl_descriptor::verify` error takes one exit-2
   path. Its 1 column is empty, as for `ridl lsp` and `ridl mcp`:
   `ridl describe` answers no question that can come back negative — it prints
   the descriptor, or the tool could not answer.

   **`ridl init` and `ridl new` earned a row on 2026-10-10, when they were added
   and checked** by the tests in `crates/ridl/tests/scaffold_cli.rs` against the
   built `ridl` binary. The 0 cell is `new_creates_a_package_that_checks_clean`
   and its workspace and `init` variants. The 2 cell has a test per clause, and
   each asserts exit 2, an empty stdout, the reason text on stderr and the tree
   unchanged: an existing target
   (`new_on_an_existing_path_exits_2_and_changes_nothing`,
   `new_refuses_an_existing_directory_reached_through_a_parent_component`,
   `new_refuses_a_dangling_symlink`,
   `init_with_an_existing_manifest_exits_2_and_writes_nothing`,
   `init_with_an_existing_source_file_exits_2_and_writes_nothing`,
   `workspace_with_an_existing_member_file_exits_2_and_writes_nothing`,
   `workspace_with_an_existing_root_manifest_creates_no_member_directory`); a
   path that is not a directory (`init_refuses_a_missing_directory`,
   `init_refuses_a_file`, `workspace_with_a_file_at_the_member_path_exits_2`);
   an illegal or reserved name (`an_illegal_basename_exits_2_and_asks_for_name`,
   `an_illegal_name_flag_exits_2_and_writes_nothing`,
   `a_reserved_word_basename_exits_2_and_asks_for_name`,
   `a_reserved_word_name_flag_exits_2_and_writes_nothing`); and a manifest that
   would make MANI-013
   (`init_inside_an_existing_unit_exits_2_and_writes_nothing`,
   `init_several_levels_below_a_unit_exits_2`,
   `new_inside_an_existing_workspace_exits_2_and_writes_nothing`,
   `the_search_for_an_enclosing_unit_does_not_stop_at_a_git_directory`,
   `the_search_for_an_enclosing_unit_follows_a_symlink`,
   `init_over_a_directory_that_holds_a_manifest_below_it_exits_2`). The removal
   of a partly written scaffold after an I/O failure is pinned by
   `a_failed_write_removes_what_this_command_created`, which makes the workspace
   root read-only and asserts the tree unchanged. The 1 column is empty: both
   commands write files or could not answer.

   **`ridl vendor` earned a row on 2026-10-13, when it was added and checked**
   by the tests in `crates/ridl/tests/vendor_cli.rs` against the built `ridl`
   binary. The 0 cell is `vendor_writes_the_units_and_is_idempotent` (written,
   then nothing to change), `vendor_with_nothing_to_vendor_creates_no_directory`
   and the first assertion of
   `vendor_check_reports_drift_without_network_or_writes` (`--check` on a
   matching directory, with an empty stderr). The 1 cell is
   `vendor_writes_nothing_on_an_error` (a source error in a remote unit and an
   error in the consumer, each leaving `vendor/` as it was and `ridl.lock`
   pinning the newly fetched unit), the drift assertions of the `--check` test
   (MANI-107, MANI-109 and MANI-110),
   `vendor_check_on_an_unpinned_unit_is_mani_103` and
   `vendor_check_reports_a_broken_manifest`. The 2 cell is
   `vendor_on_a_missing_path_exits_2`, `vendor_check_on_a_missing_path_exits_2`,
   `vendor_without_a_manifest_exits_2`,
   `vendor_check_without_a_manifest_exits_2` and the fetch-failure assertion of
   `vendor_writes_nothing_on_an_error` (MANI-101). `ridl vendor` applies no
   `[lints]` levels, as `ridl lock` does (ADR-0024 decision 8).

   **`ridl toolchain install`, `list`, `which` and `uninstall` earned their rows
   on 2026-11-25**, verified against the built binary by
   `toolchain_cli_streams_and_exit_codes` and
   `toolchain_uninstall_cli_streams_and_exit_codes` in
   `crates/ridl/tests/toolchain.rs`. Install returns 0 with the installed path
   for a completed release and 2 for absent or invalid pins, invalid releases
   and unsupported input. List returns 0 for empty inventory and for complete
   and damaged entries. Which returns 0 with a selected path, 1 for missing or
   invalid pins, and 2 for missing paths or malformed manifests. The same test
   checks stdout and stderr in text and JSON modes.
   `toolchain_cli_unreadable_inputs_and_broken_stdout_exit_two` covers I/O and
   output failures.

2. **The clig.dev guidance that applies, quoted rather than paraphrased:**

   - "Return zero exit code on success, non-zero on failure. Exit codes are how
     scripts determine whether a program succeeded or failed, so you should
     report this correctly. Map the non-zero exit codes to the most important
     failure modes." Met exactly by the rows where non-zero really does mean the
     run failed: every subcommand's exit-2 column, the diagnostic-error exit-1
     cells of `check`, `build`, `baseline`, `ridlc check`, and `ridlc build`,
     and `ridl fmt`'s parse-error exit 1 (D1's table: "a file under `--check`
     would change, **or has a parse error**") — a file that does not parse is a
     failure in the ordinary sense, not a verdict. It is not met, and is not
     meant to be, by `ridl diff`'s breaking-change exit 1, `ridl fmt --check`'s
     would-reformat exit 1 specifically, or `ridl test`'s evaluation-fault exit
     1 — those three ran to completion and answered a question correctly;
     Decision 4 is where that distinction is made, and this bullet does not
     repeat it. Decision 1's two-way split of non-zero (1 = a real negative
     answer, 2 = the tool could not answer) is this repository's answer to the
     instruction to map non-zero exit codes to failure modes.
   - "Display help when passed `-h` or `--help` flags." Already true on both
     binaries before this PR (clap's derived default). The version guidance is
     two separate entries in clig's flag table: "`--version`: Version." and
     "`-v`: This can often mean either verbose or version. You might want to use
     `-d` for verbose and this for version, or for nothing to avoid confusion."
     `--version` did not work before this PR; Decision 7 adds it. Decision 3
     covers the short-form question clig hedges on rather than settles.
   - "Send output to `stdout`. The primary output for your command should go to
     `stdout`. Anything that is machine readable should also go to `stdout`—this
     is where piping sends things by default." `ridl diff`'s report
     (`render_text`/`render_json`) and `ridl test`'s report print to stdout.
     `ridl fmt`'s output is the rewritten file itself, written to disk rather
     than printed — the flag this bullet does not cover, since `ridl fmt` has no
     report to pipe.
   - "Send messaging to `stderr`. Log messages, errors, and so on should all be
     sent to `stderr`." Every diagnostic renderer in both binaries (`finish`,
     `render`) writes to stderr; every hand-written `error: …` line in this ADR
     and in the fixed code goes through `eprintln!`.
   - "Be consistent across subcommands. Use the same flag names for the same
     things, have similar output formatting, etc." `--frozen` is now spelled and
     documented identically across both binaries (Decision 7). `--out-dir` and
     `--emit` are spelled and typed identically between `ridl build` and
     `ridlc build`, but only `ridlc build --help` renders a description for
     either — `ridl build --help` shows both with no text, the same defect class
     `--frozen` had, three flags wide and not closed by this PR. `path` is the
     positional argument's name in both binaries' `check` and `build`,
     documented under `ridlc` ("The `.typl` file, package directory, or
     workspace root") and undocumented under `ridl`.

3. **`--version` gained the short form `-V`, which is not the flag clig hedges
   on.** clig's own guidance on a version short flag is ambivalent, not silent:
   "`-v`: This can often mean either verbose or version. You might want to use
   `-d` for verbose and this for version, or for nothing to avoid confusion."
   clap's `#[command(version)]` derives the _uppercase_ `-V`, not the lowercase
   `-v` that guidance is about, so the ambiguity it warns of — colliding with a
   verbose flag — never arises here; neither binary has a `-v`. `-V` was kept
   because issue driftsys/ridl#194 explicitly asked that `ridl -V` work, and
   suppressing a clap default would take extra code for nothing it would
   prevent.

4. **clig treats exit status as binary success/failure and says nothing about a
   multi-valued verdict.** It does not sanction the `diff(1)`/`grep(1)` reading,
   where a specific non-zero code is itself part of the answer rather than a
   report that the tool failed. `ridl diff`'s exit 1 (breaking),
   `ridl fmt --check`'s exit 1 (would reformat), and `ridl test`'s exit 1 (a
   clause failed to evaluate) all rest on that external precedent, not on clig —
   clig is silent here, not permissive. A script author who assumes clig's
   binary framing (non-zero always means "went wrong") and does not read the
   tool's own documentation will misread a `ridl diff` exit 1 as a crash; the
   tools' own `--help` and this ADR are what correct that, clig is not.

5. **ADR-0008 decision 9 already fixed `ridl diff`'s 0/1/2 as a stability
   contract — "plumbing-grade stability: stable flags, machine-readable output,
   and the defined exit codes 0 = compatible, 1 = breaking, 2 = error … the same
   contract class as `ridlc --frozen`." That decision stands; this ADR
   generalises the taxonomy it named around it, rather than reopening it.**
   Nothing here changes `ridl diff`'s contract, nor `ridlc --frozen`'s: decision
   9 names `ridlc --frozen` as that contract class's _reference exemplar_ — the
   thing `ridl diff` is compared to — so `ridlc --frozen`'s own behavior (ADR-
   0002 §7's CI mode: no fetch, no lockfile write, `MANI-103` on a missing lock)
   already carries the same plumbing-grade stability decision 9 grants
   `ridl diff`, independent of anything recorded here. What this ADR adds no
   guarantee to is the rest of the taxonomy: `ridl check`, `build`, `baseline`,
   `test`, and `fmt`, and `ridlc check`'s and `ridlc build`'s ordinary
   (non-`--frozen`) 0/1/2 behavior, follow the shape Decision 1's table records
   as current, verified fact, not as a stability contract — a future PR changing
   what `ridl test`'s exit 1 covers would not be breaking a contract the way
   changing `ridl diff`'s, or `ridlc --frozen`'s, would.

6. **Of the eight subcommands, only `ridl fmt` (fixed by this PR) reliably names
   both the actual unreadable path and the reason; `ridl diff` does so only for
   its own top-level argument; the other six report a wrong cause or none —
   recorded as issue driftsys/ridl#196, not fixed here.**

   Verified by constructing two `chmod 000` scenarios against the built binaries
   and running all eight subcommands against each: (a) the workspace root
   itself, which contains `ridl.toml`, made unreadable; (b) a subdirectory
   nested inside an otherwise-readable workspace made unreadable.

   - `ridl fmt` reports the actual unreadable directory and the OS error in both
     scenarios: `error: cannot read <dir>: <err>`. This is the fix this PR makes
     (below).
   - `ridl diff` does the same, but only when the unreadable directory is the
     argument passed to it directly. Its own `ir_json_files`/`snapshot_files`
     reader (`crates/ridl/src/main.rs`) calls `read_dir` on that argument before
     ever consulting the compiler, so scenario (a) reports
     `error: cannot read the snapshot directory <dir>: <err>`. When the
     unreadable directory is instead nested inside a diff argument that is
     itself readable (scenario b), `ridl diff` falls through to
     `ridlc::compile_workspace`, the same as the six subcommands below, and
     inherits their limitation: the message names the top-level argument, not
     the subdirectory that actually failed.
   - `ridl check`, `ridlc check`, `ridl build`, `ridlc build`, and
     `ridl baseline` all reach `ridl_core::load_workspace` or
     `ridlc::compile_workspace`, and their own error handling adds no path. In
     scenario (a) all five report
     `` error: no `ridl.toml` found at or above `<path>` `` — exit 2 is right,
     the cause is wrong: `ridl_core::find_root` (named `find_manifest_root` when
     this record was written) cannot distinguish "no manifest here" from "cannot
     read this directory to look for one," and reports the former
     unconditionally. In scenario (b) all five report a bare
     `error: Permission denied (os error 13)`, naming no path at all.
   - `ridl test` reaches `ridlc::compile_workspace` the same way and wraps
     whatever error it gets with the top-level path it was given
     (`error: <path>: <err>`). In scenario (a) that only prepends its own path
     in front of the same wrong "no `ridl.toml` found" cause the five above
     report; in scenario (b) it names _a_ path — the workspace root — but not
     the subdirectory that actually failed, the same partial defect
     `ridl diff`'s compile-fallthrough has.

   So the fail-closed property Decision 1's table records — exit 2 on a path
   that cannot be read — holds across all eight. The stronger property this
   decision set out to describe, a message naming the actual cause, holds fully
   only for `ridl fmt`, holds for `ridl diff` only on its own top-level
   argument, is wrong for the other six in scenario (a), and in scenario (b) is
   either absent (`ridl check`, `ridlc check`, `ridl build`, `ridlc build`,
   `ridl baseline`) or present but pointing at the wrong path (`ridl test`,
   which names the workspace root rather than the subdirectory that actually
   failed). Those two message defects are real product defects the review of
   this ADR's first draft surfaced, not documentation scope, and are not closed
   by this PR: tracked as issue driftsys/ridl#196.

   `ridl fmt` itself is fixed here. `collect_source_files`'s walk stack popped a
   directory, called `std::fs::read_dir`, and on failure — a missing top-level
   path or an unreadable directory reached mid-walk — silently treated the
   failure as an empty listing rather than reporting it (issue
   driftsys/ridl#194). It now returns
   `Result<Vec<PathBuf>, (PathBuf, io::Error)>`, propagating the first
   `read_dir` failure with the directory it failed on; `run_fmt` turns that into
   `error: cannot read <dir>: <err>` and exit 2. One code path fixes both
   symptoms issue #194 named, because a missing top-level path and an unreadable
   subdirectory are the same failure — `read_dir` erroring — reached by two
   different callers of the same walk. Regression tests:
   `crates/ridl/tests/facade.rs`'s `fmt_on_a_missing_path_exits_two` and
   `fmt_on_an_unreadable_subdirectory_exits_two`, both confirmed to fail against
   `main`'s pre-fix behavior before this PR added them.

   The same failure shape was closed for an explicit `--baseline` that holds no
   snapshot, which reported no drift and exited 0 (driftsys/ridl#235); the
   search depth `first_nested_snapshot_dir` records as deliberate is unchanged.
   The closing is scoped to the explicit flag on purpose: naming a directory
   asserts that a baseline is there, where auto-discovery asserts nothing, so an
   empty `.ridl/baseline/` found without the flag keeps its silent skip, which
   is the constraint driftsys/ridl#235 states for a deeper search, which this
   decision keeps for auto-discovery only.

   This brings `ridl fmt` into line with a rule this repository already states
   for its other gate-relevant tooling, not a new rule invented for it.
   `CONTRIBUTING.md` states two fail-closed rules already: for the book's
   example harness, "The harness is fail-closed. Each of these is an error
   rather than a silent skip" (naming, among other cases, an unrecognised marker
   and a missing `package` declaration); and for `./bootstrap`'s tool detection,
   "Nothing is skipped when a tool is missing — the recipe that needs it fails
   and says which one (ADR-0009)." That parenthetical is `CONTRIBUTING.md`'s own
   citation, pointing at decisions 10 and 12, which guard `book-check`,
   `toolchain-check`, and `wasm-check` the same way and state "no guard
   downgrades to a warning or a skip." `ridl fmt`'s two fail-open paths were a
   CLI-surface instance of the same defect shape those two statements already
   rule out elsewhere in this toolchain.

   Pre-existing and out of scope: `collect_source_files`'s walk decides whether
   to descend into a child with a bare `child.is_dir()`, which follows a
   symlinked directory rather than refusing it the way
   `ridl_core::load_workspace`'s own walk does (guarded there by its
   `a_symlinked_directory_is_not_followed` test). A symlink cycle under
   `ridl fmt` therefore collects the same file repeatedly and stops only when a
   path hits the OS's length limit, silently — identically on `main`, before and
   after this PR. Not introduced and not fixed here.

7. **`--version` and `-V` were added to both `Cli` structs via clap's
   `#[command(version)]`, and `--frozen`'s doc comment in `ridl` now reads word
   for word what `ridlc`'s already does.** `ridl`'s two `Command::Check` and
   `Command::Build` variants each gained the same doc comment carried on
   `ridlc`'s `frozen: bool` field: "Verify remote imports against `ridl.lock`
   without fetching or regenerating it (CI mode, ADR-0002 §7)." Both changes are
   additive: no existing flag, output, or exit code moved. `--out-dir`,
   `--emit`, and `path` under `ridl` remain undocumented in the same way
   `--frozen` was (Decision 2's consistency bullet) — this PR closes one defect
   in that family of four, not all four.

8. **`--version` prints the workspace version, `0.0.0`, on every build until a
   maintainer cuts a release — flagged, not fixed here.** ADR-0007 decision 14
   pins the workspace at `0.0.0`; no tag has been cut. `ridl --version` and
   `ridlc --version` therefore both print `<name> 0.0.0` today — confirmed by
   running the built binaries. Read next to the CLI reference (PR
   driftsys/ridl#193), where every transcript is version-sensitive and there is
   no published release to compare against, `0.0.0` answers "is this the version
   the docs were written against" with the same string every future unreleased
   build would give, which is not an answer at all.

   A build-metadata suffix would fix this without touching ADR-0007 decision
   14's package-version pin at all — semver reserves `+` for exactly this, and
   clap's `version` attribute accepts a `concat!` of two `env!`s:

   ```rust
   #[command(version = concat!(env!("CARGO_PKG_VERSION"), "+", env!("RIDL_BUILD")))]
   ```

   giving `ridl 0.0.0+g310ecf7` today, with `RIDL_BUILD` set by a small
   `build.rs` (a git-describe short hash, say) added to each binary crate. The
   snippet as shown always appends a `+` suffix, on a tagged release included —
   dropping it there cleanly would need the `build.rs` to leave `RIDL_BUILD`
   empty on a tagged commit and the version expression to omit the `+` when it
   is, a real detail left for whoever implements this rather than solved by the
   snippet above. That is a build-system change to two crates, and deserves its
   own PR and its own run of the full gate — `just wasm-check` included — rather
   than riding in on this one. Recorded here as the concrete deferred option,
   not implemented.

   _Amended (2026-10-04)._ The `0.0.0` above is the state when this decision was
   written. The workspace version is now set once, in `[workspace.package]` of
   the root `Cargo.toml`, and `just release` bumps it
   ([ADR-0007](ADR-0007-e1-execution.md) decision 14, amendment of 2026-09-21).
   Both binaries and `ridl`'s server metadata use the version defined by the
   [toolchain distribution record](../technotes/toolchain-distribution.md#how-the-binary-learns-its-version),
   which owns build-version normalization and the release used by pin checks.
   The build-metadata suffix above is still not implemented, so the version
   still does not name a commit.

   _Amended (2026-11-25, driftsys/ridl#1476)._ The root `ridl-version` pin is
   checked before other workspace validation. MANI-024 through MANI-026 are
   cannot-answer refusals, exit 2, and suppress other workspace diagnostics,
   except a MANI-026 refusal that a command hands off (decision 1). The
   [release pin chapter](../book/release-pin.md) owns the compatibility, minimum
   release and command coverage rules. A member pin is only MANI-027; raising it
   to `deny` remains an ordinary diagnostic error, exit 1. Releases before
   0.23.0 treat the key as unknown and cannot enforce this rule.

## Consequences

- Positive: `ridl fmt` now fails closed on a path it cannot read — exit 2 in
  both a missing top-level path and an unreadable directory reached mid-walk,
  each naming the actual cause. That is stronger than six of the other seven
  subcommands, and at least as strong as the seventh (`ridl diff`, whose own
  reader matches it only for its own top-level argument, not a nested failure —
  Decision 6). Closes the gap issue driftsys/ridl#194 found, on a repository
  whose own CI cannot currently confirm the fix: `ci.yml` triggers on every push
  to `main` and on every pull request, and does produce a run there — confirmed
  on this branch (2026-07-27T07:16:17Z) and on `main` the day before — but every
  job fails to start, before running a single check, because of a billing issue
  on the GitHub account, not because CI has stopped producing runs.
- Positive: `ridl --version`, `ridl -V`, and `ridlc --version` all work, so a
  reader of the CLI reference (PR driftsys/ridl#193) has a way to ask what they
  are running, even though the answer is not yet informative (see the next
  point).
- Positive: `--frozen` is documented identically under `ridl` and `ridlc`, so
  `ridl check --help` no longer sends a reader to `ridlc`'s `--help` (or the
  book) to learn what the flag it exposes does. Three more flags in the same
  family (`--out-dir`, `--emit`, `path`, all under `ridl`) remain undocumented
  and are not closed by this PR (Decision 7).
- Positive: the exit-code taxonomy and which clig.dev rules apply are written
  down once, in one place, rather than being re-derived by whoever next adds a
  subcommand or reviews one.
- Negative / accepted: `--version` reports `0.0.0` on every build until a
  maintainer cuts a release. A bug report that includes `ridl --version` output
  cannot be matched to a commit from that string alone. Not closed here — see
  Decision 8, which also records the concrete build-metadata-suffix fix as
  deferred rather than implemented. _Amended (2026-10-04)._ The `0.0.0` was the
  state when this ADR was written; Decision 8's amendment states what
  `--version` prints now. The gap that a commit cannot be derived from the
  string remains.
- Negative / accepted: this ADR documents the 0/1/2 shape of `ridl check`,
  `build`, `baseline`, `test`, and `fmt`, and `ridlc`'s ordinary
  (non-`--frozen`) check/build behavior, as current, verified fact, not as a
  stability contract. `ridl diff` and `ridlc --frozen` are the two ADR-0008
  decision 9 already grants plumbing-grade stability to (Decision 5); a future
  change to, say, what `ridl test` exits 1 on would not be reverting a decision
  recorded here, only falsifying Decision 1's table, which a review of this ADR
  should then update.
- Negative / accepted: naming the actual unreadable path and cause, rather than
  only exiting 2, holds fully for one subcommand and partially for a second
  (Decision 6). The other six subcommands report a wrong cause or none, tracked
  as issue driftsys/ridl#196 and not fixed by this PR.
- Review hook: every decision above is reversible by editing the CLI flags,
  messages, or this file. The maintainer can veto any of them by reopening this
  ADR.

## References

- Issue driftsys/ridl#194 — the three defects, found writing the CLI reference
  (PR driftsys/ridl#193) and confirmed independently by running the binaries.
- Issue driftsys/ridl#196 — the two message-cause defects Decision 6 records and
  defers: a wrong cause when a workspace root is unreadable, no cause named when
  a nested subdirectory is.
- ADR-0002 — Module system; §7 is where `--frozen`'s CI-mode meaning comes from,
  and where `ridlc --frozen`'s own stability (Decision 5) is grounded.
- ADR-0007 — E1 execution; decision 14 pinned the workspace version at `0.0.0`
  until a maintainer cut a release, which is why Decision 8 above was not closed
  here. Its 2026-09-21 amendment retired that pin; see Decision 8's amendment.
- ADR-0008 — E2 execution; decision 9 is the `ridl diff` / `ridlc --frozen`
  stability contract this ADR generalises around without reopening (Decision 5
  above).
- ADR-0009 — Toolchain pin and gate parity; decisions 10 and 12 are the
  fail-closed standard `CONTRIBUTING.md` restates and `ridl fmt` was the one
  CLI-surface gap in (Decision 6 above).
- `CONTRIBUTING.md` — the two fail-closed statements quoted in Decision 6.
- [clig.dev](https://clig.dev) — the command-line interface guidelines quoted in
  Decisions 2 through 4.
- `crates/ridl/src/main.rs`, `crates/ridlc/src/main.rs` — the CLI surface this
  ADR governs.

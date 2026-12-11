# Phase 1 census (T47, COMPAT-01)

Phase 1 (1a and 1b) delivers SM-01 to SM-15. The ledger (`crates/piperine-language/tests/support/compat_ledger.tsv`) has no row
whose phase is 1a or 1b: no row of "Changes to programs accepted today" is delivered by this phase.
The census reads the phase's tasks (T48 to T75) against the tests of `main` at a8239ec85.

## Tests whose outcome changes, with their row

None has a row.

## Tests whose outcome changes with no row (COMPAT-01 AC 3: the phase stops, the user rules)

| Test | Task | What changes |
| --- | --- | --- |
| `crates/piperine-ir/tests/model/check.rs::a_misplaced_or_duplicated_site_is_named` | T48 (SM-02) | It pins the finding "ac_stim site 0 is used by 2" (three times: a duplicated site, a site under an `if`, a site in a closure). T48 removes that check (`model/check/code.rs`, `site_uses`), so the finding is gone and the assertions on it change. The `if` and closure parts keep their other findings. |

No other test of `main` was found to change: SM-03, SM-07 and SM-11 add behavior (named `let`s for the host, a derivative
through a convolution, a path kept when fused) and the tasks of 1b lower forms that are refused today, with new tests.
The `ac_stim` finding text appears in no other test, ledger or guard (`grep "is used by"`).

The user is asked to rule on the one test above before T48 starts: either add a row to "Changes to programs accepted
today" (the IR check that a result is read by one expression is removed), or amend T48.

## Ruling (orchestrator, before T48)

The IR check removed by T48 (`site_uses`, "ac_stim site 0 is used by 2") is an internal IR invariant. No program that is
accepted or refused today changes. T48's commit adds a not-a-change row for it to
`crates/piperine-language/tests/support/compat_ledger.tsv` and updates
`crates/piperine-ir/tests/model/check.rs::a_misplaced_or_duplicated_site_is_named`: every assertion about a misplaced or
duplicated site stays; only the single-use assertion that SM-02 retires is removed (the new test
`a_result_read_by_two_expressions_checks` pins the new rule). The table above is therefore resolved.

## Correction (orchestrator, phase 1a verification V-3)

The ruling above removed the whole of `site_uses`. That was wrong: the check counted the distinct expression ids that name
one site, so one node read by many parents never tripped it, and what it refused (two distinct nodes claiming one site)
is still ill-formed, because the transpiler prints one value per site and drops a second node's operands. `Ir::check`
keeps the rule "a site is one expression" (finding: "`<kind>` site N is claimed by K distinct expressions, one is
allowed"). `a_result_read_by_two_expressions_checks` shares one node between two parents and asserts the whole check is
empty; `a_misplaced_or_duplicated_site_is_named` asserts the duplicated-site finding again. The row in the ledger and the
sentence of `spec.md` say the same. The orchestrator decided this under delegation; COMPAT-01 AC 3 gives the ruling to the
user, who should review it.

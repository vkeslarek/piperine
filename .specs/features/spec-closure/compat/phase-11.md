# Phase 11 census (T417, COMPAT-01)

Phase 11 (11a and 11b) proves and records: re-runs, twins of the ngspice fixtures, the galleries, the Part V rules, the probes
of the old spec, the spec pages, the Book and the ledgers. **It delivers no row of "Changes to programs accepted today"**:
no row of `crates/piperine-language/tests/support/compat_ledger.tsv` has a phase cell in `11a` or `11b` (read at `987a57795`).
So no test of `main` is expected to change outcome, and COMPAT-01 AC 3 stops nothing.

This census was made by reading, not by a run (the write-only batch of 2026-12-23): the build lane confirms it.

## Tests whose outcome changes, with their row

None.

## What the build lane confirms

1. The suite at the head of phase 10, run once, against the suite with phase 11a merged: no test that was there before changes
   outcome. A test that does, and has no row, stops the phase and is reported to the user (COMPAT-01 AC 3).
2. `compatibility::every_filled_row_names_a_test_that_exists` passes (`lang-spec`).

## Not changes of outcome

Phase 11a adds tests, models and fixtures' twins, and edits text. The twins of the `.cir` fixtures place `std::spice` models in
programs that did not exist on `main`; a number of theirs outside `ToleranceContract` is a defect of this phase to fix, not a
change of a program accepted today.

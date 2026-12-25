# sizing (chapter 16, "Let the solver choose"): notes for the tests

Base: `content.html` lines 28120-29653 (old chapter 37), plus "A search" of old chapter 11, which opens the chapter.
Touched, not rewritten. Scripts and outputs of every new block: `/var/tmp/book-part2-work` (`runs16.sh`, `tries.sh`,
the project `try16/`).

## Moved in, byte for byte (tests stay, ids move)
From `simulation`: `tune/benches/sizing.msl`, the `[run.size_rc]` block of `tune/Piperine.toml`, `piperine test
size_rc` with its output, the Python and the Rust listing of the scenario `sizing` and its output.

## Changed listings
- Rust listing of the scenario `sized`: the stop reason is now read by a `match` with the three arms of
  `OptimizeStop` (`Converged`, `Flat`, `MaxIterations`); the old listing had two and does not compile against a
  program that has `Flat`. Output unchanged.
- `piperine run size --param vg=1.4 --param rd=45e3` and `piperine run size --param vg=0.4 --param rd=5e3` were tabs
  without output inside the `starts` box. They are blocks of their own now, with output held
  (`data-cli-lines="393-394"` and `"1-4"`).
  - The far start ends `stopped: flat (no feasible candidate changed the objective) after 391 candidates, 13 failed`.
    The old text said `converged`; the program has the third reason and the text follows the program.
  - The dead start: candidate 2 prints `failed: the margin of \`speed\` is inf`; the run ends `stopped: converged
    after 379 candidates, 8 failed`.
- `piperine run size --jobs 1` is new as a held block (`data-cli-lines="94"`): the line of candidate 92, the first with
  the gain margin 1.857040e-1. Its list is the list of `piperine run size`, candidate for candidate.

## New blocks
- `cli-file: stage/Piperine.toml`, `[run.walled]`: the run `starved` with a budget of steps (`max_steps`) and no
  `max_iterations`; `piperine test walled` prints `PASS walled (343 candidates, 179 failed)` and a best of
  `Stage.rd = 9795.96…` with `gain = -3.559889e-1`, `stopped: converged`. It shows a search that passes its test with
  half its candidates failed.

## Text that follows the program
- The report table and "When the search stops" name three reasons: `converged`, `flat`, `max_iterations`.
- E0802 is defined once, at its first use.

## Try it answers (all run; bench of the project `try16`, the one line of the `speed` margin replaced)
- From the first guess: `stopped: converged after 498 candidates`, the same winner.
- From `vg` = 0.4 V, `rd` = 5 kΩ: candidates read `speed = -1.900000e1`, `infeasible`; `converged after 429
  candidates`, gain margin 0.186.
- From `vg` = 1.4 V, `rd` = 45 kΩ: status 1, `error: no candidate meets every constraint: \`bias\` is
  -0.7796215322723752 at the best one (Stage.vg = 0.7728566516558648, Stage.rd = 40811.09039606964)`.

# exploring (chapter 14, "One circuit, many points"): notes for the tests

Base: `content.html` lines 26599-27851 (old chapter 35), plus "A grid of values" of old chapter 11 (lines 5623-5714),
which opens the part. Touched, not rewritten: every paragraph and listing of the old chapter stays unless named below.
The work files and the scripts that made every new output are in `/var/tmp/book-part2-work` (`runs14.sh`, `host/`).

## Moved in, byte for byte (tests stay, ids move)
From `simulation`: `tune/src/lib.msl`, `tune/benches/divider.msl` (the bench without its `digital` block),
`tune/Piperine.toml` (`[package]`, `[run.grid]`), the command `piperine run grid --jobs 4` with its output, the Python
and the Rust listing of the scenario `grid` and its output. The `digital for Divider` block and `[run.yield]` go to
`tolerances`; `tune/benches/sizing.msl` and `[run.size_rc]` go to `sizing`. All three chapters build one project
`tune`, as the old chapter 11 did.

## Changed blocks
- `piperine run look --reltol 1e-6 --sweeps rd=2e3:18e3:5e2` had no output (verdict `shown`). It is now
  `… --print rest --from 950e-9 --print-step 100e-9 --jobs 4` with the whole output held (200 lines) and
  `data-cli-lines="1-6"`. Header: `run look: transient, top Stage, 33 points, 4 at once`.
- `piperine run look --reltol 1e-6 --sweeps vg=0.6:1.1:0.02 --sweeps rd=2e3:30e3:1e3` had no output. It is now
  `… --stream sim --print rest --from 950e-9 --print-step 100e-9 --jobs 4`, output held (756 lines),
  `data-cli-lines="1-4"`. Header: `run look: transient, top Stage, 754 points, 4 at once`.
- Dropped: the block `piperine run look --reltol 1e-6 --sweeps rd=6e3:18e3:4e3 --print drain --from 150e-9 --plot
  step.svg` (verdict `shown`; it writes a file and its whole table). The sentence that names `--plot` stays, and the
  command still runs (it ends with `wrote step.svg`).

## New blocks
- Host scenario `map` (Python, Rust; project `stage`): the map's sweep with a function on every point. Must print
  `754 cells`, `254 keep speed, bias and power; 246 of them miss the gain`, `8 meet all four wishes`,
  `best: vg = 0.86 V, rd = 16 k, gain margin 0.154`. This is the proof of the map paragraph ("254", "246", "8 cells of
  754", "0.86 V and 16 kΩ", "0.15").
- Host scenario `window` (Python, Rust; project `stage`): a bisection on `rd` for the zero of `gain` and of `bias`
  between 10 kΩ and 14 kΩ, to one ohm. Must print `gain is met above 12.485 k`, `bias is met below 13.125 k`,
  `the window is 0.640 k wide, found in 26 runs`. The text explains the 15 Ω between 12.485 and the pencil's 12.5.
- `piperine run look --reltol 1e-6 --param rd=12e3 --print rest --from 950e-9 --print-step 100e-9` (the shell tab of
  `window`): four margins, `gain` −3.881153e-2, and `Stage.rest 1.379983e0`.

## New claims a test should hold
- The pencil of `look`: gain margin −0.6 against the run's −5.995020e-1; bias 1.0833 against 1.083323e0; power 0.2
  against 1.999875e-1; speed 0.9991 by the formula against 9.999613e-1 (the text says why they differ).
- The sweep of `rd` has 33 points.

## Try it answers (all run)
- `--sweeps vg=0.84:0.88:0.005 --sweeps rd=15e3:17e3:250`: 81 points; best feasible cell `vg = 0.855`, `rd = 16500`,
  gain margin 1.731306e-1 (the map's best: 1.535815e-1).
- `piperine run corners --jobs 4 --param vg=0.855 --param rd=16.5e3`: four of the nine points have four positive
  margins: (0.47, 1.7e-3), (0.5, 2.0e-3), (0.53, 2.0e-3), (0.53, 2.3e-3).

## For another chapter's writer
- The text says that `spice-bsim` (chapter 26) puts a `Bsim` device in this stage (the table of running designs in
  `spec.md`). That Try it is chapter 26's to write.

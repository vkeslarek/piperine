# Chapter 9, `mixed`: notes for the tests

Program: `/var/tmp/round4-check/piperine-r5` (commit 2e9c801a9), 2026-12-25, `PIPERINE_CACHE_DIR` under `/var/tmp`.
Every MSL file below passes `piperine check`. The files as run are kept in `/var/tmp/bk1b/ch9/`.

## The converter family (BEX-10)

One `PowerStage` text, in the block `buck.msl` of "The converter: a power stage and two sets of values". Against the
old chapter 10 and old chapter 39 it changes three things, so that one text serves chapters 9, 10, 18 and 30:

- `l` and `c` have no default (`l: f64 where l > 0.0;`): the values come from the declared sets.
- `pub signal sw` (old 10) and `pub let ind` (old 39) are both kept; `Inductor` has `pub signal phi` (old 39).
- Two aliases declare the sets: `alias SlowStage = PowerStage { l: 22u, c: 100u };` (100 kHz, this chapter and 10)
  and `alias FastStage = PowerStage { l: 4.7u, c: 22u };` (500 kHz, chapters 18 and 30).

A library crate (chapter 18) writes the same lines with `pub` before `module` and `alias`. The guard of T03 should
compare the body of `PowerStage` and ignore a leading `pub`.

## Blocks, commands and what a test must assert

| Block | Command | Assert |
| --- | --- | --- |
| `sampler.msl` (new; `SampleHold` is the listing of old chapter 5, unchanged; the bench `Sampler` is new) | `piperine run sampler.msl --analysis transient --stop 500e-6 --print vin --print vout --print-step 62.5e-6` | the whole table; `vout` is 0 in the row at 62.5 µs and 3.826834e-1 at 125 µs; 9.238795e-1 at 250 µs |
| `A2D` source (unchanged, library text; no longer part of `cycles.msl`) | - | held: equals `std/convert.msl` up to layout |
| `cycles.msl` (old block without the local `A2D`: the library's is used) | `piperine run cycles.msl --analysis transient --stop 3e-3 --print-step 1e-3 --print count --stream pulse` | output unchanged from the old Book: three `pulse` records at 1.594214e-5, 1.015942e-3, 2.015942e-3 |
| host box `period` (unchanged) | as before | `period 1.000 ms` twice |
| `plain.msl` (new: `Comparator` with a `flip` record and no `ttol` param, bench `PlainCounter`) | `piperine run plain.msl --analysis transient --stop 1.2e-3 --print count --print-step 1e-3 --records plain.jsonl` | the table; the first three lines of `plain.jsonl`: an `op` record at time 0 with `high` false, then microstep 0 (`flip`) and microstep 1 (`pulse`) at one time near 8.3333e-5 |
| the mermaid diagram, the D2A source | unchanged | held as before |
| `buck.msl` power stage (changed, see above) | part of the runs below | - |
| `buck_first.msl` (the stage + `BuckControl` with `every(0.0, 1.0 / fsw)` + `Buck`; the old `buck.msl` without its check) | `piperine run buck_first.msl --analysis transient --stop 160e-6 --print vout --print-step 4e-5` | 17 `loop` records; `vout=1.155572e1` in the second; `vout=-7.747439e0` at 1.5e-4; the table's first row 1.182089e1 |
| `buck.msl` (the same with `every(1.0 / fsw, 1.0 / fsw)` and, from "From the print to the acceptance test" on, the `digital for Buck` check) | `piperine run buck.msl --analysis transient --stop 100e-6 --print vout --print-step 5e-5 --stream loop` | ten records, duty 3.299999e-3 first, `vout` never negative |
| | `piperine run buck.msl --analysis transient --stop 12e-3 --print vout --print-step 1e-3 --stream loop` | lines 1199 to 1216: last record `duty=2.795171e-1`; table rows 2.266370e0, 2.993804e0, 3.205802e0, 3.271502e0 at 1 to 4 ms (the 0.30 per millisecond of the pencil) |
| | `piperine run buck.msl --analysis transient --stop 12e-3 --print vout --print-step 1e-3 --stream checks` | no record line: header, blank, table. A host test: verdict passed |
| `buckpwm.msl` (new: the stage, `Osc`, the `Pwm` of chapter 8, `WordControl`, `CountedBuck`) | `piperine run buckpwm.msl --analysis transient --stop 12e-3 --print vout --print word --print-step 1e-3 --stream checks` | 39 failing `regulated` records of 200 checks (the count of 200 is from the records file); the table |
| | the same with `--param counts=1000` | no failing record; the table (words 279 and 280) |
| `modulator.msl` (`DeltaSigma1` of the old chapter with `c: 10p` in place of `1p` and the `emit("q", …)` the old text suggested; bench `Modulator` new) | `piperine run modulator.msl --analysis transient --stop 10e-6 --print adc.x --print-step 5e-6 --stream q` | `x=6.500000e-1 bit=true` then `x=-5.000000e-2 bit=false` |
| | `piperine run modulator.msl --analysis transient --stop 201e-6 --print ones --print-step 100e-6 --stream density` | `ones=130 clocks=200`; rows 65 and 130 |
| | the same with `--sweeps level=-0.5,0,0.3,0.8 --jobs 4` | lines 1 to 9: 50, 100, 130, 179 |
| | `piperine run modulator.msl --analysis op` | `E0503`, naming `Modulator.adc.x` |

## Try it

1. `--param level=0.5` on the density command: `@2.000000e-4 Modulator density ones=149 clocks=200`.
2. `piperine run buck.msl --analysis transient --stop 12e-3 --print vout --print-step 1e-3 --stream checks --param ctl.ki=20e-3`:
   1524 failing `regulated` records; table rows from -1.008414e1 (7 ms) to 2.161781e1 (10 ms).

## Listings dropped, and why

- The hand-drawn tables `stream pulse, written by CycleCounter.ctr` and `stream loop, written by Buck.ctl`: not the
  program's output (R6). The real outputs replace them.
- `Comparator` with `ttol` (old "A comparator without hysteresis"): replaced by the `Comparator` of `plain.msl`, which
  is run. The param `ttol` is named in prose only ("to a picosecond unless you ask for another tolerance").
- `SarAdc`: an outline over modules the Book never declares (`SampleHold` with three ports, `Dac8`, `SarLogic`), with
  no bench and no run. Its one idea, a parent's own branch on a public node of a child, is for chapter 36 or 5.
- The `Status` callout (D7) and the "Good to know" on the full-size loop (project state).
- The 1200-line output of the old "Run it" is no longer embedded whole: the blocks hold the lines they show, with
  `data-cli-lines` naming them.
- The old "Try it" (ripple on the sine with `hyst: 0.0`; `ki: 20m` with a stated answer and no run): replaced by two
  whose answers were run.

## Findings about the program

1. `--stream <name>` hides failing checks. `piperine run buckpwm.msl … --stream loop` prints no `checks` record
   although 39 fail, while the help of `--all-checks` says "a failing check always prints". They print with no
   `--stream`, or with `--stream checks`. Either the help or the filter is wrong. (Chapter 1 says "the filter is for
   your eyes only", so the filter may be meant; then the help line needs the exception.)
2. A table row labelled time 0 can show a state from after time 0. The comparator of `plain.msl` against `gnd`
   (level 0 V) has a crossing located at 1e-15 s; the run with `--print count --print-step 1e-3` prints
   `0.000000e0   1`, the count after that crossing, in the row of time 0.
3. With a `settle()` reaction and a 100 MHz clock (`buckpwm.msl`, `counts=1000`, the check on `settle()`), the run
   stops at 3.56 ms with "exceeded the 2000000 step budget … The timestep has collapsed: the circuit is either stiff
   at a switching edge or …". The step did not collapse: the solver lands on every clock edge because a `settle`
   reaction is in the design (appendix C, "time points"). The message's diagnosis misleads. Chapter 10 could use
   this case; chapter 9 moves the check to the PWM's wrap and says why in one bullet.
4. Not a defect, a caution for the tests: the limit cycle of the 100-count PWM is sensitive. The same design with the
   check on `settle()` and on `wrap.rise()` gives different late rows (3.299681 against 3.373966 at 12 ms), since the
   set of time points differs. A re-pin after a solver change will move these rows.

Blocks with `data-cli-lines` hold the whole output of their command; the attribute picks the lines the page shows.

## Host box, run again (2026-12-25)

The Python and the Rust program of the box `period` were run with the kit (`/var/tmp/book-kit/run-python.sh`,
`run-rust.sh`, commit 8180cdbc0) as they stand on the page: both print the output block, byte for byte. Files:
`/var/tmp/bk1b/host/period/`. Nothing on the page changed.

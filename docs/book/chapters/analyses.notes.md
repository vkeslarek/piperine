# Chapter 11, `analyses`: notes for the tests

New chapter. One circuit, `smooth.msl` (a PWM pin behind an RC filter), carries every section. Every output block is
what `/var/tmp/round4-check/piperine-r5` printed on 2026-12-25 (`PIPERINE_CACHE_DIR=/var/tmp/book-kit/cache`), checked
block by block by a script that runs each `data-cli-output` command and compares the text.

## The file and its three stages

`smooth.msl` is given in three blocks marked `cli-file: smooth.msl`; a test builds the file by joining them in order.

| Stage | Blocks joined | Tops in the file | Commands that run on it |
| --- | --- | --- | --- |
| 1 | block 1 | `Smooth` | every command without `--top` (transient ×2, pss ×2, ac ×2, pz ×2) |
| 2 | blocks 1-2 | `Smooth`, `TwoStage` | the P0011 refusal; every `--top TwoStage` and `--top Smooth` command |
| 3 | blocks 1-3 | + `Held` (and `Keeper`) | every `--top Held` command; the `repl` project |

All three stages pass `piperine check` (stage 2 and 3 with `--top`; without it they are refused with P0011, on purpose).

The `repl` project `smooth`: `src/lib.msl` is stage 3 of the file, `Piperine.toml` is the TOML block, the input is the
`session.txt` block. `data-cli-project="smooth"` names it.

## Blocks and what a test must assert

Every `data-cli-output` block is held as printed. Beyond the text, the claims of the prose:

| Claim in the prose | Command | Assert |
| --- | --- | --- |
| first period ends at 0.148 V (pencil `(1 - e^-0.2) e^-0.2` = 0.1484) | transient, stop 60e-6 | row 2 = 1.484858e-1 |
| "60 000 steps" | the same without `--print-step`, `--csv` | 60 052 rows (60 053 lines with the header) |
| ripple 99.2 mV; pencil `tanh(0.1)` = 99.67 mV | pss, print-step 0.5e-6 | 5.496133e-1 - 4.503945e-1; first row = last row to 6 digits |
| mean 0.5000, fundamental 40.4 mV, 3rd 0.111, 5th 0.040, even rows < 1 µV | pss with `--fourier 250e3 --harmonics 5` | the table |
| harmonic k = (2/kπ) × AC gain at k·250 kHz, to four digits | ac `--points 3` | 0.63662 × 6.353336e-2 = 4.0447e-2 (table 4.044619e-2); 3rd 4.5022e-3 (4.501742e-3); 5th 1.6210e-3 (1.620600e-3) |
| phase −86.4° (ac) against −86.8° (Fourier): 0.45° = 5 ns of 4 µs | both | −86.35735 and −86.80652 |
| corner 15.9 kHz; gain 0.0635 at 250 kHz | ac | 6.353336e-2 |
| pole −1.000000e5; with `r1.r=100e3` −1.000000e4 | pz | both tables |
| two-stage poles = (−3 ± √5)/2 × 1e5 | pz `--top TwoStage` | −2.618034e5, −3.819660e4 |
| two-stage ripple 4.8 mV, fundamental 2.54 mV, hd3 3.7 %, phase −170° | pss `--top TwoStage` | 5.024277e-1 - 4.975827e-1; 2.544236e-3; 3.749669e0; −1.695936e2 |
| settles: 1.2 % short at 120 µs, 0.25 % at 160 µs | transient `--top TwoStage` | 4.937834e-1, 4.982892e-1 against 4.995431e-1 |
| tf: gain 1, input 1e20, output 2e4 | tf `--top TwoStage` | the table |
| `--input r1` on the one-stage filter gives gain 10 000 (no block) | `piperine run smooth.msl --top Smooth --analysis tf --input r1 --output level` | `gain 1.000000e4` |
| E0801 for a name that is no instance (no block; row of the mistakes table) | `… --analysis tf --input c9 --output level` | stderr `error: E0801: \`input\` names no instance of the design: \`c9\`` |
| density 12.87 nV/√Hz = √(4kT·10k) at 300.15 K; 10.90 at 10 kHz | noise, per-decade 1 | 1.287481e-8, 1.090153e-8 |
| total 1.859 µV at one point a decade, 2.035 µV at twenty; √(kT/C) = 2.0357 µV | noise, per-decade 1 and 20 | 1.858987e-6; the whole output is in the block, and the page shows its line 185: `onoise_total  2.035073e-6` |
| two-stage total is the same | noise `--top TwoStage`, per-decade 20 | the whole output is in the block, and the page shows its line 185: `onoise_total  2.035082e-6` |
| three operating points of `Held` | op, op `--nodeset level=1`, op `--nodeset level=0.5` | 1.374102e-9, 6.657891e-1, 5.350624e-1 |
| a nodeset changes nothing on the filter without a keeper (no block) | `piperine run smooth.msl --top Smooth --analysis op --nodeset level=1` | `Smooth.level  0.000000e0` |
| poles at the three points | pz `--top Held` with no seed, `level=1`, `level=0.5` | −3.000000e5 (no block), −2.894829e5 (no block), +9.675647e5 (block) |
| two transients of `Held` | transient with and without `--nodeset level=1` | the two tables |
| the repl session | `piperine repl start < session.txt` in the project | the block; exit 0 |
| a second `run` is refused (no block) | stdin `run`, `run` | stderr `error: P0012: \`run\` is not taken now: the session is finished at 8e-5 s: it has already run to its stop, and \`continue_to\` moves the stop`; exit 1 |

## Mistakes table: each row as the program prints it

- P0010: `piperine run smooth.msl --analysis pss --period 4e-6 --print level --stop 1e-3` →
  `error: P0010: run \`smooth\`: \`stop\` is not read by a \`pss\` run`
- P0011: block in the chapter.
- E0801: `--input c9` (above); `piperine run smooth.msl --top Held --analysis op --print level --nodeset nope=1` →
  `error: E0801: the nodeset entry \`nope\` names no node of the design`
- P0012: above.
- `thd  NaN`: the Fourier run with `--harmonics 1` prints `thd  NaN`, `hd2  NaN`, `hd3  NaN` (spec Part VIII: NaN, never 0).

These texts may still move with other work; they are printed here as of piperine-r5.

## "Try it" answers

1. `piperine run smooth.msl --top Smooth --analysis pss --period 4e-6 --max-step 1e-9 --print-step 1e-6 --print level --fourier 250e3 --harmonics 5 --param u1.duty=0.25`
   → row 0 `2.500045e-1`; row 2 `1.012658e-2`, `hd2  3.540741e1`; row 4 `1.423532e-7`.
2. `piperine run smooth.msl --top Smooth --analysis noise --output level --from 1 --to 1e9 --per-decade 20 --param c1.c=100e-12`
   → `onoise_total  6.435289e-6` (pencil √(kT/100 pF) = 6.4374e-6).
3. `piperine run smooth.msl --top Held --analysis transient --stop 40e-6 --max-step 1e-9 --print-step 8e-6 --print level --nodeset level=0.5`
   → first row `5.350624e-1`, last row `7.849548e-1`.

## Listings moved, kept or dropped

Nothing of `content.html` is edited by this chapter. What its text takes over from the old chapters:

- cli "Five more analyses": the prose on `pss`, the Fourier table and distortion, and the three cases of a `tf` input
  are rewritten here on `smooth.msl`. The old listings `pulse.msl`, `lowpass.msl` and their runs (`tf`, `pz`, `pss`,
  `fourier`) stay in the reference chapters (T27, T28) or are dropped there by their writers; this chapter does not use
  them. `sens` goes to chapter 15 and `sp` to chapter 28: this chapter only points to them.
- cli "The solver's options" (`--nodeset` on `lowpass.msl`, a circuit with one answer): replaced by `Held`, where the
  seed changes the result.
- cli "A shell on a run": the command table is kept word for word; the session is new, on the project `smooth`
  (the old one, on project `rc`, can stay in the reference chapter 41).
- solver "Running each analysis" (`filter.msl`, `hiss.msl`): stays in the reference chapter 43; the table "The
  analyses, side by side" is a task-first cut of its table.
- host "The outcome" (Fourier from a program): see "Host box".

## Host box

"Both numbers for a row of parts", before "The analyses, side by side": `margin`, the programs
`/var/tmp/book-part3-runs/an-host/margin.py` and `margin.rs` beside the chapter's final `smooth.msl`, run with
`/var/tmp/book-kit/run-python.sh` and `run-rust.sh`; both print the eight lines of `margin.py.out`. For each E12 value
from 680 pF to 2.2 nF: one `pss` run with `fourier` (ripple from the table at a print step of 0.1 µs, fundamental from
the outcome) and one `pz` run (the slow pole). 820 pF, 1 nF and 1.2 nF meet both numbers. The plan of a 1 mV limit was
dropped: the chapter's own task (10 mV, −30 700 per second) is the better question. The 1 nF row says 4.94 mV where
the section's nine rows gave 4.8 mV; the page says why.

## Findings about the program

1. **`pss` refuses any design that keeps a time or a count in a discrete signal**, which includes the library's own
   `every` and `transition`: `error: the pss analysis failed: PSS: digital state is not periodic at T (and does not
   close within 4·T)`. Smallest source: the `PwmPin` of this chapter with
   `signal drive: Bit<f64> = 0.0;`, `digital for PwmPin { on every(0.0, period) { drive <- high; } on every(duty * period, period) { drive <- 0.0; } }`
   and `v(p) +> transition(drive, 0.0, edge, edge)`; `piperine run … --analysis pss --period 4e-6`. The refusal agrees
   with the spec (Part V §16.3: the state must repeat; `every` counts its ticks in `k`, `transition` stores `t0`), but
   it means the natural PWM of chapter 8 or 9 (a digital edge through `transition` or `D2A`) cannot be given to `pss`,
   and the message has no code and does not name the signal that does not repeat. The chapter therefore writes its pin
   with `now()` in an `analog` block. Worth an owner in `GAPS.md`.
2. **A source written with `now()` gives the solver no corner to land on.** With `--max-step 10e-9` on 10 ns edges the
   mean of the steady wave is 0.50052 V instead of 0.5 (0.1 % of full scale); with `1e-9` it is 0.500005. Not a
   defect, and the chapter says why it runs with `--max-step 1e-9`; noted because the default step (a hundredth of
   `stop`) gives a visibly wrong ripple with no warning.
3. **`onoise_total` at one point a decade is 9 % low** (1.859 µV against 2.036 µV). The total is the area under the
   requested grid. The chapter teaches it as a fact of the run; a finer internal grid for the total, or a note in the
   reference, would spare the reader the surprise.

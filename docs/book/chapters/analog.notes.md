# Chapter 7, `analog`: notes for the tests

Program: `/var/tmp/round4-check/piperine-r5` (commit 2e9c801a9), 2026-12-25. Every MSL file passes `piperine check`
except the two refused on purpose. The files as run are in `/var/tmp/bk1b/ch7/`.

## Blocks, commands and what a test must assert

| Block | Command | Assert |
| --- | --- | --- |
| `coil.msl` (new: library `VoltageSource` with `pulse`, `Resistor`, `Inductor`, bench `Coil`) | `piperine run coil.msl --analysis transient --stop 600e-6 --print drive --print 'i(l1)' --print-step 100e-6` | the table; `6.303061e-2` at 200 µs (the pencil's 100·(1 − e^−0.995) mA) |
| `clipper.msl`, first block (unchanged: `Resistor`, `Vsin`, `Diode`, `Clipper`) and second block (unchanged) | `piperine run clipper.msl --analysis transient --stop 2e-3 --print vin --print vout --stream clip --plot clipper.svg` | unchanged output; the block now holds lines 1 to 3 only (`data-cli-lines="1-3"`): two `clip` records, t=5.850282e-5, vin=7.187239e-1 |
| | `piperine run clipper.msl --analysis transient --stop 2e-3 --print vout --print-step 2.5e-4 --stream clip` (new) | the table: ±6.625637e-1 at the quarter periods |
| host box `frame` (unchanged) | as before | `113 rows`, `vin peaks at 2.00 V, vout at 0.66 V` |
| `bias.msl` (new: the `Diode` with `let id` and `emit("newton", …)`, the old block of "Looking inside Newton"; bench `Bias`) | `piperine run bias.msl --analysis op --stream newton` | 30 `newton` records; second `vd=5.000000e0 id=1.718282e-14`; last `vd=6.928933e-1`; `Bias.vout 6.928933e-1` |
| `bias_exp.msl` (the same with `(v(a, k) / nvt).exp()`) | `piperine run bias_exp.msl --analysis op --stream newton` | 172 records (177 lines); line 3 `vd=5.000000e0 id=9.001728e69`; `Bias.vout 6.928878e-1` |
| the refused line `ddt(cj * v(a, k))` (`past.msl`: `module Junction(a: Electrical, k: Electrical) { cj: f64 = 1p; }`, the line, and `module Top() { signal x: Electrical; let j = Junction(x, gnd); }`) | `piperine check past.msl` | `E0187` with the printed text and help |
| `junction.msl` (the old `Junction` with `let id` named and an `emit("newton", …)` added; bench `Bias` over it) | `piperine run junction.msl --analysis op --stream newton` | 5 records, first `vd=7.302897e-1`; `Bias.vout 6.928912e-1` |
| `switch.msl` (the old `Switch`, unchanged, with a new bench `Shorted`) | `piperine run switch.msl --analysis transient --stop 2e-3 --print vout --print 'i(s1)' --print-step 5e-4` | the table: 5 V and 0 A to 1 ms, 0 V and 5.000000e-3 after |
| the refused `if v(a, b) > 0.0 { … }` (`probe.msl`: `module Switch(a: Electrical, b: Electrical) {}`, the block, `module Top() { signal x: Electrical; let s = Switch(x, gnd); }`) | `piperine check probe.msl` | `E0414` with the printed text |
| `lowpass.msl` (new: `Resistor` with a `noise` contribution, `Capacitor`, library `VoltageSource` with `acmag`) | `piperine run lowpass.msl --analysis ac --from 1e4 --to 1e7 --per-decade 1 --print vout` | `8.467330e-1` and `-3.214191e1` at 100 kHz |
| | `piperine run lowpass.msl --analysis noise --from 1e3 --to 1e9 --per-decade 1 --output vout --input v1` | `4.071292e-9` at 1 kHz; the two totals |
| | the same with `--per-decade 10` | lines 65 and 66: `onoise_total  2.029259e-6` |

## Try it

1. `piperine run clipper.msl --analysis transient --stop 2e-3 --print vout --print-step 2.5e-4 --stream clip --param d2.n=2`:
   rows at 7.5e-4 and 1.75e-3 are `-1.292084e0`; rows at 2.5e-4 and 1.25e-3 stay `6.625637e-1`.
2. The coil command with `--param r1.r=20`: row at 2.000000e-4 is `4.315789e-2`.
3. `piperine run bias.msl --analysis op --stream newton --param src.dc=50`: 32 records, `Bias.vout 7.559179e-1`.
   `piperine run bias_exp.msl --analysis op --stream newton --param src.dc=50`: second record `vd=5.000000e1 id=inf`,
   154 records, `Bias.vout 7.559083e-1`.

## Listings dropped or moved, and why

- The hand-drawn `stream clip` and `stream newton` tables (R6): replaced by real output.
- "A few more shapes" (`Servo`, `Nullor`, `Coupled`) and "A device that takes a law, and one that takes a waveform"
  (`DrivenVoltage`, `ShapedVoltage`, `Stage`): to chapter 36 (`templates`, task T24), which gives them a bench. Their
  tests move with them. This chapter uses the library's `VoltageSource` with `pulse` as a user instead.
- "The operators" table: to the reference (chapter 40, task T26). The chapter keeps the constructs it uses.
- The three-line `noise` listing with two correlated reads (`i(a, mid) +> n; i(mid, b) +> -n;`): dropped here; the
  resistor of `lowpass.msl` uses `noise` in a run. The correlated form belongs to chapter 36 or 40.
- "Walkthrough: the switched-capacitor integrator": it walks a circuit of the modules chapter that task T08 runs
  there; nothing of it is listed in this chapter.
- The table "Construct / operating point / AC sweep" keeps the rows of constructs the chapter used (`ddt`, `now()`,
  `limit`, `ac_stim`, `noise`, a digital signal); `idt`, `delay`, `convolve` go with the operators table.
- The mistakes row E0507 is dropped: no case of this chapter prints it (see the finding below).
- The `Status` callout was not in this chapter; the mistakes row E0180 (`Logic` in `analog`) moved to chapter 9,
  which has the same row.

## Findings about the program

1. A bare exponential that overflows does not raise `E0507` at an operating point: `bias_exp.msl` at 50 V evaluates
   `id=inf` once and the solver recovers by a continuation method, 154 evaluations in all. The old mistakes row says
   "a bare `exp` that overflowed" for E0507; the row is kept, but this case does not show it.

Blocks with `data-cli-lines` hold the whole output of their command; the attribute picks the lines the page shows.

## Host box, run again (2026-12-25)

The Python and the Rust program of the box `frame` were run with the kit (`/var/tmp/book-kit/run-python.sh`,
`run-rust.sh`, commit 8180cdbc0) as they stand on the page: both print the output block, byte for byte. Files:
`/var/tmp/bk1b/host/frame/`. Nothing on the page changed.

## Added (2026-12-25, asked by the user): a function that takes two nodes, in a contribution

After the sentence on the resistor with two slopes, in "A branch that changes kind". Kit `/var/tmp/book-kit/piperine`
(commit 8180cdbc0); files in `/var/tmp/lanes/book-nodes/n7/`. Three new blocks, analog#30 to analog#32; the blocks of
`lowpass.msl` after them move by three.

- **analog#30** `slopes.msl` (`fn two_slopes(a: Electrical, b: Electrical, g_on: f64, g_off: f64)`, `Rectifier`, bench
  `Slopes`), saved with `Resistor` and `Vdc` (`module Vdc(p: Electrical) { dc: f64 = 1.0; }`, `v(p) +> dc;`) above it.
- `piperine run slopes.msl --analysis op --print vout --print 'i(d1)' --sweeps src.dc=-5,5 --jobs 2` (analog#31) prints
  analog#32: `-4.995005e0` and `-4.995005e-6` at -5 V, `4.545455e-1` and `4.545455e-3` at 5 V.
- Claim: "Called from a reaction, the same function would read the accepted solution": `n7/react.msl`, `on settle()`
  in `Rectifier` emits `i=4.545455e-3` at the operating point.

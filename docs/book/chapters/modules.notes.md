# modules (chapter 5, "Building from parts"): notes for the tests

Base: `content.html` lines 2384-2778 (old chapter 7, "Modules and hierarchy"), its first half. Runs made with
`/var/tmp/round4-check/piperine-r5`, 2026-12-25. The files of the runs are in `/var/tmp/be-work/p5/`.

## Kept as they were (tests stay)
- `ladder.msl` (the first listing), its two commands and the `op` output.
- The parent's two behavior blocks (`// in LadderTop: signal over: [Tracked; 4];` …).
- `lowpass` + `SlowBuffer`. `RSwitch`, `OpAmpIdeal`, `TwoPhase`, `ScIntegrator`.
- The body table (one cell changed, below) and the mistakes table (one row dropped, below).

## New blocks
- `piperine run ladder.msl --analysis op --print 'lad.tap[1]' --print 'lad.sec[1].c1.q'`:
  `LadderTop.lad.tap[1] 1.000000e0`, `LadderTop.lad.sec[1].c1.q 1.000000e-9`.
  Claim: a run prints a signal that is not `pub` (`q` of `Capacitor`); `pub` binds modules, not the command line.
- **`ladderstep.msl`** = `ladder.msl` with `Vdc` replaced by `StepSource` (text of welcome's `delayed.msl`), the new
  `LadderTop` (adds `signal over: [Tracked; 4];`, `let src = StepSource(vin) { v1: 1.0, t0: 1u };`) and the two
  behavior blocks. `piperine run ladderstep.msl --analysis transient --stop 20e-6 --stream half --print vout --print-step 5e-6`:
  records `stage=1 t=2.115341e-6`, `stage=2 t=4.398639e-6`, `stage=3 t=5.502613e-6`; table rows 0, 4.479301e-1,
  7.946975e-1, 9.237429e-1, 9.716808e-1.
  Independent check (eigenvalues of the 3x3 system): 1.115418, 3.398844, 4.502750 µs after the step.
- Same command with `--param lad.r=2e3` (`data-cli-lines="1-4"`): `t=3.230683e-6`, `7.797560e-6`, `1.000542e-5`.
- With `--param 'lad.sec[1].c1.c=2e-9'`: the one line
  ``error: E0802: `LadderTop.lad.sec[1].c1.c` is derived from `c` of `LadderTop.lad.sec[1]` by its placement: set that param instead``.
- **`slow.msl`** = `lowpass` + `SlowBuffer` + `StepSource` + the bench `SlowTop`.
  `piperine run slow.msl --analysis transient --stop 5e-6 --print-step 1e-6 --print vout`:
  `@1.693111e-6 SlowTop half t=1.693111e-6 vout=5.000000e-1`; rows 0, 0, 6.320912e-1, 8.646677e-1, 9.502191e-1, 9.816912e-1.
- **`sc.msl`** = `Capacitor` + the SC listing + `Vdc` + `Osc` (one-line form of old chapter 5's monitor file) + the
  bench `ScTop` with its `digital` block.
  `piperine run sc.msl --analysis transient --stop 5e-6 --stream step --print vout --print-step 5e-6`: five records,
  `vout=1.249984e-2`, `3.749949e-2`, `6.249907e-2`, `8.749859e-2`, `1.124980e-1`; last row `1.124980e-1`.
  `piperine run sc.msl --analysis op --print int.x --print int.phi1 --print int.phi2`: `5.000000e-2`, `false`, `false`.

## Changed text
- The hand-drawn `stream half` table with "t = …" and "The times are left for you" are gone: the run prints them.
- "Swap the DC source for the `Step` of chapter 1" is now the `StepSource`, shown.
- List item 2 no longer says "generic argument" (generics are chapter 35); item 4 names elaboration.
- Body table: the definition cell is `phi2 = !clk after gap;` (was `busy = st != Tx::Idle;`, a type the reader has
  not met). It passes `check` inside a module with `gap: f64` and `in clk: Bit`.
- The sentence on a SAR ADC's parasitic capacitor became the second "Try it", on the ladder's `tap[1]`.

## Try it answers (run)
- `Ladder::<5>` (with `[Tracked; 6]`, `0..6`, `1..6`), stop 40e-6: `stage=5 t=1.232321e-5`
  (the others: 2.117814e-6, 5.353720e-6, 9.017228e-6, 1.128170e-5).
- Load of 1 nF on `lad.tap[1]` (`signal qload: Charge;` and the two contributions): `t=3.000541e-6`, `5.279056e-6`,
  `6.362122e-6`.

## Moved out of this chapter (not dropped from the Book)
- The library's `idt` listing (`pub module idt<S: Conservative = State>…`): to `templates` (36) or `core-std` (40).
- `PiAw` and `windup`: to `converter` (18), where a loop is designed. See the finding below.
- "Templates: modules as values", the four `alias` sections, "What the host sees", "Multiplicity": Part 5
  (`templates`, 36), `host` (42) and Part 3, as `spec.md` says.
- Mistakes row E0903 `let mut acc = 0.0;`: dropped (another language's habit; the rule is in "What a body may hold").

## Finding, for "main"
- **`PiAw` as listed has no operating point.** A bench with a step on `e` (`/var/tmp/be-work/p5/pi.msl`) stops with
  `error: the transient analysis failed: Newton: E0503: the linear solve returned a non-finite value: node of
  PiTop.ctl.y, node of PiTop.ctl.xi.y`. Inside its limits `windup` is 0, so at DC the integrator's equation does not
  hold `xi`. With `idt(…, Some(0.0))` (`pi2.msl`) the same bench runs and `y` saturates at 1. The listing is in the
  Book today with no run; whoever takes it needs the initial condition.

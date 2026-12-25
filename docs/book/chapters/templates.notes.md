# templates (chapter 36, "Templates, aliases and many instances"): notes for the tests

Base: the second half of old chapter 7 (`content.html`, `modules`: templates, the `alias` sections) and two sections
of old chapter 8 (`analog`: "A few more shapes", "A device that takes a law, and one that takes a waveform").
Files of the runs: `/var/tmp/be-work/p36/`. Runs with `/var/tmp/round4-check/piperine-r5`, 2026-12-25.

## Kept listings (tests stay), now each with a run
- `alias.msl` = `Resistor`(with `m`)/`Vdc`/`Kilo`/`Divider`, then `KiloQuad`/`Hundred`/`Bank`, then `Stage`/`pick`/`Binned`
  (three listings of one file, in this order).
  - `piperine run alias.msl --analysis op` (file with `Divider` only): `Divider.a 1.000000e1`, `Divider.b 7.500000e0`.
  - `--top Bank`: `Bank.b 2.857143e0`. `--top Binned`: `Binned.b 3.846154e-1`.
- `stage.msl` (`DrivenVoltage`, `ShapedVoltage`, `Stage`): `piperine run stage.msl --analysis transient --stop 4e-6
  --print-step 1e-6`: rows x/y = 0/0, 0/0, 1.000000e0/1.990110e0, 1.000000e0/1.990110e0, 0/0.
- `Servo`/`err`/`Nullor`/`Coupled` (one listing), in `shapes.msl` after `use std::spice::source::VoltageSource;`.

## New blocks
- `chain.msl` (whole): `Resistive`, `impl Resistive for Resistor`, `Chain<C: Resistive + Fn(Electrical, Electrical),
  const N: usize>`, `digital<C, N> for Chain<C, N>`, `ChainTop`. `piperine run chain.msl --analysis op`: records
  `ChainTop.bottom chain links=1 ohms=5.000000e2`, `ChainTop.top chain links=3 ohms=3.000000e3` (in this order);
  `ChainTop.b 1.428571e0`. In the text: `--print 'top.link[1].r'` → 1.000000e3, `--print 'top.tap[1]'` → 7.142857e0.
- Benches in `shapes.msl`: `Resistor`, `Inverter`, `Transformer`.
  `--top Inverter --analysis op`: `vin 1.000000e0`, `sum -0.000000e0`, `vout -4.700000e0`.
  `--top Transformer --analysis ac --from 1e3 --to 1e6 --per-decade 1 --print sec`: mag 1.955382e0, 1.979742e0,
  1.979990e0, 1.979992e0 (phases 9.042998e0, 9.115235e-1, 8.832304e-2, -1.953701e-2).
- Refusals: E0319 (`alias Pair = Resistor { m: 2.0 };` placed in `Unbound`, `p36/bad2.msl`, run with `--top Unbound`);
  E0187 (`part: Vdc { dc: 1.0 }`, `p36/bad1.msl`; the message has nested backticks, ``module `Vdc` ``).
- Mistakes: E0903 for `digital<C, const N: usize> for …` (seen); E0382 for `fn pick() -> Kilo` (`p36/e382.msl`).

## Try it answers (run)
- `Chain::<_, 5>`: `links=5 ohms=5.000000e3`, `ChainTop.b 9.090909e-1`.
- `--top Inverter --param r2.r=10e3`: `vout -1.000000e1`.

## Dropped or moved
- `Cell`/`Dram1T1C`/`MemoryBank` and `nch` → `Bsim4`: no behavior and no run in the old text; `Chain` takes their
  place (a template placed in a loop). The bundle as a port list (`Fn(Cell)`) belongs to `nets` (37) or `digital` (8).
- `Mosfet`/`Bsim3`/`Mos1`/`DiffPair`: stand-in models; replaced by `Resistive` on `Resistor` with a run.
- "What the host sees" (origins of a param, the alias metadata): to `host` (42). E0380, E0381: to the reference.
- "Multiplicity" (`InstanceMultiplicity`, `multiplicity()`, `temperature()`): to Part 3, as the spec says.
- The correlated `noise` form of chapter 7 was not taken in here: to `core-std` (40).

## Observation
- A param inside a template bound at a placement (`source.waveform.v2`) is not reachable with `--param` (the run
  prints the source line with an error). Not used on the page.

# Chapter 27, `spice-soi`: notes for the tests

Source: the old chapter 32 (`content.html`), a touch. Program: the CLI of the kit (`/var/tmp/book-kit/piperine`) and its
two hosts, 2026-12-25. Run folder: `/var/tmp/book-part3-runs/soi27` (the builder of the page is in `build/`).

## Kept as they were (tests stay)
- The listings `pd.msl`, `soi3.msl`, `b4soi.msl`, `hisim2.msl`, `hv.msl`, their seven commands and output blocks:
  rerun with the kit, the same to the last digit. Each listing now has a `<!-- cli-file: … -->` line and a "Save it as"
  sentence.

## New blocks
- **`pd.msl`, the upper part of the curve.** `piperine run pd.msl --analysis dc --sweep vd.dc --from 1 --to 1.8 --step
  0.2 --print floating.device.ids --print tied.device.ids --print floating.device.vbs`: five rows as printed. Assert
  the row at 1.8 V (`1.653768e-3`, `7.921124e-4`, `8.578166e-1`) and that the floating current is more than twice the
  tied one there.
- **Figure `fig-spice-soi-kink`.** Drawn from `piperine run pd.msl --analysis dc --sweep vd.dc --from 0 --to 2 --step
  0.05 --print floating.device.ids --print tied.device.ids --print floating.device.vbs` (the rows to 1.8 V; saved as
  `soi27/kink.out`). Claims of the text: the tied curve adds 38 µA per 0.2 V; the floating one dips between 1.05 V and
  1.15 V (`8.463091e-4`, `7.799013e-4`, `6.731743e-4`, then `7.011749e-4` at 1.2 V). The sentence on the model's
  saturation voltage rests on `--print floating.device.vdsat` over 0.9 V to 1.3 V: `3.255947e-1` at 0.9 V,
  `2.080687e-1` at 1.15 V.
- **Host box `runaway`** (after the figure): for four values of `alpha0`, from which drain voltage the floating
  transistor carries twice the tied one's current. Three tabs in `<div class="ways">`; `data-host-run="runaway"`,
  output `data-host-output="runaway"`. Run in the folder of `pd.msl` with `/var/tmp/book-kit/run-python.sh` and
  `run-rust.sh`; both hosts printed:

      alpha0  0e-10: never twice the tied current; at 1 V 1.030 times
      alpha0  1e-10: never twice the tied current; at 1 V 1.352 times
      alpha0  3e-10: twice the tied current from 1.95 V; at 1 V 1.381 times
      alpha0 10e-10: twice the tied current from 1.80 V; at 1 V 1.359 times

- **`soi3.msl`, the operating point.** `piperine run soi3.msl --analysis op --print floating.device.id --print
  floating.device.power --print floating.device.junction_kelvin --print tied.device.id --print tied.device.power
  --print tied.device.junction_kelvin`: six rows as printed. Hand value: `tob / (1.4 W/m·K · w · l)` = 28 571 K/W; times
  1.132 mW is 32.34 K, and 300.15 K + 32.34 K is the `3.324943e2` of the run.
- **Hand check of the loss** (text after the two old tables): tied transistor at 5 V, rise 47.87 K (`--print
  tied.device.junction_kelvin` in the first sweep gives `3.480161e2`); (348.0 / 300.15)^1.5 = 1.248; the tables give
  0.3351 / 0.4172 = 0.803.
- **`hv.msl` at low drain voltage.** `piperine run hv.msl --analysis dc --sweep vd.dc --from 0 --to 1 --step 0.25
  --param vg.dc=10 --print m1.device.ids`: five rows; 557 Ω at 1 V, 501 Ω at 0.25 V.
- **`hvswitch.msl`** ("Use case: a low-side switch on a 40 V rail", top `Switch`, `HisimHv1SelfHeating` with
  `coselfheat: 1`). `piperine run hvswitch.msl --analysis op --print d --print m1.device.ids --print rise`:
  `1.098742e0`, `1.945063e-3`, `4.273390e-2`. Hand values: 40 V · 557 / 20 557 = 1.08 V; 2.1 mW · 20 K/W = 0.042 K.
  `piperine run hvswitch.msl --analysis dc --sweep load.r --from 2000 --to 20000 --step 3000 --print d --print
  m1.device.ids --print rise`: seven rows as printed; assert the first (`3.084360e1`, `4.578202e-3`, `2.823596e0`:
  30.84 V · 4.578 mA · 20 K/W = 2.82 K) and the last.
- **"Common mistakes"**: `piperine run pd.msl --analysis op --print floating.ids` is `E0801`; a fifth connection on
  `Bsim3SoiPd` is `E0312` ("`Bsim3SoiPd` has 4 port(s), found 5 connection(s)").

## Changed text
- Goal box (three clauses), an opening question for each half, a "Choose it when" column, the three self-heating
  module names written out, `rt` and `ct` named before the command that sets them, references by id (26, 25, 19, 4,
  appendix A), "Where this goes".
- **Dropped claims.** The HiSIM limits said how long the first run of `HisimHv1` and `Hisim2` takes: gone (no run
  times). Three sentences that named ngspice with no parity cell behind them are gone: the `capmod: 3` capacitances
  of `Bsim3SoiFd`/`Bsim3SoiDd`, the term of the body bias `Hisim2` "drops when the bulk is forward-biased", and the
  substrate of a `…Substrate` module read as zero.
- **Claims that name ngspice and the cells behind them:** p-channel SOI with self-heating (ledger B3SOIFD-5,
  B3SOIDD-4, B4SOI-6); a DC sweep with self-heating (B3SOIPD-7, B3SOIFD-6, B3SOIDD-5); values shared between
  transistors of one size (B3SOIPD-3, B3SOIFD-3, B3SOIDD-3); `Soi3` only with six nodes (`soi/soi3/matrix.toml`); a
  transient from initial conditions in HiSIM (HSM-8); `Hisim2` below a body bias of −10.5 V (HSM-6).
- **Deck counts** (pairs `name.cir`/`name.msl`, the smoke folders left out): `bsim3_soi_pd` 131, `bsim3_soi_fd` 102,
  `bsim3_soi_dd` 113, `bsim4_soi` 603, `soi3` 85, together 1034; `hisim2` 863, `hisim_hv1` 749, `hisim_hv2` 811,
  together 2423. (`[[cell]]` entries: 135, 109, 119, 616, 87; 867, 752, 814. Smoke decks: 94 and 25.)

## Try it answers
1. `piperine run soi3.msl --analysis op --param floating.tob=800e-9 --print floating.device.id --print
   floating.device.power --print floating.device.junction_kelvin`: `3.267300e-4`, `9.801900e-4`, `3.561609e2`.
2. `piperine run pd.msl --analysis op --param floating.alpha0=0 --param tied.alpha0=0 --print floating.device.ids
   --print tied.device.ids --print floating.device.vbs`: `6.602339e-4`, `6.408765e-4`, `3.595010e-2`.
3. `piperine run hvswitch.msl --analysis op --param load.r=0.001 --param m1.rth0=1 --print d --print m1.device.ids
   --print rise`: `4.000000e1`, `4.148575e-3`, `3.318149e1`.

## Findings about the program
- **A sweep that ngspice finishes and Piperine does not.** `pd.msl` with `--param floating.alpha0=1e-8 --param
  tied.alpha0=1e-8`, `--sweep vd.dc --from 0 --to 2` at `--step 0.05` or `0.1`, ends with `E0505` (Newton, 500
  iterations, `Top.floating.device.unlimited_body_drain`); at `--step 0.25` it runs and ends at `2.266417e-1`.
  ngspice-47 runs the same deck at 0.05 V and ends at 2.26642e-01 (`soi27/ng/a8.cir`). The host box stops at
  `alpha0` 1e-9 for that reason.
- `pd.msl` with `--param vg.dc=0.8` and the sweep to 2 V in 0.1 V steps also ends with `E0505` (limiting on
  `Top.floating.device`).
- The floating-body curve of the default process dips between 1.05 V and 1.15 V. ngspice-47 prints the same curve
  to six digits (`soi27/ng/kink.cir`), so it is the model's; the page says so without naming ngspice, since no parity
  case holds this circuit.
- `floating.device.gds` of `HisimHv1` at low drain voltage (3.27 mS at 0.25 V) is not the slope of the terminal
  current against the terminal voltage (1.9 mS from the table): it is the channel's, inside the drift resistance.
  The page takes the on-resistance from the current and does not print `gds`.

## Not done
- No test or inventory row is written; the old seven blocks keep theirs.
- The history effect has no transient on the page (the limits say it needs one).

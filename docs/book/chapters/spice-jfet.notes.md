# spice-jfet (chapter 24, "JFETs, MESFETs and HFETs"): notes for the tests

Base: `content.html` lines 16079-16275 (old chapter 29). A touch: the JFET half is kept, the gallium-arsenide half
gets a measured curve and a use case. Runs made with `/var/tmp/round4-check/piperine-r5`, 2026-12-25, in
`/var/tmp/book-part3-runs/jfet` (new files in its `x/`). ngspice is ngspice-47 of `PATH`.

## Kept as they were (tests stay)
- `jfet.msl` (`Curves`), `regulator.msl`, `gaas.msl`, their three commands and outputs: replayed, the same to the last
  digit. Each listing now has a `<!-- cli-file: … -->` line and each output a `data-cli-output`; the texts are unchanged.
- The opening, the family table, "The parameters that matter" (one item changed), the figure of the curves, the
  regulator and its hand check, "Reading it back, and limits", the three items of "Limits" (they are the recorded
  deviations MESA-2, MESA-3 and the HFET and `Jfet2` entries of `deviations.md`, not the open list).

## New blocks
- **The deck of the JFET curve** (shown, not run: it is the one-gate form of `jfet.msl`).
- **`knee.msl`, `knee.cir`** ("A measured curve: where a MESFET saturates").
  `piperine run knee.msl --analysis dc --sweep vd.dc --from 0 --to 2.8 --step 0.4 --print m1.cd --print j1.id`: assert
  the eight rows. Hand values on the page: 100 mA × 1.02 × (1 − (2/3)³) = 71.78 mA at 0.4 V; 106 mA at 1.2 V; both
  at 110 mA at 2 V. `ngspice -b knee.cir` prints `7.177778e-02`, `1.060000e-01`, `1.100000e-01`, `1.140000e-01` at
  0.4, 1.2, 2.0 and 2.8 V (block marked `data-ngspice-output`, five lines of ngspice's page). Where ngspice is on
  `PATH` a test holds the four pairs under `ToleranceContract::DC_CURRENT`.
- **`stage.msl`** ("Use case: a gain stage between 50 Ω").
  `piperine run stage.msl --analysis op --print d --print m1.cd --print m1.gm --print m1.gds`: `2.285714e0`,
  `3.428571e-2`, `6.065934e-2`, `1.538462e-3`.
  `piperine run stage.msl --analysis ac --from 1e8 --to 1e11 --per-decade 2 --print d`: seven rows, the first
  `2.816058e0` at `1.791431e2` degrees.
- **Claim "fallen by 3 dB, to 1.99, at about 7.2 GHz":**
  `piperine run stage.msl --analysis ac --from 5e9 --to 1e10 --per-decade 40 --print d` has `2.014547e0` at
  7.071068e9 and `1.956776e0` at 7.491535e9; 2.816/√2 = 1.991 lies between. A test asserts the bracket.
- **Claim "262 small circuits: 40, 42, 27, 79, 43, 31":** the `[[cell]]` counts of `tests/spice/jfet/{jfet,jfet2}/matrix.toml`
  and `tests/spice/mesfet/{mesfet,mesa,hfet1,hfet2}/matrix.toml`. A test should count them.

## Changed text (claims to move)
- Goal box: the three clauses.
- `vt0`: the review asked why it is renamed. It is not renamed: ngspice's JFET param is `vt0` with the alias `vto`
  (`jfet2.msl` line 333 says so); the library keeps one name. The MOS levels keep `vto`, which is ngspice's name there.
- The `cd` / `id` note is now a paragraph in bold at the first `cd`, with the clash with the diode's `cd` named, and
  a row of the mistakes callout with the text of E0801 as printed for `--print m1.id`.
- The GaAs bullets: five became three; the params `kappa`, `delf`, `fgds`, `taud`, `taug`, `lfgam`, `hfgam` are left
  to appendix A. "Every one conducts" is gone.
- "the seven modules" → "the six modules" (the chapter has six; the listing places `Mesa` three times).

## Try it answers
- `piperine run regulator.msl --analysis op --print s --print j1.id --param r1.r=2000`: `8.020797e-1`, `4.010398e-4`.
  (`--param r1.r=2k` is refused, E0802 "it is not a number": the command line takes no SI suffix.)
- `piperine run stage.msl --analysis op --print d --print m1.cd --print m1.gm --print m1.gds --param m1.area=2`:
  `8.621023e-1`, `6.275795e-2`, `1.110333e-1`, `1.573220e-2`; the AC gain at 100 MHz is `3.105969e0`.

## Host box
`regulator`, after the JFET's limits: `/var/tmp/book-part3-runs/jfet/host/regulator.py` and `regulator.rs`, run with
the kit in `/var/tmp/book-part3-runs/jfet`; both print the nineteen lines of `host/regulator.py.out` (seventeen E12
values with the run and the square law, then `closest to 0.5 mA: 1500 ohm, 0.4919 mA, -1.6 %`). The command-line way
is `piperine run regulator.msl --analysis op --print j1.id --param r1.r=1500` (4.918779e-4).

## Findings about the program
1. `--param r1.r=2k` is refused ("it is not a number") while the same `2k` is a literal in MSL. A reader who has
   written `r: 1k` in the file will type it on the command line.
2. The MESFET reports its gate capacitances only as currents (`cqgs`, `cqgd`, zero at an operating point); the
   capacitance values that the AC analysis uses (`gate_source_capacitance`, `gate_drain_capacitance` in `mesfet.msl`)
   cannot be read. The hand check of the bandwidth has to estimate them from the card. ngspice has the same gap.

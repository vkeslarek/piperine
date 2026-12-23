# The oracle: ngspice-47 (T153)

Source: `~/Git/ngspice-47`, tag `ngspice-47`, commit `a80f6e3` (kept pristine). The build ran on a local clone (`/var/tmp/ngspice-47-src`), out of tree, in `/var/tmp/ngspice-47-build`, installed into `~/.local/opt/ngspice-47` without `sudo`.

## Tools built for it

| Tool | Version | Tarball sha256 |
| --- | --- | --- |
| GNU Bison | 3.8.2 (`~/.local/opt/bison`) | `9bba0214ccf7f1079c5d59210045227bcf619519840ebfa80cd3849cff5a5bf2` |
| flex | 2.6.4 (`~/.local/opt/flex`) | `e87aae032bf07c26f85ac0ed3250998c37621d95f8bd748b31f15b33c45ee995` |

The build ran with `PATH` led by `~/.local/opt/flex/bin:~/.local/opt/bison/bin` and `BISON_PKGDATADIR=~/.local/opt/bison/share/bison`.

## Configure line

`--prefix=$HOME/.local/opt/ngspice-47 --disable-debug --with-x=no --with-readline=no --enable-xspice --disable-osdi --disable-openmp` (KLU was enabled by configure).

**Deviation from the T153 text:** the task says `--disable-xspice`. With it, ngspice-47 does not compile (`cktsopt.c: 'OPT_ENH_RSHUNT' undeclared`, an upstream defect), so the build uses `--enable-xspice`. The XSPICE build needs flex (`ifs_lex.c`). No parity target uses a code model.

## Result

`~/.local/opt/ngspice-47/bin/ngspice --version` prints `ngspice-47`; the binary's sha256 is `7d7b1c908eb0896aab95fb15e0040b55699e24006eecc170f8c7d2b73e804af1`. The system package (`/usr/bin/ngspice`, 44.2, KLU) is untouched.

## Proof that 44.2 and 47 agree

| Run | ngspice-44.2 | ngspice-47 (`PIPERINE_NGSPICE`) |
| --- | --- | --- |
| `cargo test -p piperine-parity` (every target) | all pre-existing targets pass; the 10 new `spice::scaffold` real-oracle tests fail by the version gate, as designed | every target passes, 0 failed |
| `cargo test -p piperine --test scenarios` | 26 passed | 26 passed |

No quantity passes on one release and fails on the other. No tolerance was touched.

## The link: NOT installed

`~/.local/bin/ngspice` is not made. The agent that ran this was refused the `ln -s` by the permission check of its session, and does not work around a refusal. To select ngspice-47 as the default oracle, run once:

    ln -s ~/.local/opt/ngspice-47/bin/ngspice ~/.local/bin/ngspice

Until then every 47 run sets `PIPERINE_NGSPICE=$HOME/.local/opt/ngspice-47/bin/ngspice`. To undo: remove the link; delete `~/.local/opt/ngspice-47`.


## A defect of ngspice-47: its 1/f noise (`trnoise`, `TRNOISE(.. NALPHA NAMP ..)`)

For the user, recorded 2026-12-11 (verification round 2, R2-1). `src/frontend/trannoise/1-f-code.c`, `f_alpha`, lines 77-78 (the FFTW build, the one this oracle takes: its log says "32778 1/f noise values", not a power of two) multiply the two in-place real-to-complex transforms as

    out[i][0] = hfa[i]*wfa[i] - hfa[i+1]*wfa[i+1];
    out[i][1] = hfa[i]*wfa[i+1] + hfa[i+1]*wfa[i];

but the transform of a real sequence stored in place keeps complex bin `i` at `[2i]` and `[2i+1]`, so neighbouring bins' real and imaginary parts are mixed. Kasdin's method (the paper cited in the file) filters white noise by `h_k` with `h_0 = 1`, `h_k = h_{k-1} (nalpha/2 + k - 1) / k`; the result has the density `namp^2 / |2 sin(w/2)|^nalpha` per sample.

Measured against that closed form (band power of a run of 32768 samples over the closed form): ngspice-47 gives 1.5, 1.9 and 2.3 at `nalpha` 0.6, 1 and 1.5, its top bands lower (a numpy replica of the two lines gives 1.47-1.49, 1.9-2.0 and 2.0-2.4); the correct product gives 1.00. The non-FFTW build (Green's FFT, a power-of-two length) would give another number.

The library follows the closed form (`flicker_deviation` in `std/spice/source/waveform.msl`), not the defect. The twin is held to the closed form by `the_flicker_bank_has_the_closed_form_density_from_the_angle_of_nfmin_to_pi` (the bank, deterministic, under `FLICKER_BANK`, a derived bound of 7.7e-4 from the angle of `nfmin` to pi) and `the_flicker_noise_has_the_closed_form_spectrum` (the output, six bands, under `STATISTICAL`); the three ngspice cells of `tests/spice/source/statistics` are recorded deviations citing these lines.

## The oracle's Meyer gate charge (T68, recorded 2026-12-11)

`mos1load.c` 778-822 (`DEVqmeyer` and `CKTstate1`) integrates the gate charge as `q_n = q_{n-1} + (v_n - v_{n-1})(c_n + c_{n-1})/2`, the average of the Meyer capacitance at two accepted time points. The gate-charging cell therefore waits for need SC21 (tasks.md) or a recorded deviation, and is held as a recorded reason in `tests/spice/mosfet/gate_charging/matrix.toml`. When the cell returns, its comparison starts at about 4 ns: ngspice's first steps differ from the analytic charge by 4 to 8 percent, an RC effect of the roughly 4 ns time constant (100 Ohm against the gate capacitance), gone by about 4 ns. That start is derived from the time constant, not fitted: the earlier 20 ns start hid the disagreement of 19 to 20 ns (`v(g)` 0.41 to 0.44 V, 1.2 to 1.8 times `TRAN_VOLTAGE`). The twin, with `.tran 1n 400n 4n 1n`, is in `tests/spice/pending/mosfet_gate_charging`, which no test runs.

## A defect of ngspice-47: the switches in AC and noise (`sw`, `csw`, recorded 2026-12-22)

`sw/swload.c` lines 62-64 (and `csw/cswload.c` the same) set the state of a small-signal load (`MODEINITSMSIG`, which
`noisean.c` line 217 and `acan.c` line 148 run through `CKTload`) to `CKTstate1`. A plain operating point never writes
`CKTstate1` (`cktsetup.c` line 193 allocates it zeroed; only `dctran.c` line 318 and `dctrcurv.c` line 432 copy into it),
so the state is 0, `REALLY_OFF`, and every switch is open in AC and noise whatever its operating point.

Measured (installed ngspice-47, the twins of `tests/spice/switch/switches`, noise of `v(a)` from 1 kHz): `noise_closed`,
`noise_current`, `noise_open` and `noise_open_in_band` all print `onoise_spectrum[0] = 1.170437e-09`, the open
switch's value; an AC run of a closed switch gives `vm(out) = 0.999` where its operating point gives `v(out) = 0.0495`.
The e2e twin `noise_switch` records the same defect (`tests/parity/noise.rs` lines 155-165).

The library follows the state: the density is `4 k T` times the present conductance. The two closed-switch cells are
recorded deviations, held to the closed form `4 k T / ron` into `1k || ron` by
`the_closed_switch_has_the_thermal_noise_of_its_on_resistance` and
`the_closed_current_switch_has_the_thermal_noise_of_its_on_resistance` (`tests/parity/spice/switch.rs`).

## A defect of ngspice-47: a diode's power without a series resistance (`dio`, recorded 2026-12-22)

`dio/diosoachk.c` lines 72-75 and `dio/dioask.c` lines 104-107 compute the dissipated power as
`id · vd + id² / DIOtConductance`, and `DIOtConductance` is 0 when `rs` is 0 (the default), so the power is `inf`:
`@d1[p]` prints `inf` for any default diode with a current, and with `.option warn` the `pd_max` check warns at every
point. The library takes the series term as 0 without a series resistance (`dissipated_power` in
`std/spice/diode/diode.msl`), the physical value `id · vd`. No cell reads `@d1[p]` of a diode without `rs`; the
`reported` cells give `rs`.

## A defect of ngspice-47: the charge of a separate sidewall diode (`dio`, `rsw` given, recorded 2026-12-22)

`dio/dioload.c` lines 596-597 store `deplcapSW`, the sidewall's depletion *capacitance*, in the charge state
`DIOcapChargeSW`, which `NIintegrate` (line 668) then differentiates as a charge: the transient current of a separate
sidewall is `d(C(v))/dt` instead of `C(v) dv/dt`. AC is right (`dioacld.c` line 48 uses the capacitance). The library
integrates the depletion charge (`separate_sidewall_charge` in `std/spice/diode/diode.msl`).

Measured (installed ngspice-47, the pulse of `tests/spice/diode/diodes/sidewall_charge`): the diode with `pj=2 jsw=1e-14
rsw=2 cjp=2p` gives `v(out)[115] = -1.00000` (11.5 ns), its explicit equivalent, a second diode `is=2e-14 rs=1 cjo=4p
vj=1 m=0.33` beside the bottom one, gives `-0.832335`. The cell `sidewall_charge` compares the library's single diode with
that explicit equivalent, so ngspice is the oracle of the right physics; the bottom grading `mj` is set to the sidewall's
0.33 so that the linearized charge above `fcs`, which ngspice builds with the bottom's `F1` (`dioload.c` line 559), is the
same in both.

## ngspice-47's `@d1[capcur]` at an operating point is a capacitance (`dio`, recorded 2026-12-22)

`dio/dioload.c` lines 610-611 write `capd`, the capacitance, into the state `DIOcapCurrent` under `MODEINITSMSIG`, and
`dioask.c` lines 91-93 return that state as `capcur`. Measured: `reported.cir` of `tests/spice/diode/diodes` prints
`@d1[capcur] = 2.6055467444e-10`, equal to `@d1[cd]`. The library's `capcur` is the capacitive current
`ddt(charge)`, 0 at an operating point; it has a meaning only in a transient, which the walker does not read variables
in. No cell compares `capcur`.

## Defects of ngspice-47 met by lane b's matrices (recorded 2026-12-22, fix round 1)

Each is a recorded deviation (design §6.5, spec SPM-28): the cell is a reason cell that cites the lines, the case is kept
as written, and the library computes the consistent value. The user is informed in the phase report.

| Cell | ngspice-47 source | What ngspice computes | Size, measured with the installed ngspice-47 |
| --- | --- | --- | --- |
| `bipolar/characteristics/quasi_saturation_transient` (`TRAN_VOLTAGE`) | `bjt/bjtload.c` 956-957 (the charge integrated at 813-816) | the right-hand side of the external epitaxial charge `Qbcx` is `-m cbcx`, without `-gbcx vbcx` and without the type factor | against a copy of the build patched to `type (cbcx - gbcx vbcx)` (kept at `/var/tmp/sm-b-fix1-ngspice/`): `v(out)` up to 0.308 V at 300 ns (0.4326 stock, 0.1246 patched), `v(b)` up to 2.15 mV; the stock error grows as the step shrinks (`gbcx = ag0 C`); with `pw` 100 ns the stock build stops at the falling edge (112 ns), the patched one does not |
| `mesfet/mesa/ac_level4` (`AC_MAGNITUDE`, `AC_PHASE`) | `mesa/mesaacl.c` 46-50; `mesa/mesaload.c` ~900-990 (`mesa3`) | the small-signal `gm`, `gds` are rebuilt from fields `mesa3` never stores (zero-allocated), so the level-4 AC has `gm = gds = 0` | `vm(d)` = 1.77e-5 at 1 kHz, where ngspice's own `@z1[gm]` = 2.93e-3 S and `@z1[gds]` = 3.63e-4 S give about 2.1 V/V: five orders |
| `jfet/jfet2/dispersion_ac_inverse` (`AC_MAGNITUDE`) | `jfet2/jfet2load.c` 202-206; `jfet2/jfet2acld.c` 50-53 | the operating point folds `gm`, `gds` for the inverse mode, but `PSacload` reads the unswapped `vgs`, `vgd` | against ngspice with drain and source swapped (an exact mirror: `rd = rs`, `cgs = cgd`, `acgam = 0`): up to 1.30 % on `v(g)` at 100 MHz, 0.98 % on `v(s)` at 25 MHz; phase 0.0065 and 0.0109 rad |

Inconsistencies of ngspice that no cell meets today (no ledger entry; an entry is due when a cell reaches them):
- Mesa level 2 with `alpha != 0`: `mesaacl.c` 51 drops `gmmadd dvgtvgs` from `gm` (`mesaload.c` 668-682); only DC twins set `alpha`.
- `ggs`/`ggd` of Mesa and the HFETs use `(1 - arg)` where the derivative is `(1 + arg)` (`mesaload.c` 304, 311; `hfetload.c` 286, 295; `hfet2load.c` 193, 197): measured below the contracts (`mesa/ac_level2` `AC_PHASE` 9.2e-5 rad against the 1e-4 abstol: at risk; the others 1e-5 relative or less).
- HFET inverse-mode `gm` not negated (`hfetload.c` 302-305): every AC cell is forward.
- Vdmos `dbetapdvgs` below threshold (`vdmosload.c` 373, 383): about `-0.5 theta ksubthres` relative on `gm` in weak inversion; no AC/noise twin sets `theta` there.
- Vdmos reverse-mode `gds` carries the `lambda` term with the raw `vds` (`vdmosload.c` 365-367, 379-384); every `lambda` twin is forward.
- Bjt reported `is` is 0 in an equilibrium solve (`bjtask.c` 248-252) though `ie` holds `cdsub`; an SC3 reason cell today.
- Bjt `bfactor` declared once per `BJTtemp` call (`bjttemp.c` 31): an unknown `tlev` inherits the previous instance's factor.

### The library's differences with no failing cell (ledger BJT-2, VDMOS-1, BJT-3)

- **BJT-2.** `bjtask.c` 248-252: `@q1[is]` in an operating point is 0 (the field is filled only in a transient), while
  `@q1[ie]` includes `cdsub`; read off the source, not run: the value has no cell until SC3.
- **VDMOS-1.** `vdmosload.c` 638-643: `VdevTemp` takes the thermal nodes as absolute degrees Celsius, so a resistor
  from `tcase` to ground pins the case near 0 °C (`examples/vdmos/self-heating.sp`); the library's nodes carry the rise
  over the ambient, so the same circuit holds the case at the ambient. Every electrical value agrees for a network
  that refers its thermal nodes to the ambient; the node values differ by the ambient in degrees Celsius.
- **BJT-3.** Run with the installed ngspice-47 (fix round 1): a card with `tlev=2` gives at `.op` only the `gmin`
  currents (`v(c)` = 5.0 in `temperature_law_outside`), and `tlevc=2` an operating point of the currents alone
  (`capacitance_law_outside`). The `tlevc=2` card run in `.ac dec 2 1k 1meg` prints `vm(c)` = nan at every point, and in
  `.tran 1n 20n` stops: "Timestep too small; initial timepoint: trouble with qm-instance q1" (checked 2026-12-22).

## The HFET one-point charge step against `c * ddt(v)` (round 2, 2026-12-22, by hand)

ngspice (`hfet1/hfetload.c` 321-336, `hfet2/hfet2load.c` 225-234) steps the gate charge from the last accepted point,
`q_n = q_{n-1} + C_n (v_n - v_{n-1})` with `C_n = C(v_n)`, and the integrator turns the state `q` into the current
(`NIintegrate`, 362-367). The candidate restatement `c * ddt(v)`, with `c = ddx(q_model, v)` in `analog`, gives the
current `C_n D[v]_n`, where `D` is the solver's discrete derivative. Write `Δv_n = v_n - v_{n-1}`, so `Δq_n = C_n Δv_n`.

- **Backward Euler** (`D[x]_n = Δx_n / h`): `D[q]_n = C_n Δv_n / h = C_n D[v]_n`. Exact, as is any first step.
- **Trapezoid** (`D[x]_n = 2 Δx_n / h - D[x]_{n-1}`): `D[q]_n = 2 C_n Δv_n / h - D[q]_{n-1}`, and
  `C_n D[v]_n = 2 C_n Δv_n / h - C_n D[v]_{n-1}`. With `D[q]_{n-1} = C_{n-1} D[v]_{n-1}` (induction) the difference is
  `(C_n - C_{n-1}) D[v]_{n-1}`: the previous current is taken at the far end of the step.
- **BDF2**, TR-BDF2's second stage (`D[x]_n = a0 x_n + a1 x_{n-1} + a2 x_{n-2}`, `a0 + a1 + a2 = 0`, so
  `D[x]_n = a0 Δx_n - a2 Δx_{n-1}`): `D[q]_n = a0 C_n Δv_n - a2 C_{n-1} Δv_{n-1}`, `C_n D[v]_n = a0 C_n Δv_n - a2 C_n Δv_{n-1}`;
  the difference is `a2 (C_n - C_{n-1}) Δv_{n-1}`.

So `c * ddt(v)` equals the one-point step only where `C` does not move over a step or the rule looks back one point; the
HFET gate capacitance moves with `v(gate, source)` through every transient twin, so it is not ngspice's number, and
SC24 stays (tasks.md, the row's round-2 note).

## A defect of ngspice-47: the BSIM1 and BSIM2 channel and flicker noise (`b1noi.c`, `b2noi.c`)

For the user, recorded 2026-12-22 (spice-models fix round 1 of lane c; review ruling R1, deviation BSIM-1). `bsim1def.h`
204 and 210 define `B1cd` as `B1states+ 4` and `B1gm` as `B1states+ 7`, and `b1noi.c` 91 and 98 read `inst->B1gm` and
`inst->B1cd`: the instance's offset in the state vector plus 7 or 4, not the transconductance or the drain current. The
same in `bsim2def.h` 139, 145 and `b2noi.c` 91, 98. The resistances' noise (`b1noi.c` 81-87) reads real conductances.

Measured by the review (ngspice-47, one transistor, its drain load 1 kOhm):

- BSIM1, the gate at 0 V (drain current 1e-11 A): `onoise_m1_id` = 2.781276e-07 V/sqrt(Hz); `sqrt(4 k T 2/3 7) 1k` =
  2.7812762e-07, the channel noise of a `gm` of 7, the state index.
- BSIM1 with `kf = 1e-26`, `af = 1`: the flicker output is that of `|cd| = 4`, the other index.
- BSIM2: the channel density is the same at 0.145 mA and at 1.14 mA, and its square over `4 k T 2/3` is 7.00.

The library follows the closed forms, `8/3 k T |gm| m` and `kf m |cd|^af / (f weff leff cox^2)`, with the device's own
`gm` and `cd`. The twins `tests/spice/bsim/analytic/bsim{1,2}_noise.msl` are held to them by
`the_bsim1_channel_and_flicker_noise_equal_their_closed_forms` and its BSIM2 twin; the matrices compare the resistances'
sources alone (`noise_resistances`, `onoise(m1.rd)` and `onoise(m1.rs)`), and keep a reason for the other two.

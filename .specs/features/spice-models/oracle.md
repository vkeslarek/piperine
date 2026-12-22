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

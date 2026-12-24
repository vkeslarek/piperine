# Interface page: line (`std::spice::line`)

The lossless transmission line. Written by T40 from design §3, `interface-review.md`, `models/line.md`, and the ngspice-47 files `tra/*`. Columns as in `passive.md`. The uniform RC line is T46's, the lossy lines (`ltra`, `txl`, `cpl`) are phase 10's.

## `LosslessTransmissionLine(p1, n1, p2, n2)`

ngspice: element `T`. The method of characteristics: each end is a source of `z0 · i + v_other + z0 · i_other` seen through a delay `td`, so a wave sent into one end arrives at the other after `td`. In AC the transfer is `exp(−jω·td)`; in DC the line is a through connection (the two ends equal, the currents opposite).

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `z0` | `z0`, `zo` | `f64`, required | Ω | Characteristic impedance. | required | `z0 > 0.0` |
| `td` | `td` | `Option<f64>` | s | Transmission delay; left out, `nl / f`. | computed default | `td > 0.0` |
| `f` | `f` | `f64 = 1e9` | Hz | Frequency at which `nl` is given. | default | `f > 0.0` |
| `nl` | `nl` | `f64 = 0.25` | — | Normalized length (wavelengths) at `f`. | default | `nl > 0.0` |
| `v1` | `v1` | `Option<f64>` | V | Initial voltage at end 1. | option | none |
| `i1` | `i1` | `Option<f64>` | A | Initial current at end 1. | option | none |
| `v2` | `v2` | `Option<f64>` | V | Initial voltage at end 2. | option | none |
| `i2` | `i2` | `Option<f64>` | A | Initial current at end 2. | option | none |

## `UniformRcLine(p1, p2, reference)`

ngspice: element `U`, `.model … urc` (`urc/`). A uniform distributed RC line expanded at elaboration into `n` lumps with ngspice's geometric progression of ratio `k`: lump `i` has the resistance `prop_i · r1` between the low rails and between the high rails, and `prop_i · c1` (or a reverse diode of area `prop_i`) from each rail node to the reference, `prop_i = k^(i - 1)`. `p1` and `p2` are the two ends; `reference` is ngspice's `Ref` (ground in most circuits; a port, design §3.1 rule 5). `l` and `n` are structural: they set the number of lumps and so the circuit (§8.2.7).

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `l` | `l` | `f64`, required | m | Length of the line. ngspice leaves it unchecked and a zero length makes zero resistances; it is refused. | required | `l > 0.0` |
| `n` | `n` | `Option<u32>` | — | Number of lumps; left out, from `fmax`: `max(3, floor(ln(wnorm·((k − 1)/k)²) / ln k))`, and 3 when `wnorm = fmax·r0·c0·2π` is below 35 (`urcsetup.c`). | computed default | `n.is_none() \|\| n.unwrap_or(1) >= 1` |
| `k` | `k` | `f64 = 1.5` | — | Propagation constant: the ratio of the geometric progression of the lumps. | default | `k > 1.0` |
| `fmax` | `fmax` | `f64 = 1e9` | Hz | Maximum frequency of interest, which sets the number of lumps when `n` is left out. | default | `fmax > 0.0` |
| `rperl` | `rperl` | `f64 = 1000.0` | Ω/m | Resistance per unit length. | default | `rperl > 0.0` |
| `cperl` | `cperl` | `f64 = 1e-12` | F/m | Capacitance per unit length. | default | `cperl > 0.0` |
| `isperl` | `isperl` | `Option<f64>` | A/m | Saturation current per unit length; given, each capacitor is a diode with `cjo` the lump's capacitance, `rs` the lump's series resistance and `is` this current times the length share, and left out the lumps are plain capacitors. | option (structural) | none |
| `rsperl` | `rsperl` | `f64 = 0.0` | Ω/m | Diode resistance per unit length (`rd = l · n · rsperl`, the `rs` of the diode of each lump); used only with `isperl`. | default | `rsperl >= 0.0` |

The lump count of ngspice and the resistances are written in the order of `urcsetup.c`: `r0 = l·rperl`, `c0 = l·cperl`, `i0 = l·isperl`, `r1 = r0(k − 1)/(2k^n − 2)`, `c1 = c0(k − 1)/(k^(n−1)(k + 1) − 2)`, `i1 = i0(k − 1)/(k^(n−1)(k + 1) − 2)`.

## `UniformRcLump(low, high, reference)`

No device of ngspice, and not `pub`: one lump of `UniformRcLine`, which places the first and each lump the next. `UniformRcLine` computes every param from its own.

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `index` | none | `u32`, required | — | The lump's number, from 1. | required | — |
| `count` | none | `u32`, required | — | The number of lumps of the line. | required | — |
| `proportion` | none | `f64`, required | — | The factor of this lump's values over the first's, `ratio^(index - 1)`, as the product ngspice accumulates. | required | — |
| `ratio` | none | `f64`, required | — | The ratio of the progression, the line's `k`. | required | — |
| `resistance` | none | `f64`, required | Ω | The resistance of the first lump. | required | — |
| `capacitance` | none | `f64`, required | F | The capacitance of the first lump, or the `cjo` of its diodes. | required | — |
| `saturation` | none | `Option<f64>`, required (may be `None`) | A | The saturation current of the first lump's diodes; left out, the lumps are capacitors. | required | — |
| `diode_resistance` | none | `f64`, required | Ω | The series resistance of every diode. | required | — |

## Ngspice parameters with no param

| ngspice | Device | Row of design §3.9 |
| --- | --- | --- |
| `ic` (the vector `v1, i1, v2, i2`) | tra | `ic-vector`: the four params `v1`, `i1`, `v2`, `i2` |
| `rel`, `abs` (breakpoint tolerances of the derivative) | tra | `read-only`: what the solver's own step control does |
| `urc` (the model keyword) | urc | `model-keyword` |
| `pos_node`, `neg_node`, `gnd` (read-only node numbers) | urc | ports |

## Decisions taken (T40, 2026-12-11)

1. **`td` and `f` with `nl` are one choice under the `where`s**: `td` given is the delay; else it is `nl / f`, as `tratemp.c`. `f` and `nl` keep ngspice's defaults (1 GHz and a quarter wave), so a line with only `z0` has a delay of 0.25 ns.
2. **The four initial conditions are `Option`**: given, they seed the history in a transient that starts from them (`uic`); left out, the operating point gives them (`traload.c`, `MODEINITTRAN`).
3. **`z0` positive**: ngspice refuses a missing `z0`; a non-positive one is refused by `where` as well, since the conductance `1 / z0` of the model is read.

## `LossyTransmissionLine(p1, n1, p2, n2)`

ngspice: element `O`, `.model ... ltra` (`ltra/`). The lossy line of Lee and Rohrer's transient model: each port quantity is a present term, a term of the far port one delay earlier, and convolutions of the port quantities with the impulse responses `h1'`, `h2`, `h3'`. The module is the one `convolve` (design 15) is built for.

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `r` | `r` | `f64 = 0.0` | Ω/m | Resistance per metre. | default (ngspice warns and assumes zero) | none |
| `l` | `l` | `f64 = 0.0` | H/m | Inductance per metre. | default (ngspice warns and assumes zero) | none |
| `g` | `g` | `f64 = 0.0` | S/m | Conductance per metre. | default | none (the `where` of `c`) |
| `c` | `c` | `f64 = 0.0` | F/m | Capacitance per metre. | default | `g == 0.0 \|\| (r != 0.0 && c == 0.0 && l == 0.0)`: the last of the four (design §3.5 rule 3); ngspice: "Nonzero G (except RG) line not supported yet", fatal |
| `len` | `len` | `f64`, required | m | Length of the line. | required | `len > 0.0` |
| `interpolation` | `lininterp`, `quadinterp`, `mixedinterp` | `LineInterpolation = LineInterpolation::Quadratic` | — | How the history is interpolated between accepted points: `Linear`, `Quadratic`, `Mixed` (linear where the quadratic result looks unacceptable). | default (ngspice: quadratic) | none |
| `step_control` | `steplimit`, `nosteplimit` | `LineStepControl = LineStepControl::StepLimit` | — | `StepLimit` limits the step to the delay of the line (`ltratrun.c`); `NoStepLimit` does so only after a changing slope (the test of `rel`, `abs`). | default (ngspice: step limit) | none |
| `nocontrol` | `nocontrol` | `bool = false` | — | No truncation-error step control. | flag | none |
| `truncnr` | `truncnr` | `bool = false` | — | Use Newton-Raphson iterations for the step calculation of the truncation error. | flag | none |
| `truncdontcut` | `truncdontcut` | `bool = false` | — | Do not limit the step to keep the errors of the impulse-response calculation low. | flag | none |
| `compactrel` | `compactrel` | `Option<f64>` | — | Relative tolerance of the straight-line check that gives the safe step (ngspice drops history by it only under `.options trytocompact`, off by default; the library drops none); left out, the run's relative tolerance (ngspice: zero means `reltol`). | computed default | none: zero is the run's tolerance (`ltraset.c` 49-52) |
| `compactabs` | `compactabs` | `Option<f64>` | V or A | Absolute tolerance of the same check; left out, the run's absolute tolerance. | computed default | none: zero is the run's tolerance |
| `rel` | `rel` | `f64 = 1.0` | — | Relative tolerance of the test of a changing wave slope that places a step one delay later with `nosteplimit` (`ltratrun.c` 75-78). | default (decision 7) | none |
| `abs` | `abs` | `f64 = 1.0` | V/s or A/s | Absolute tolerance of the same test. | default (decision 7) | none |
| `v1` | `v1` | `Option<f64>` | V | Initial voltage at end 1. | option | none |
| `v2` | `v2` | `Option<f64>` | V | Initial voltage at end 2. | option | none |
| `i1` | `i1` | `Option<f64>` | A | Initial current at end 1. | option | none |
| `i2` | `i2` | `Option<f64>` | A | Initial current at end 2. | option | none |

### The four cases and their kernels

`ltraset.c` classifies the line by which of `r`, `l`, `g`, `c` are nonzero; the module does the same in its body by `if`, and each case passes its own kernels to `convolve` (`second_integral`, `steady`, `response`):

| Case | Nonzero | Kernels convolved | Notes |
| --- | --- | --- | --- |
| LC (lossless) | `l`, `c` | none | `td = len sqrt(l c)`, `z0 = sqrt(l / c)`; only the delayed far-port term, as `LosslessTransmissionLine`. |
| RLC | `r`, `l`, `c` | `h1'`, `h2`, `h3'` | `alpha = beta = r / (2 l)`; `h1'(t) = alpha e^{-beta t} (I1(alpha t) - I0(alpha t))`; `h2(t) = alpha^2 T e^{-beta t} I1(x)/x` and `h3'(t) = alpha e^{-beta t} (alpha t I1(x)/x - I0(x))`, with `x = alpha sqrt(t^2 - T^2)`, both zero before the delay `T`. The second integrals are the closed forms `LTRArlcH1dashTwiceIntFunc` and `LTRArlcH3dashIntFunc` of `ltramisc.c` (`h2` is integrated against the interpolated history by the model). Steady values: `h1' -> -1`, `h2 -> 1 - e^{-beta T}`, `h3' -> -e^{-beta T}`. |
| RC | `r`, `c` | `h1'`, `h2`, `h3'` of the RC forms | `cbyr = c / r`, `rclsqr = r c len^2`; second integrals `sqrt(4 cbyr t / pi)` (`h1'`), `(t + rclsqr / 2) erfc(sqrt(rclsqr / 4t)) - sqrt(t rclsqr / pi) e^{-rclsqr / 4t}` (`h2`), `sqrt(cbyr) (2 sqrt(t / pi) e^{-rclsqr / 4t} - sqrt(rclsqr) erfc(sqrt(rclsqr / 4t)))` (`h3'`); steady values 0, 1, 0. |
| RG | `r`, `g` | none | A resistive two-port: no history, no convolution. |

Refused as ngspice refuses them (`ltraset.c`, fatal): the RL case (`r`, `l` only: "RL line not supported yet"), any `g` nonzero with `c` or `l` nonzero ("Nonzero G (except RG) line not supported yet"), and fewer than two of `r`, `l`, `g`, `c` nonzero. The module refuses these by `where` on the params and by a refused case in the body, never by a silent fallback.

## `SingleLossyTransmissionLine(p1, p2)`

ngspice: element `Y`, `.model ... txl` (`txl/`). A lossy line with each end referred to ground (as ngspice): a rational (Pade) approximation of the propagation function and of the characteristic admittance, a delay, and the residual currents.

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `r` | `r` | `f64`, required | Ω/m | Resistance per length. | required (ngspice: fatal if not given) | none: zero and negative values run in ngspice-47 (measured) |
| `l` | `l` | `f64`, required | H/m | Inductance per length. | required | none: raised to 1e-12 (`txlsetup.c` 262) |
| `c` | `c` | `f64`, required | F/m | Capacitance per length. | required | `c > 0.0`: ngspice-47 aborts the run at zero (measured) |
| `g` | `g` | `f64`, required | S/m | Conductance per length. | required (ngspice: fatal if not given; zero is allowed) | none |
| `length` | `length` | `f64`, required | m | Length of the line. | required: the model's `length`; ngspice lets the instance's override it, one param here | `length > 0.0`: zero is fatal (`txlsetup.c`) and a negative length crashes ngspice-47 (measured, fix round 4: a segmentation fault, lossy and lossless) |

**Decision (fix round 3, TXL-2):** a distortionless lossy line (`g / c == r / l`, not lossless) is refused by name at elaboration; ngspice refuses it too, exiting at setup with "Gaussian elimination fails during setup of TXL" (fix round 4, finding 65). A line lossy by `g` alone (`r = 0`, `g >= 1e-2`) is refused too, where ngspice stops at the initial timepoint (fix round 5, finding 73).

**Decision (fix round 5 and the follow-ups of round 6, TXL-4, PARA REVISÃO):** a line whose Padé form has a pole in the right half plane because its loss is too heavy for it (`(r length / Z0 + g length Z0) / 2` above about 3.3, not on every such line) is refused by name at elaboration, as is such a mode of `CoupledTransmissionLines` on the per-mode path; ngspice runs it and its voltages grow without bound. A growing pole that a zero cancels (`|residue / pole|` under 1e-12: every line with `g / c` within about 3 % of `r / l` that has one) is rounding, not part of the line: its term is dropped and the line runs.

**Decision (fix round 4, TXL-3, CPL-8):** a transient of either line starts from its operating point: before a delay the delayed voltages and currents are the operating point's; `txlload.c` and `cplload.c` hold the delayed currents at zero, an ngspice bug, so the two sine twins are reason cells held to the line by Fourier synthesis.

## `CoupledTransmissionLines<const N: usize>(near, far)`

ngspice: element `P`, `.model ... cpl` (`cpl/`). `N` coupled lines, each end referred to ground; `near: [Electrical; N]`, `far: [Electrical; N]`. Each mode of `L` and `C` (the voltage modes `Tv`, by ngspice's Jacobi rotations) is a single lossy line with `txlsetup.c`'s approximation, so `N = 1` is `SingleLossyTransmissionLine`; where the loss couples the modes, the line runs the modes' delays, the poles of their Padé forms (mirrored into the left half plane where one is not: fix round 5, finding 69) and three extra real poles per mode, with every entry of its characteristic admittance and propagations fitted by least squares to the exact line, exact at infinite frequency and to first order at equilibrium (deviation CPL-1, ruling (d): ngspice's own `cplsetup.c` is neither the line nor its series at ordinary loss). **Decision (fix round 3, CPL-6): a coupled loss with no shunt conductance runs with a singular `R`** (a shared return): its equilibrium takes no root of `R`; a leaky line over a singular `R` runs too (fix round 4b, finding 64), and only a leaky line whose `R` and `G` are both singular is refused by name, as is an `R` or a `G` not positive semidefinite; a distortionless mode runs by its closed form (`sqrt(C/L)`, `e^(-sT) e^(-rho T)`: fix round 4, finding 64), and every refusal of a mode names `cpl:`. **Decision (fix round 3, CPL-5): the setup checks its own fit** in four reference circuits (50 ohms at the near ends, each line driven in turn by 1 V; the far ends 50 ohms, open, shorted or 5 pF: fix round 4b, finding 59) and refuses a line whose end voltages miss the exact line's by more than the stated accuracy, 1e-2 V (`ToleranceContract::COUPLED_LINE_FIT`, PARA REVISÃO), by name at elaboration, the message naming the band of the error. The bound is of the frequencies the check takes, 121 of them; between them up to 2.6e-2 V was measured (14 of 503 accepted random lines are above 1e-2 V there). **The accuracy is that of near ends of about 1 kohm or less (fix round 5, finding 71, PARA REVISÃO)**: behind higher impedances a coupled loss with no shunt conductance is up to 0.27 V off for a 1 V drive at 0.1 to 60 kHz (near ends of 10 kohm: up to 6.4e-2 V; the table is in deviation CPL-5). **Decision (fix round 4b, CPL-9, PARA REVISÃO): a coupled loss with no shunt conductance is not passive at low frequency** (up to about 20 MHz on the measured lines, 240 MHz over a shared return; the even admittance is short of passive by at most 8.4e-6 S). The setup shows the fitted line stable in the four reference circuits or refuses it by name; another circuit is not covered, and a conductance to ground at each end above that figure restores the passivity of the even part. Only the diagonal of `r` is raised to 1e-4 ohm/m (CPL-3); the equilibrium is `v_far = v_near - r length i_near` with the whole matrix (CPL-4).

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `r` | `r` | `[[f64; N]; N]`, required | Ω/m | Resistance per length matrix. | required (ngspice: fatal if not given) | `r[i][j] == r[j][i]` |
| `l` | `l` | `[[f64; N]; N]`, required | H/m | Inductance per length matrix. | required | `l[i][j] == l[j][i]` |
| `c` | `c` | `[[f64; N]; N]`, required | F/m | Capacitance per length matrix. | required | `c[i][j] == c[j][i]` |
| `g` | `g` | `[[f64; N]; N]`, required | S/m | Conductance per length matrix. | required | `g[i][j] == g[j][i]` |
| `length` | `length` | `f64`, required | m | Length of the lines. | required: the model's `length`; the instance's overrides it in ngspice, one param here | `length > 0.0` |

**Decision (fix round 3, CPL-7): `N = 1` is `SingleLossyTransmissionLine`** in its transient equations, its step control (the step capped only when a mode is lossy) and its operating point (the series resistance of `r` as written). Three differences remain, exactly (a negative `length` is refused by both since fix round 4, finding 68: ngspice-47 crashes on it as `txl` and as `cpl`): `c <= 0` is refused by both, by `txl`'s `where` and by ngspice's `cpl` message at setup; and where `r < 1e-4` the floor of `cpl` raises `r`, which changes the transient only where the line is lossy with the floored value (`l <= 2e-10`, or `g >= 1e-2`); and a distortionless lossy line is refused as `txl` (TXL-2) and runs as `cpl` by its closed form (CPL-6).

**The modal tolerance (fix round 3, finding 55).** A modal off-diagonal entry of `R` or `G` below `1e-6` of the largest entry (`MODAL_COUPLING_TOLERANCE`, the residue of the Jacobi rotations times 100) is read as zero, and where the loss is not diagonal but no mode is lossy by `txlsetup.c`'s rule, the modes run as lossless lines and the off-diagonal loss is not read in a transient (CPL-1).

## Ngspice parameters with no param (lossy lines)

| ngspice | Device | Row of design 3.9 |
| --- | --- | --- |
| `ic` (the vector `v1, i1, v2, i2`) | ltra | `ic-vector`: the four params `v1`, `i1`, `v2`, `i2` |
| `lininterp`, `quadinterp`, `mixedinterp`, `steplimit`, `nosteplimit` | ltra | `ltra-flags`: the enum params `interpolation` and `step_control` |
| `pos_node1`, `neg_node1`, `pos_node2`, `neg_node2` | ltra | ports |
| `ltra`, `txl`, `cpl` (model keywords) | all | `model-keyword`: the module |
| `pos_node`, `neg_node` | txl | ports |
| `pos_nodes`, `neg_nodes`, `dimension` | cpl | ports `near`, `far`, and the const generic `N` |
| `sens_*` | all | `sens` |

## Decisions taken (lossy lines)

1. **The type of `r`, `l`, `g`, `c` of `CoupledTransmissionLines` is the full `[[f64; N]; N]`**, not ngspice's triangular list: a param whose array length is an expression of a const generic (`N * (N + 1) / 2`) is refused today (SC6), and the full matrix runs now. Symmetry is held by `where`. The netlist translation of the Book expands ngspice's triangle into the matrix. SC6 is therefore not needed by this page.
2. **The eight option flags of `ltra` become two enums and three flags**: interpolation (`lininterp`, `quadinterp`, `mixedinterp`) is `LineInterpolation`; `steplimit` and `nosteplimit` are exclusive, `LineStepControl`; `nocontrol`, `truncnr`, `truncdontcut` are independent and stay `bool`, each under its ngspice name. The two enum params' names are rows of the rename table of design §3.2 (fix round 2, finding 32). `rel` and `abs`, which ngspice's table marks output-only though `ltrampar.c` 25-32 sets them, are params of their own names and rows of `models/parameters.tsv`. ngspice's default (quadratic interpolation, step limit, `trytocompact` not modelled: the compaction is the `reltol` and `abstol` of `convolve`, §14.14.7, and has no param of the page) is the default.
3. **`len` is `required` and `r`, `l`, `c` default to zero** rather than required, because ngspice only warns for them and picks the case from which are nonzero; the refused cases are listed above. The `Y` and `P` lines require all four, as ngspice's setup does.
4. **`length` is one param** for `txl` and `cpl` (ngspice has it on the model and on the instance, the instance's winning); the instance value is the netlist's per-element override and the translation writes it to the one param.
5. **`compactrel` and `compactabs` are `Option`**: ngspice treats zero as "use the run's `reltol` and `abstol`", and zero is a legal value of nothing else, so `Option` states it.
6. **The LTRA kernels are chosen by case in the body** (table above); the closed forms of `ltramisc.c` are the `second_integral` of each kernel that has one (`h1'` twice integrated, `h3'` once; the RLC case's `h2` and `h3'` have none: SC20 in `tasks.md`), the steady values the `steady`, and the Laplace-domain forms of the same kernels the `response` read by AC.
7. **`rel` and `abs` of `ltra` are params** (fix round 1, 2026-12-22). The extraction classes them read-only (`ltra.c` 37-38 mark them `OP`), but `inpgmod.c` 135-148 sets any model parameter it finds by name, `ltrampar.c` 25-32 stores them and `ltratrun.c` 75-78, `ltraacct.c` 228-235 read them; ngspice's own `tests/transmission/ltra1_1_line.cir` sets `rel=1`. Measured: `rlc_step` with `nosteplimit rel=3 abs=5` moves up to 16 mV from `nosteplimit` alone. This overrides the extractor's class; `models/line.md` stays the extractor's rendering.

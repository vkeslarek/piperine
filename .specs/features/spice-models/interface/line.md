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

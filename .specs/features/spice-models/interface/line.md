# Interface page: line (`std::spice::line`)

The lossless transmission line. Written by T40 from design §3, `interface-review.md`, `models/line.md`, and the ngspice-47 files `tra/*`. Columns as in `passive.md`. The lossy lines (`ltra`, `txl`, `cpl`, `urc`) are phase 10's.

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

## Ngspice parameters with no param

| ngspice | Device | Row of design §3.9 |
| --- | --- | --- |
| `ic` (the vector `v1, i1, v2, i2`) | tra | `ic-vector`: the four params `v1`, `i1`, `v2`, `i2` |
| `rel`, `abs` (breakpoint tolerances of the derivative) | tra | `read-only`: what the solver's own step control does |

## Decisions taken (T40, 2026-12-11)

1. **`td` and `f` with `nl` are one choice under the `where`s**: `td` given is the delay; else it is `nl / f`, as `tratemp.c`. `f` and `nl` keep ngspice's defaults (1 GHz and a quarter wave), so a line with only `z0` has a delay of 0.25 ns.
2. **The four initial conditions are `Option`**: given, they seed the history in a transient that starts from them (`uic`); left out, the operating point gives them (`traload.c`, `MODEINITTRAN`).
3. **`z0` positive**: ngspice refuses a missing `z0`; a non-positive one is refused by `where` as well, since the conductance `1 / z0` of the model is read.

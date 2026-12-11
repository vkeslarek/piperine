# Interface page: controlled (`std::spice::controlled`)

The four linear controlled sources. Written by T20 from design §3, `interface-review.md` §4.3, `models/source.md`, and the ngspice-47 files `vcvs/*`, `vccs/*`, `cccs/*`, `ccvs/*`. Columns as in `passive.md`.

## `VoltageControlledVoltageSource(p, n, cp, cn)`

ngspice: element `E`. `v(p, n) = gain · v(cp, cn)`.

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `gain` | `gain` | `f64`, required | — | Voltage gain. | required | none |

## `VoltageControlledCurrentSource(p, n, cp, cn)`

ngspice: element `G`. The current `m · gain · v(cp, cn)` flows from `p` through the source to `n`.

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `gain` | `gain` | `f64`, required | S | Transconductance. | required | none |
| `m` | `m` | `Option<f64>` | — | Parallel multiplier; left out, `multiplicity()`, else 1. | option | none |

## `CurrentControlledCurrentSource(p, n, sp, sn)`

ngspice: element `F`. The device owns its sensing branch `(sp, sn)`, a short (0 V) whose flow is the control: the current `m · gain · i(sp, sn)` flows from `p` through the source to `n`.

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `gain` | `gain` | `f64`, required | — | Current gain. | required | none |
| `m` | `m` | `Option<f64>` | — | Parallel multiplier. | option | none |

## `CurrentControlledVoltageSource(p, n, sp, sn)`

ngspice: element `H`. The sensing branch is the device's own: `v(p, n) = gain · i(sp, sn)`.

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `gain` | `gain` | `f64`, required | Ω | Transresistance. | required | none |

## Ngspice parameters with no param

| ngspice | Device | Row of design §3.9 |
| --- | --- | --- |
| `control` (the name of the sensing voltage source) | cccs, ccvs | `control-port`: the ports `sp`, `sn` (D11) |
| `sens_gain` | all four | `sens` |

## Decisions taken (T20, 2026-12-10)

1. **The ports are `(p, n, cp, cn)` and `(p, n, sp, sn)`** (design §3.2 rule 5). Where ngspice names an existing 0 V source (`F1 out 0 Vsense 10`), the placement here puts the device in the path of the sensed current: a circuit that read the sensed current of a source that does something else adds a `VoltageSource` of 0 V in series, which a twin does for ngspice's side.
2. **`vcvs` and `ccvs` have no `m`**: ngspice has none; a voltage output is not scaled by a multiplier.

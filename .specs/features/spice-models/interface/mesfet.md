# Interface page: mesfet (`std::spice::mesfet`)

The page of the family `mesfet`: one section per module, one row per param. Written by T55 from design 3, `interface-review.md`, `models/mesfet.md` and `models/parameters.tsv`, and the ngspice-47 setup, temperature and parameter files of each device, by `tools/interface.py` (the rules it applies are the list under "Decisions taken"). Columns as in `passive.md`: *Param* is the MSL name, *ngspice* the ngspice name, *Unit* is `—` for a pure number.

## `Mesfet(d, g, s)`

ngspice: element `Z`, `.model ... nmf|pmf level=1` (`mes/`). The Statz GaAs MESFET: the saturation voltage parameter `alpha`, the doping tail `b`, the gate junction as a diode; `rd` and `rs` above zero give the internal nodes.

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `polarity` | `nmf`, `pmf` | `MesfetPolarity = MesfetPolarity::Nmf` | — | The type keyword of the model card: `nmf`, `pmf`. | default (ngspice has no default: the card names one) | none |
| `area` | `area` | `f64 = 1.0` | — | Area factor. | default | none |
| `icvds` | `icvds` | `Option<f64>` | V | Initial D-S voltage. | computed | none |
| `icvgs` | `icvgs` | `Option<f64>` | V | Initial G-S voltage. | computed | none |
| `vt0` | `vt0` | `f64 = -2.0` | V | Pinch-off voltage. | default | none |
| `alpha` | `alpha` | `f64 = 2.0` | 1/V | Saturation voltage parameter. | default | none |
| `beta` | `beta` | `f64 = 0.0025` | A/V^2 | Transconductance parameter. | default | none |
| `lambda` | `lambda` | `f64 = 0.0` | 1/V | Channel length modulation parm. | default | none |
| `b` | `b` | `f64 = 0.3` | — | Doping tail extending parameter. | default | none |
| `rd` | `rd` | `f64 = 0.0` | Ω | Drain ohmic resistance. | default | none |
| `rs` | `rs` | `f64 = 0.0` | Ω | Source ohmic resistance. | default | none |
| `cgs` | `cgs` | `f64 = 0.0` | F | G-S junction capacitance. | default | none |
| `cgd` | `cgd` | `f64 = 0.0` | F | G-D junction capacitance. | default | none |
| `pb` | `pb` | `f64 = 1.0` | V | Gate junction potential. | default | none |
| `is` | `is` | `f64 = 1e-14` | A | Junction saturation current. | default | none |
| `fc` | `fc` | `f64 = 0.5` | — | Forward bias junction fit parm. | default | none |
| `kf` | `kf` | `f64 = 0.0` | — | Flicker noise coefficient. | default | none |
| `af` | `af` | `f64 = 1.0` | — | Flicker noise exponent. | default | none |

## Ngspice parameters with no param

| ngspice | Device | Row of design section 3.9 |
| --- | --- | --- |
| `ic` (the vector of initial conditions) | mes | `ic-vector`: the scalar params `icvds`, `icvgs`, ... |
| `nmf`, `pmf` | mes | `type-keyword`: the param `polarity` |
| `sens_*` | mes | `sens` |

## Decisions taken

1. **A real whose default is a constant and whose given-ness the setup does not read is `f64 = default`** (design 3.4 rule 1). **A real whose "given" flag the setup reads, whose default ngspice computes, or that has no default is `Option<f64>`** (rules 2 to 4): ngspice's `xti` of the JFET, for instance, adds a `pow` term only when it is given, so its default of 3 is not a default; the model task narrows an `Option` to `f64` where the read changes no value, and writes that in its notes.
2. **Selectors and counts are `i32`**, with the range the model accepts written by the model task as a `where` (design 3.3); flags are `bool`.
3. **`polarity`** is the enum of ngspice's type keywords, default the first (the n-type); ngspice has no default, the model card always names one (spec 22.13 rule 9).
4. **`tnom`** is `f64 = 27.0` degrees Celsius, ngspice's built-in nominal temperature (design 3.4 rule 6); `temp` and `dtemp` are as in the passive page (design 3.7 rule 1); `m` is `Option<f64>`, left out `multiplicity()`, else 1 (rule 4).
5. **`ic` and its vectors** are the scalar params `icvds`, `icvgs`, ... of the table: given, the branch is held at the value in the operating point of a transient (section 16 H7).
6. **The `where` column is `none` where ngspice's setup and temperature functions return no error for the parameter**; the model task adds the `where`s of the errors it finds when it reads the setup (design 3.5 rule 1) and lists them in its notes.
7. **Units** come from ngspice's manual and the load function: where ngspice's parameter table gives no description, the row says so and the unit is the one the quantity has in the equation that reads it.
8. **`area` is an instance param** as in the JFET; ngspice's alias `m` of `area` for the MESFET is not a param (design 3.2 rule 1).

# Interface page: passive (`std::spice::passive`)

The page of the family `passive`: one section per module, one row per param. Written by T20 from design §3, `interface-review.md` §3, `models/passive.md` and `models/parameters.tsv`, and the ngspice-47 files `res/{res,ressetup,restemp,resparam}.c`, `cap/{cap,capsetup,captemp,capparam}.c`. Later phases extend it (the inductors, T30).

**Columns.** *Param* is the MSL name. *ngspice* is the ngspice name or names of the same quantity (the first entry of a table is the name, the rest are aliases listed in the Book's translation table). *Type* is the MSL type and default; no default means required. *Unit* is `—` for a pure number. *Given-ness* is how ngspice reads whether the value was written: `default` (a constant), `option` (given or not changes the result, so `Option`), `computed` (the default is computed from other params). *where* is the check that refuses a value, written as `where` in the module.

## `Resistor(p, n)`

A resistor by its value. ngspice: element `R` with a value (`res/`).

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `r` | `resistance`, `r` | `f64`, required | Ω | Resistance at `tnom`. | required | none; a value from 0 to 1 pΩ is taken as 1 pΩ by the body |
| `ac` | `ac` | `Option<f64>` | Ω | Resistance in the small-signal analyses, when it differs from `r`. | option | none |
| `temp` | `temp` | `Option<f64>` | °C | Temperature of this instance; given, it replaces the run's and `dtemp` is ignored. | option | none |
| `dtemp` | `dtemp` | `f64 = 0.0` | K | Added to the run's temperature when `temp` is not given. | default | none |
| `m` | `m` | `Option<f64>` | — | Parallel multiplier; left out, `multiplicity()`, else 1. | option | none |
| `scale` | `scale` | `f64 = 1.0` | — | Divides the conductance: `g = m / (r · factor · scale)`. | default | none |
| `tc1` | `tc`, `tc1` | `Option<f64>` | 1/K | First-order temperature coefficient. | option | none |
| `tc2` | `tc2` | `Option<f64>` | 1/K² | Second-order temperature coefficient. | option | none |
| `tce` | `tce` | `Option<f64>` | %/K | Exponential coefficient: given, the factor is `1.01^(tce · ΔT)` and `tc1`, `tc2` are not used. | option | none |
| `tnom` | `tnom` | `f64 = 27.0` | °C | Temperature at which `r` holds. | computed (ngspice: the run's nominal temperature) | none |
| `noisy` | `noisy`, `noise` | `bool = true` | — | Whether the resistor has noise (`thermal`, `1overf`). | default | none |
| `kf` | `kf` | `f64 = 0.0` | — | Flicker-noise coefficient. | default | none |
| `af` | `af` | `f64 = 1.0` | — | Flicker-noise current exponent. | default | none |
| `ef` | `ef` | `f64 = 1.0` | — | Flicker-noise frequency exponent. | default | none |
| `bv_max` | `bv_max` | `Option<f64>` | V | Safe-operating-area limit; exceeded, a warning record is written and no result changes. | option | none |

Read back: `i` (current, A) and `power` (ngspice `p`, W) of ngspice's instance table, as operating-point variables (decision 10).

## `SemiconductorResistor(p, n)`

A resistor by its geometry and a sheet resistance. It has every param of `Resistor` except that `r` is optional, so each combination ngspice accepts is expressible in exactly one module (design §3.1 rule 3). Because a model card of ngspice carries `r` and the instance `l`/`w`, those names are the same param here.

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `r` | `resistance`, `r`, `res` | `Option<f64>` | Ω | Given, it is the resistance and the geometry only sizes the flicker-noise area; left out, the resistance is `(l − 2·short) / (w − 2·narrow) · rsh`. This is the instance's `r`. A model card's `r` is taken by ngspice only when `l · w · rsh` is not positive (`restemp.c` lines 67-80; `resmpar.c` keeps it only when positive): with a geometry the translation leaves it out, without one it writes it here (cell `geometry_model_value`). | option | none |
| `rsh` | `rsh` | `f64`, required | Ω/□ | Sheet resistance. | required | none |
| `l` | `l` | `f64`, required | m | Drawn length. ngspice has a model default `l` of 10u; here the length is always given. | required | none |
| `w` | `w`, `defw` | `f64 = 10u` | m | Drawn width (ngspice: instance `w`, default the model's `defw`). | default | none |
| `narrow` | `narrow`, `dw` | `f64 = 0.0` | m | Narrowing per side: effective width `w − 2·narrow`. | default | none |
| `short` | `short`, `dlr` | `f64 = 0.0` | m | Shortening per side: effective length `l − 2·short`. | default | none |
| `lf` | `lf` | `f64 = 1.0` | — | Exponent of the length in the flicker-noise area. | default | none |
| `wf` | `wf` | `f64 = 1.0` | — | Exponent of the width in the flicker-noise area. | default | none |

and, with the same rows as `Resistor`: `ac`, `temp`, `dtemp`, `m`, `scale`, `tc1`, `tc2`, `tce`, `tnom`, `noisy`, `kf`, `af`, `ef`, `bv_max`.

The effective noise area is `(l − 2·short)^lf · (w − 2·narrow)^wf` when `l` or `w` is given, else 1 (`ressetup.c`); a `SemiconductorResistor` has both given or defaulted, so it is always the first.

## `Capacitor(p, n)`

A capacitor by its value. ngspice: element `C` with a value (`cap/`).

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `c` | `capacitance`, `cap`, `c` | `f64`, required | F | Capacitance at `tnom`. | required | none |
| `ic` | `ic` | `Option<f64>` | V | Initial voltage: given, the branch is held at it in the operating point of a transient and released at the first step (§16 H7). | option | none |
| `temp` | `temp` | `Option<f64>` | °C | Temperature of this instance. | option | none |
| `dtemp` | `dtemp` | `f64 = 0.0` | K | Added to the run's temperature when `temp` is not given. | default | none |
| `m` | `m` | `Option<f64>` | — | Parallel multiplier. | option | none |
| `scale` | `scale` | `f64 = 1.0` | — | Multiplies the capacitance. | default | none |
| `tc1` | `tc1` | `f64 = 0.0` | 1/K | First-order temperature coefficient. | default (instance overrides model) | none |
| `tc2` | `tc2` | `f64 = 0.0` | 1/K² | Second-order temperature coefficient. | default | none |
| `tnom` | `tnom` | `f64 = 27.0` | °C | Temperature at which `c` holds. | computed (the run's nominal temperature) | none |
| `bv_max` | `bv_max` | `Option<f64>` | V | Safe-operating-area limit; a warning record, no result changes. | option | none |

The capacitance is `c · (1 + tc1·ΔT + tc2·ΔT²) · scale`, with `ΔT = temp(or run + dtemp) − tnom`; the charge is `m` times it times the branch voltage. Read back: `i`, `p`.

## `SemiconductorCapacitor(p, n)`

A capacitor by its geometry. It has every param of `Capacitor` except that `c` is optional, plus the geometry. The capacitance is, in ngspice's order (`captemp.c`): the instance value when `c` is given; else the model value when `c` is given there (the same param); else `cj·(w − narrow)·(l − short) + cjsw·2·((l − short) + (w − narrow))`. ngspice reads `c` from the instance first, then the card: here both are the param `c`.

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `c` | `capacitance`, `cap`, `c` | `Option<f64>` | F | Given, it is the capacitance and the geometry is not used. | option | none |
| `cj` | `cj`, `cox` | `Option<f64>` | F/m² | Bottom capacitance per area; left out it is `di·eps0/thick` (or the SiO₂ permittivity over `thick` when `di` is left out) when `thick` is positive, else 0. | computed | none |
| `cjsw` | `cjsw`, `capsw` | `f64 = 0.0` | F/m | Sidewall capacitance per length. | default | none |
| `l` | `l`, `defl` | `f64 = 0.0` | m | Drawn length (ngspice: instance `l`, default the model's `defl`). | default | none |
| `w` | `w`, `defw` | `f64 = 10u` | m | Drawn width (ngspice: instance `w`, default the model's `defw`). | default | none |
| `narrow` | `narrow` | `Option<f64>` | m | Width correction: effective width `w − narrow`; left out it is `2·del` (`capsetup.c`). | option | none |
| `short` | `short` | `Option<f64>` | m | Length correction: effective length `l − short`; left out it is `2·del`. | option | none |
| `del` | `del` | `f64 = 0.0` | m | Default of `narrow` and `short`, twice it. | default | none |
| `di` | `di` | `Option<f64>` | — | Relative dielectric constant, with `thick`; left out the insulator is the oxide. | option | none |
| `thick` | `thick` | `f64 = 0.0` | m | Insulator thickness. | option | none |

and, with the same rows as `Capacitor`: `ic`, `temp`, `dtemp`, `m`, `scale`, `tc1`, `tc2`, `tnom`, `bv_max` (the rows of the table above).

## `Inductor(p, n) { link }`

An inductor by its value. ngspice: element `L` with a value (`ind/`). The inductor owns a branch current and a public node `link` of the nature `FluxLink` (design §5.2, decision D10): the node's potential is pinned to `sqrt(l)·i`, and the flow into it, which the `MutualInductor`s write, is the coupled flux divided by `sqrt(l)`. A design that does not couple the inductor never touches `link`, which then carries no flow.

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `l` | `inductance`, `ind` | `f64`, required | H | Inductance at `tnom`. | required | none |
| `ic` | `ic` | `Option<f64>` | A | Initial current: given, the branch is held at it in the operating point of a transient and released at the first step (§16 H7). | option | none |
| `temp` | `temp` | `Option<f64>` | °C | Temperature of this instance. | option | none |
| `dtemp` | `dtemp` | `f64 = 0.0` | K | Added to the run's temperature when `temp` is not given. | default | none |
| `m` | `m` | `Option<f64>` | — | Parallel multiplier: the branch is the inductance over `m`. | option | none |
| `scale` | `scale` | `f64 = 1.0` | — | Multiplies the inductance. | default | none |
| `tc1` | `tc1` | `f64 = 0.0` | 1/K | First-order temperature coefficient. | default (instance overrides model) | none |
| `tc2` | `tc2` | `f64 = 0.0` | 1/K² | Second-order temperature coefficient. | default | none |
| `tnom` | `tnom` | `f64 = 27.0` | °C | Temperature at which `l` holds. | computed (the run's nominal temperature) | none |

The inductance is `l · (1 + tc1·ΔT + tc2·ΔT²) · scale`, with `ΔT = temp(or run + dtemp) − tnom`; the flux is that over `m` times the branch current (`indload.c`: `newmind = INDinduct / m`), plus the mutual terms.

## `GeometricInductor(p, n) { link }`

An inductor by its coil geometry (ngspice's inductor model: a solenoid of `nt` turns). With the rows of `Inductor` (`ic`, `temp`, `dtemp`, `m`, `scale`, `tc1`, `tc2`, `tnom`, `link`) except that `l` is optional, and:

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `l` | `inductance`, `ind` | `Option<f64>` | H | Given, it is the inductance and the geometry is not used. | option | none |
| `nt` | `nt` | `Option<f64>` | — | Number of turns; the inductance is `nt²` times the inductance of one turn. Left out, 0. | option | none |
| `mu` | `mu` | `f64 = 1.0` | — | Relative permeability of the core. | default | none |
| `csect` | `csect` | `f64 = 0.0` | m² | Cross section; left out while `dia` is given, `π·dia²/4`. | default (`dia` takes preference) | none |
| `dia` | `dia` | `Option<f64>` | m | Coil diameter. | option | none |
| `length` | `length` | `f64 = 0.0` | m | Coil length; the one-turn inductance is 0 when it is not positive. | default | none |

The one-turn inductance is `mu · μ0 · csect / length` times Nagaoka's coefficient by Lundin's formula (`indsetup.c`, with that file's `PI` of 3.141592654, which is not `M_PI`), the coefficient applying when `length` and one of `dia` and `csect` are given and both lengths are at least 1 µm (below, 1).

## `MutualInductor(a, b)`

A coupling between two inductors, `K` in ngspice (`ind/mut*`). `a` and `b` are the `link` nodes of the two inductors. The mutual inductance is `M = k·sqrt(l1·l2)` with the temperature-corrected inductances (`muttemp.c`: `k·sqrt(|L1·L2|)`), and it enters each inductor's flux as `M` times the other branch's current. Three inductors on one core are three `MutualInductor`s.

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `k` | `k`, `coefficient` | `f64`, required | — | Coupling coefficient. | required | `k.abs() <= 1.0` |

## Ngspice parameters with no param

| ngspice | Device | Why |
| --- | --- | --- |
| `sens_resist`, `sens_cap` | res, cap | row `sens` of design §3.9: the host's gradients. |
| `c` (the model keyword of a capacitor card) | cap | row `model-keyword`: the module. |
| `sens_ind` | ind | row `sens` of design §3.9: the host's gradients. |
| `inductor1`, `inductor2` | mut | row `control-port`: the ports `a`, `b`. |
| `ind` (the model keyword of an inductor card), `flux` | ind | `model-keyword`: the module; `flux` is read back as an operating-point variable. |
| `res` (alias), `dw`, `dlr`, `tc1r`, `tc2r`, `cox`, `capsw`, `noise`, `defw`, `defl` | res, cap | aliases ngspice accepts; the Book's translation table lists them. |

## Decisions taken (T20, 2026-12-10)

1. **One name for one quantity that ngspice names twice.** ngspice's instance table calls the resistance `resistance` and the model table `r`; the capacitor `capacitance` and `cap`; the temperature coefficient `tc` and `tc1`; the default width `w` and `defw`. Design §3.2 rule 3 makes one param where one name is in both tables; the extension taken here is that a pair of names for one quantity is also one param, named as `interface-review.md` §3.1 and §3.2 name them: `r`, `c`, `tc1`, `w`, `l`. `tools/render.py` carries the table of these pairs (`SYNONYMS`) and `models/parameters.tsv` is rendered with it, so the completeness and name-fidelity gates read the same names. Reason: the review's names are the ones the user accepted (D1), and a pair of params of one meaning with a precedence rule would be the "two lists" design D2 refused.
2. **`tc1`, `tc2`, `tce` of the resistor are `Option<f64>`**: ngspice's `tce` rule reads whether the exponential coefficient is given, and the instance value overrides the model's only when given.
3. **`tnom` defaults to 27 °C**, ngspice's built-in value of the circuit option (design §3.4 rule 6).
4. **`bv_max` is `Option<f64>`**: ngspice's default is 1e99, which is "no limit"; absent is `None` (interface-review §2.3). The warning is a record placed only when it is given.
5. **`SemiconductorResistor::l` is required**, as the review decided; ngspice's model default length of 10u is not carried: a geometric resistor with no length is a refusal, not a guess.
6. **A resistance of 0 to 1 pΩ** is taken as 1 pΩ by the body (the review's rule 2.4); ngspice-47's `RESupdate_conduct` has no such floor and falls back to 1 mΩ only when no resistance can be formed. T21 reads `resparam.c` and `resload.c` and writes the floor of the file the task reads; the page keeps the review's sentence until then.
7. **`narrow`, `short` and `di` of `SemiconductorCapacitor` are `Option<f64>`** (T23): `capsetup.c` gives `narrow` and `short` the value `2·del` only when they are not given, and `captemp.c`/`capsetup.c` read whether `di` was given; a default of 0.0 cannot tell given-0 from absent. `del` stays `f64 = 0.0` (given 0 and absent give the same result).
8. **Inductor `ind` and `inductance` are one param, `l`**, and `nt` of the instance and of the model are one param (decision 1's extension). The rule is then `l` when given, else `nt²` times the one-turn inductance; ngspice's order (instance inductance, instance `nt`, model `ind`, model `nt`) differs only when a model's `ind` and an instance's `nt` are both given: ngspice takes the instance `nt`, the library takes `l`.
9. **`MutualInductor` is `a`, `b` and `k`**: `link` of each inductor is a public node (design §5.2); a mutual inductor of an inductor with itself is refused by ngspice (`MUTsetup`) and is not expressible here.
10. **The power of a resistor is read back as `power`** (T21, 2026-12-22): ngspice's name `p` is the name of the port `p`, and a `let` with the name of a port is not listed (Part VI §21 rule 5: the item of the body keeps the path). `i` keeps ngspice's name; the module binds it last, after every probe `i(..)` of the block.

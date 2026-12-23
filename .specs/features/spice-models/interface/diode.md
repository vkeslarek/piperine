# Interface page: diode (`std::spice::diode`)

The page of the family `diode`: one section per module, one row per param. Written by T46 from design §3, `interface-review.md`, `models/diode.md` and `models/parameters.tsv`, and the ngspice-47 files `dio/{dio,diosetup,diotemp,dioload,dioparam,diompar}.c`. Columns as in `passive.md`. The uniform RC line is in `line.md`.

The four modules share their equations through functions of `diode/diode.msl` and `junction.msl`. A param that ngspice has in both the instance and the model table is one param (design §3.2 rule 3). A param is declared in the task that gives it its equation: T48 the DC current and the temperature update of its quantities, T49 the charge, the noise and the safe-operating-area limits, T50 the geometry of level 3 and the thermal modules; the page lists every param of every module so that a later task adds a declaration and never a row.

## `Diode(a, k)`

A junction diode by its area and perimeter (ngspice level 1, element `D`). The anode `a` and the cathode `k`. With `rs` above zero there is an internal anode node (ngspice `internal`); with `rsw` given, a second one for the sidewall diode (`internal_sw`); with `vp` and `tt` both non-zero, a node `qp` for the soft reverse recovery (T49). Without them the nodes are the anode itself (design §5.1).

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `off` | `off` | `bool = false` | — | Initially off: the first iterate of the junction is 0 V and not the critical voltage (design §3.7 rule 5). | flag | none |
| `temp` | `temp` | `Option<f64>` | °C | Temperature of this instance; given, it replaces the run's and `dtemp` is not used. | option | none |
| `dtemp` | `dtemp` | `f64 = 0.0` | K | Added to the run's temperature when `temp` is not given. | default | none |
| `ic` | `ic` | `Option<f64>` | V | Initial voltage of the junction: given, the junction is held at it in the operating point of a transient and released at the first step (§16 H7). | option | none |
| `m` | `m` | `Option<f64>` | — | Parallel multiplier; left out, `multiplicity()`, else 1. | option | none |
| `area` | `area` | `f64 = 1.0` | — | Area factor; ngspice has it in the instance and in the model table with one meaning. | default (instance, else model, else 1) | `area > 0.0` |
| `pj` | `pj`, `perim` | `f64 = 0.0` | — | Perimeter factor, with `jsw`, `cjp`, `ikp`; the same in the instance and model. | default | none |
| `level` | `level` | not a param | — | The module: level 1 is `Diode`, level 3 `GeometricDiode`; level 2 is refused by ngspice (`diosetup.c`) and has no module. | — | — |
| `is` | `is`, `js` | `f64 = 1e-14` | A | Saturation current of the bottom junction; floored at ngspice's `epsmin` (1e-28). | default | none |
| `jsw` | `jsw`, `isw` | `f64 = 0.0` | A | Saturation current of the sidewall, per unit of `pj`. Zero is the same as ngspice's "not given": no sidewall term. | default | none |
| `tnom` | `tnom`, `tref` | `Option<f64>` | °C | Temperature at which the parameters hold; left out, 27 °C (ngspice: the run's nominal temperature, 27 °C when no option sets it, design §3.4 rule 6). Its given-ness is read by the derating of `pd_max` (`diosoachk.c`), so it is an `Option` (design §3.4 rule 3). | option | none |
| `rs` | `rs` | `f64 = 0.0` | Ω | Ohmic resistance of the bottom junction, divided by `area` and `m`. Zero: no internal node. | default | `rs >= 0.0` |
| `rsw` | `rsw` | `Option<f64>` | Ω | Ohmic resistance of the sidewall; given, the sidewall is a separate diode behind its own internal node, with its own voltage and breakdown that is not applied to it (`dioload.c`). | option (structural) | `rsw.is_none() \|\| rsw.unwrap_or(1.0) >= 0.0` |
| `trs` | `trs`, `trs1` | `f64 = 0.0` | 1/K | First-order temperature coefficient of `rs` and `rsw`. | default | none |
| `trs2` | `trs2` | `f64 = 0.0` | 1/K² | Second-order temperature coefficient of `rs` and `rsw`. | default | none |
| `n` | `n` | `f64 = 1.0` | — | Emission coefficient of the bottom junction. | default | `n > 0.0` |
| `ns` | `ns` | `Option<f64>` | — | Emission coefficient of the sidewall; given, the sidewall has its own characteristic, left out it shares the bottom junction's. | option | `ns.is_none() \|\| ns.unwrap_or(1.0) > 0.0` |
| `tt` | `tt` | `f64 = 0.0` | s | Transit time (T49). | default | none |
| `ttt1` | `ttt1` | `f64 = 0.0` | 1/K | First-order temperature coefficient of `tt` (T49). | default | none |
| `ttt2` | `ttt2` | `f64 = 0.0` | 1/K² | Second-order temperature coefficient of `tt` (T49). | default | none |
| `cjo` | `cjo`, `cj0`, `cj` | `f64 = 0.0` | F | Zero-bias junction capacitance per unit of `area`. ngspice's compatibility mode `ps`/`lt` reads a circuit variable `diode_cj0` for it; the library has no such mode and the default is 0. | default | `cjo >= 0.0` |
| `vj` | `vj`, `pb` | `f64 = 1.0` | V | Junction potential of the bottom junction. | default | none |
| `mj` | `m` (model), `mj` | `f64 = 0.5` | — | Grading coefficient of the bottom junction (renamed: the model's `m` collides with the instance's, design §3.2 rule 2). | default | none |
| `tm1` | `tm1` | `f64 = 0.0` | 1/K | First-order temperature coefficient of `mj`. | default | none |
| `tm2` | `tm2` | `f64 = 0.0` | 1/K² | Second-order temperature coefficient of `mj`. | default | none |
| `cjp` | `cjp`, `cjsw` | `f64 = 0.0` | F | Zero-bias sidewall capacitance per unit of `pj`. | default | `cjp >= 0.0` |
| `php` | `php`, `vjsw` | `f64 = 1.0` | V | Junction potential of the sidewall. | default | none |
| `mjsw` | `mjsw` | `f64 = 0.33` | — | Grading coefficient of the sidewall. | default | none |
| `ikf` | `ikf`, `ik` | `Option<f64>` | A | Forward knee current of the bottom junction per unit of `area`; left out, or below `epsmin`, no high-injection roll-off (ngspice warns "IKF too small - model effect disabled" and continues, rule 3.5.2). | option | none |
| `ikr` | `ikr` | `Option<f64>` | A | Reverse knee current per unit of `area`; as `ikf`. | option | none |
| `ikp` | `ikp` | `Option<f64>` | A | Forward knee current of the sidewall per unit of `pj`; as `ikf`. | option | none |
| `nbv` | `nbv` | `Option<f64>` | — | Emission coefficient in breakdown; left out, `n`. | computed | `nbv.is_none() \|\| nbv.unwrap_or(1.0) > 0.0` |
| `tlev` | `tlev` | `i32 = 0` | — | The temperature law of the currents: 0 and 1 the SPICE law (the same law in ngspice), 2 the band-gap law with `eg`, `gap1`, `gap2`; also the form of the breakdown coefficient `tcv` (0: `bv - tcv·ΔT`, else `bv·(1 - tcv·ΔT)`). | default | `tlev >= 0 && tlev <= 2` |
| `tlevc` | `tlevc` | `i32 = 0` | — | The temperature law of the capacitances and potentials: 0 the SPICE law, 1 the linear law with `cta`, `ctp`, `tpb`, `tphp`. ngspice-47's `diotemp.c` has no branch for the values 2 and 3 its manual lists (the potential would be left unset); they are refused. | default | `tlevc >= 0 && tlevc <= 1` |
| `eg` | `eg` | `Option<f64>` | eV | Activation energy; left out 1.11 eV, or 1.16 eV when `tlev` is 2. | computed | none |
| `gap1` | `gap1` | `f64 = 7.02e-4` | eV/K | First band-gap correction factor (`tlev` 2). | default | none |
| `gap2` | `gap2` | `f64 = 1108.0` | K | Second band-gap correction factor (`tlev` 2). | default | none |
| `xti` | `xti` | `f64 = 3.0` | — | Exponent of the saturation current with temperature. | default | none |
| `cta` | `cta`, `ctc` | `f64 = 0.0` | 1/K | Temperature coefficient of `cjo` (`tlevc` 1). | default | none |
| `ctp` | `ctp` | `f64 = 0.0` | 1/K | Temperature coefficient of `cjp` (`tlevc` 1). | default | none |
| `tpb` | `tpb`, `tvj` | `f64 = 0.0` | V/K | Temperature coefficient of `vj` (`tlevc` 1). | default | none |
| `tphp` | `tphp` | `f64 = 0.0` | V/K | Temperature coefficient of `php` (`tlevc` 1). | default | none |
| `jtun` | `jtun` | `f64 = 0.0` | A | Tunnelling saturation current of the bottom junction per unit of `area`; zero is the same as not given. | default | none |
| `jtunsw` | `jtunsw` | `f64 = 0.0` | A | Tunnelling saturation current of the sidewall per unit of `pj`. | default | none |
| `ntun` | `ntun`, `nz` | `f64 = 30.0` | — | Tunnelling emission coefficient. | default | `ntun > 0.0` |
| `xtitun` | `xtitun` | `f64 = 3.0` | — | Exponent of the tunnelling current with temperature. | default | none |
| `keg` | `keg` | `f64 = 1.0` | — | Correction of `eg` for the tunnelling current. | default | none |
| `kf` | `kf` | `f64 = 0.0` | — | Flicker-noise coefficient (T49). | default | none |
| `af` | `af` | `f64 = 1.0` | — | Flicker-noise exponent (T49). | default | none |
| `fc` | `fc` | `f64 = 0.5` | — | Forward-bias depletion-capacitance coefficient of the bottom junction. | default | `fc < 1.0` |
| `fcs` | `fcs` | `f64 = 0.5` | — | Forward-bias depletion-capacitance coefficient of the sidewall. | default | `fcs < 1.0` |
| `bv` | `bv`, `vb`, `vrb`, `var` | `Option<f64>` | V | Reverse breakdown voltage (positive); left out, no breakdown. | option (structural) | none |
| `ibv` | `ibv`, `ib` | `f64 = 1e-3` | A | Current at the breakdown voltage; per unit of `area` at level 3, not scaled at level 1 (`diotemp.c`). | default | none |
| `tcv` | `tcv`, `tbv1` | `f64 = 0.0` | 1/K | Temperature coefficient of `bv`; its form is chosen by `tlev`. | default | none |
| `isr` | `isr` | `f64 = 0.0` | A | Saturation current of the recombination current per unit of `area`. ngspice's default 1e-14 applies only when `isr` is not given, and then the term is not evaluated, which a value of zero reproduces (`dioload.c`: `DIOrecSatCurGiven`). | default | none |
| `nr` | `nr` | `f64 = 2.0` | — | Emission coefficient of the recombination current. | default | `nr > 0.0` |
| `vp` | `vp` | `f64 = 0.0` | V | Soft reverse-recovery parameter; non-zero with a non-zero `tt`, the diode has the node `qp` (T49). | default | none |
| `fv_max` | `fv_max` | `Option<f64>` | V | Safe-operating-area limit of the forward voltage; given, a warning record is written when it is exceeded and no result changes (design §4 `DEVsoaCheck`: the reaction is placed only when a limit is given). | option | none |
| `bv_max` | `bv_max` | `Option<f64>` | V | Safe-operating-area limit of the reverse voltage; as `fv_max`. | option | none |
| `id_max` | `id_max` | `Option<f64>` | A | Safe-operating-area limit of the current; as `fv_max`. The current is the junction branch's flow, its capacitive current included (`diosoachk.c` reads `DIOcurrent`); with soft recovery it also holds the `qp` term, which ngspice's does not (deviation DIO-4 of `deviations.md`). | option | none |
| `te_max` | `te_max` | `Option<f64>` | °C | Safe-operating-area limit of the temperature; checked only with the thermal terminal and `rth0`, `pd_max`, `tnom` given, against the rise `v(tj)` in kelvin, as `diosoachk.c` compares it. | option | none |
| `pd_max` | `pd_max` | `Option<f64>` | W | Safe-operating-area limit of the dissipated power `|id·vd + id²/gspr|` (the series term 0 without `rs`, where ngspice divides by zero, deviation DIO-1 of `deviations.md`); derated above `tnom` by `(T − tnom)/rth0` when `rth0` and `tnom` are given (with the thermal terminal, and `te_max` given, `T` is the rise `v(tj)`). | option | none |
| `rth0` | `rth0` | `Option<f64>` | K/W | Thermal resistance; on a diode without the thermal terminal it only derates `pd_max` (`diosoachk.c` line 109: ngspice accepts it on any card). | option | `rth0.is_none() \|\| rth0.unwrap_or(1.0) > 0.0` |

Read back (T49): `vd`, `id`, `gd`, `cd`, `charge`, `capcur`, `p`, and `cond`, as operating-point variables of the same names. `capcur` is the capacitive current `ddt(charge)`, 0 at an operating point; ngspice-47 prints the capacitance there (deviation DIO-3 of `deviations.md`), so no cell compares it. `gd` is `ddx(id, vd)` and the capacitances are `ddx` of the charge (design §3.8 rule 1).

### The temperature update (T48)

The device temperature is `device_kelvin(temp, dtemp)`. Every quantity of `diotemp.c` is a body `let` over it, in ngspice's order: the grading coefficient `mj·(1 + tm1·ΔT + tm2·ΔT²)`; the band-gap energy and the built-in potential with the shift `pbfact`; the saturation currents of the bottom, the sidewall, the tunnelling and the recombination currents, each with its own emission coefficient and the factor `area · m` (or `pj · m`); the critical voltages; the breakdown voltage matched to `ibv` by the 25-step iteration of `diotemp.c` (a `fn` with a `while` that is not differentiated: the temperature quantities are discrete, §3.7 rule 2); the resistances. `ΔT` is the device temperature less `tnom` in kelvin.

## `GeometricDiode(a, k)`

A junction diode by its geometry (ngspice level 3, `.model … d level=3`): the area and the perimeter are computed from `w` and `l`, and the metal and polysilicon capacitances are added. It has every param of `Diode` and the following; `area` and `pj` become `Option<f64>` so that "given" is observable (ngspice, `diosetup.c`: when `w` or `l` is given and `area` is not, the area is 1, and the model's `area` is not used).

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `area` | `area` | `Option<f64>` | — | As `Diode`; left out it is 1. | option | `area.is_none() \|\| area.unwrap_or(1.0) > 0.0` |
| `pj` | `pj`, `perim` | `Option<f64>` | — | As `Diode`; left out it is 0. | option | none |
| `w` | `w` | `Option<f64>` | m | Width of the junction; given with `l`, the area is `(w + xw)·(l + xw)·m·scale²` and the perimeter `(2(w + xw) + 2(l + xw))·m·scale`, whatever `area` and `pj` say. | option | none |
| `l` | `l` | `Option<f64>` | m | Length of the junction; as `w`. | option | none |
| `lm` | `lm` | `f64 = 0.0` | m | Length of the metal capacitor; ngspice has it in the instance and in the model, one param. | default | none |
| `lp` | `lp` | `f64 = 0.0` | m | Length of the polysilicon capacitor. | default | none |
| `wm` | `wm` | `f64 = 0.0` | m | Width of the metal capacitor. | default | none |
| `wp` | `wp` | `f64 = 0.0` | m | Width of the polysilicon capacitor. | default | none |
| `xom` | `xom` | `f64 = 1e14` | Å | Thickness of the oxide under the metal, in ångström as ngspice reads it (`diompar.c` scales a given value by 1e-10, "Angstrom -> m"); the capacitance divides the oxide permittivity by `xom · 1e-10`. The default is ngspice's: its setup stores `1e4` in metres unscaled ("10k Angstrom"), 1e14 Å. | default | `xom > 0.0` |
| `xoi` | `xoi` | `f64 = 1e14` | Å | Thickness of the oxide under the polysilicon, in ångström; as `xom`. | default | `xoi > 0.0` |
| `xm` | `xm` | `f64 = 0.0` | m | Mask offset of the metal. | default | none |
| `xp` | `xp` | `f64 = 0.0` | m | Mask offset of the polysilicon. | default | none |
| `xw` | `xw` | `f64 = 0.0` | m | Mask offset of the junction. | default | none |

and, with the same rows as `Diode`: every other param. The capacitance of the metal is `eps_SiO2 / (xom · 1e-10) · m · (wm·scale + xm)·(lm·scale + xm)` and that of the polysilicon is the same with `xoi`, `wp`, `lp`, `xp`; `scale` is ngspice's circuit option `scale`, which the library does not model and takes as 1. ngspice multiplies the level-3 area by `m` and then the saturation current again by `m` (`diosetup.c`, `diotemp.c`); the module does the same, because the C is the reference.

## `DiodeSelfHeating(a, k, tj)`

A `Diode` with a thermal terminal `tj` of the nature `Thermal` (ngspice's third terminal `Tj` with the flag `thermal`). ngspice's flag `thermal` is not a param: it is this module (design §3.9, `thermal-flag`). It has every param of `Diode` and:

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `rth0` | `rth0` | `Option<f64>` | K/W | Thermal resistance; left out, the module has no self-heating term (ngspice: `selfheat` requires `rth0` given), the terminal is held at zero rise (`potential(tj, gnd) +> 0.0`, so its node has an equation; deviation DIO-5 of `deviations.md`). | option | `rth0.is_none() \|\| rth0.unwrap_or(1.0) > 0.0` |
| `cth0` | `cth0` | `f64 = 1e-5` | J/K | Thermal capacitance. | default | `cth0 >= 0.0` |

The junction temperature is `device_kelvin(temp, dtemp) + potential(tj)`; the temperature quantities are then continuous expressions (design §3.7 rule 3) and the thermal terminal receives the dissipated power `vd·(id + ddt(q)) + vrs²·gspr` (plus the sidewall's, `vdsw·(idsw + ddt(qsw)) + vrssw²·gsw`, `dioload.c` lines 671 and 771) as its flow, with `ddt` of the signal of nature `StoredHeat` that holds `cth0 · potential(tj)` and `potential(tj) / rth0` against it.

## `GeometricDiodeSelfHeating(a, k, tj)`

A `GeometricDiode` with the thermal terminal: the rows of `GeometricDiode`, `rth0` and `cth0`.

## Ngspice parameters with no param

| ngspice | Device | Row of design §3.9 |
| --- | --- | --- |
| `level` | dio | `level-version`: the module (`Diode` is level 1, `GeometricDiode` level 3; level 2 is refused by ngspice itself) |
| `thermal` | dio | `thermal-flag`: the `…SelfHeating` modules |
| `d` (the model keyword) | dio | `model-keyword` |
| `sens_area` and every `sens_*` | dio | `sens` |

Aliases ngspice accepts for a quantity (`js`, `isw`, `tref`, `trs1`, `cj0`, `cj`, `pb`, `cjsw`, `vjsw`, `ik`, `nz`, `ctc`, `tvj`, `vb`, `vrb`, `var`, `ib`, `tbv1`, `perim`, `c`, `qd`) are not names (design §3.2 rule 1); the Book's translation table lists them.

## Decisions taken (T46, 2026-12-11)

1. **`area`, `pj`, `lm`, `lp`, `wm`, `wp` are one param each**, as design §3.2 rule 3 says. The one observable difference from ngspice is a model card that sets `area` while the instance gives `w` and `l` at level 1: ngspice then takes `area` 1 (the model's is ignored); here the single `area` is the value. `Diode` has no `w` and `l`: at level 1 they only choose "area is 1", which is `area: 1.0`, and level 3 is `GeometricDiode`.
2. **Given-ness that changes no value is a default.** `jsw`, `jtun`, `jtunsw` and `isr` take zero: ngspice reads "given" to choose a branch whose current is proportional to the value, so zero and "not given" are the same current. `ns`, `rsw`, `bv` and the knee currents are `Option` because "given" changes the circuit (a characteristic of its own, a node, a breakdown, a roll-off).
3. **`rs` is a `f64` with no internal node when it is zero**, as `diosetup.c` does (`DIOresist == 0`); `rsw` given, even zero, is the separate sidewall diode (the sidewall's series conductance is then zero and the node is held by the junction only, as in ngspice).
4. **`tlev` and `tlevc`** are refused outside the values `diotemp.c` has a branch for (`tlev` 0 to 2, `tlevc` 0 and 1); a `tlevc` of 2 or 3 would leave the junction potential unset in ngspice.
5. **The compatibility-mode variables of ngspice** (`diode_cj0`, `diode_rser`, read in `diosetup.c` under `newcompat.ps` and `.lt`) are circuit options of a compatibility mode, not params: the library has no mode and takes the defaults 0 and 0.
6. **`scale`** is a circuit option in ngspice, not a diode param; the library takes 1 and a design that wants another value writes it into `area`, `w` and `l`.
7. **A `where` is written only where ngspice's setup returns an error or the equation is undefined** (`n`, `ntun`, `nr`, `xom`, `xoi` in a divisor or an exponent; `fc` and `fcs` below 1 for the logarithm of `1 - fc`); ngspice itself does not check them, and a value that makes a division by zero there is refused here by name.
8. **The safe-operating-area params are declared with the others** and the module writes the warning record of design §3.8 in T49.

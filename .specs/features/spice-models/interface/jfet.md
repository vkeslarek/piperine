# Interface page: jfet (`std::spice::jfet`)

The page of the family `jfet`: one section per module, one row per param. Written by T55 from design 3, `interface-review.md`, `models/jfet.md` and `models/parameters.tsv`, and the ngspice-47 setup, temperature and parameter files of each device, by `tools/interface.py` (the rules it applies are the list under "Decisions taken"). Columns as in `passive.md`: *Param* is the MSL name, *ngspice* the ngspice name, *Unit* is `—` for a pure number.

## `Jfet(d, g, s)`

ngspice: element `J`, `.model ... njf|pjf`, level 1 (`jfet/`). Shichman-Hodges channel with the gate junction as two diodes; `rd` and `rs` above zero give the internal drain and source nodes (design 5.1).

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `polarity` | `njf`, `pjf` | `JfetPolarity = JfetPolarity::Njf` | — | The type keyword of the model card: `njf`, `pjf`. | default (ngspice has no default: the card names one) | none |
| `off` | `off` | `bool = false` | — | Device initially off. | flag | none |
| `area` | `area` | `f64 = 1.0` | — | Area factor. | default | none |
| `m` | `m` | `Option<f64>` | — | Parallel multiplier. | option | none |
| `icvds` | `ic-vds` | `Option<f64>` | V | Initial D-S voltage. | computed | none |
| `icvgs` | `ic-vgs` | `Option<f64>` | V | Initial G-S voltage. | computed | none |
| `temp` | `temp` | `Option<f64>` | °C | Instance temperature. | option | none |
| `dtemp` | `dtemp` | `f64 = 0.0` | K | Instance temperature difference. | default | none |
| `vt0` | `vt0` | `f64 = -2.0` | V | Threshold voltage. | default | none |
| `beta` | `beta` | `f64 = 0.0001` | A/V^2 | Transconductance parameter. | default | none |
| `lambda` | `lambda` | `f64 = 0.0` | 1/V | Channel length modulation param. | default | none |
| `rd` | `rd` | `f64 = 0.0` | Ω | Drain ohmic resistance. | default | none |
| `rs` | `rs` | `f64 = 0.0` | Ω | Source ohmic resistance. | default | none |
| `cgs` | `cgs` | `f64 = 0.0` | F | G-S junction capacitance. | default | none |
| `cgd` | `cgd` | `f64 = 0.0` | F | G-D junction cap. | default | none |
| `pb` | `pb` | `f64 = 1.0` | V | Gate junction potential. | default | none |
| `is` | `is` | `f64 = 1e-14` | A | Gate junction saturation current. | default | none |
| `n` | `n` | `f64 = 1.0` | — | Emission Coefficient for gate-drain and gate-source diodes. | default | none |
| `fc` | `fc` | `f64 = 0.5` | — | Forward bias junction fit parm. | default | none |
| `b` | `b` | `f64 = 1.0` | — | Doping tail parameter. | default | none |
| `tnom` | `tnom` | `f64 = 27.0` | °C | Parameter measurement temperature. | computed (ngspice: the run's nominal temperature, design 3.4 rule 6) | none |
| `tcv` | `tcv` | `f64 = 0.0` | V/K | Threshold voltage temperature coefficient. | default | none |
| `vtotc` | `vtotc` | `Option<f64>` | V/K | Threshold voltage temperature coefficient alternative. | option | none |
| `bex` | `bex` | `f64 = 0.0` | — | Mobility temperature exponent. | default | none |
| `betatce` | `betatce` | `Option<f64>` | %/K | Mobility temperature exponent alternative. | option | none |
| `xti` | `xti` | `Option<f64>` | — | Gate junction saturation current temperature exponent. | option | none |
| `eg` | `eg` | `f64 = 1.11` | eV | Bandgap voltage. | default | none |
| `kf` | `kf` | `f64 = 0.0` | — | Flicker Noise Coefficient. | default | none |
| `af` | `af` | `f64 = 1.0` | — | Flicker Noise Exponent. | default | none |
| `nlev` | `nlev` | `i32 = 2` | — | Noise equation selector: below 3 the channel noise of `2/3 gm`, 3 and above the channel-charge noise with `gdsnoi`; ngspice accepts any integer (`jfetnoi.c` tests only `nlev < 3`). | default | none (ngspice raises no error; ruling 2026-12-22) |
| `gdsnoi` | `gdsnoi` | `f64 = 1.0` | — | Channel noise coefficient. | default | none |

## `Jfet2(d, g, s)`

ngspice: element `J`, `.model ... njf|pjf level=2` (`jfet2/`). The Parker-Skellern model: the charge-control equations of the short-channel device with the thermal and drain-feedback relaxations; its parameter table differs from `Jfet`'s (design 3.1 rule 1).

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `polarity` | `njf`, `pjf` | `JfetPolarity = JfetPolarity::Njf` | — | The type keyword of the model card: `njf`, `pjf`. | default (ngspice has no default: the card names one) | none |
| `off` | `off` | `bool = false` | — | Device initially off. | flag | none |
| `area` | `area` | `f64 = 1.0` | — | Area factor. | default | none |
| `m` | `m` | `Option<f64>` | — | Parallel Multiplier. | option | none |
| `icvds` | `ic-vds` | `Option<f64>` | V | Initial D-S voltage. | computed | none |
| `icvgs` | `ic-vgs` | `Option<f64>` | V | Initial G-S voltage. | computed | none |
| `temp` | `temp` | `Option<f64>` | °C | Instance temperature. | option | none |
| `dtemp` | `dtemp` | `f64 = 0.0` | K | Instance temperature difference. | default | none |
| `tnom` | `tnom` | `f64 = 27.0` | °C | Parameter measurement temperature. | computed (ngspice: the run's nominal temperature, design 3.4 rule 6) | none |
| `acgam` | `acgam` | `f64 = 0.0` | — | Capacitance vds modulation (`psmodel.h` 92; `jfet2parm.h` has no description): the share of the drain voltage in the effective gate voltage of the gate charge, a pure number (`gac` of `psmodel.c` 274). | default | none |
| `af` | `af` | `f64 = 1.0` | — | Flicker Noise Exponent. | default | none |
| `beta` | `beta` | `f64 = 0.0001` | A/V^2 | Transconductance parameter. | default | none |
| `cds` | `cds` | `f64 = 0.0` | F | D-S junction capacitance. | default | none |
| `cgd` | `cgd` | `f64 = 0.0` | F | G-D junction capacitance. | default | none |
| `cgs` | `cgs` | `f64 = 0.0` | F | G-S junction capacitance. | default | none |
| `delta` | `delta` | `f64 = 0.0` | 1/W | Coef of thermal current reduction: the drain current is divided by `1 + delta/area · P`, `P` the averaged power in W (`psmodel.c` 191). | default | none |
| `hfeta` | `hfeta` | `f64 = 0.0` | — | Drain feedback modulation: the ac source feedback (`psmodel.h` 95, `eta` of `psmodel.c` 129). | default | none |
| `hfe1` | `hfe1` | `f64 = 0.0` | 1/V | Ac source feedback vgd modulation (`psmodel.h` 96): multiplies the trapped `vgd` in `eta` (`psmodel.c` 129). | default | none |
| `hfe2` | `hfe2` | `f64 = 0.0` | 1/V | Ac source feedback vgs modulation (`psmodel.h` 97): multiplies the trapped `vgs` in `eta` (`psmodel.c` 129). | default | none |
| `hfg1` | `hfg1` | `f64 = 0.0` | 1/V | Ac drain feedback vgs modulation (`psmodel.h` 99): multiplies the trapped `vgs` in `gam` (`psmodel.c` 130). | default | none |
| `hfg2` | `hfg2` | `f64 = 0.0` | 1/V | Ac drain feedback vgd modulation (`psmodel.h` 100): multiplies the trapped `vgd` in `gam` (`psmodel.c` 130). | default | none |
| `mvst` | `mvst` | `f64 = 0.0` | 1/V | Modulation index for subthreshold current: `vst (1 + mvst vds)` (`psmodel.c` 134). | default | none |
| `mxi` | `mxi` | `f64 = 0.0` | — | Saturation potential modulation parameter. | default | none |
| `fc` | `fc` | `f64 = 0.5` | — | Forward bias junction fit parm. | default | none |
| `ibd` | `ibd` | `f64 = 0.0` | A | Breakdown current of diode jnc. | default | none |
| `is` | `is` | `f64 = 1e-14` | A | Gate junction saturation current. | default | none |
| `kf` | `kf` | `f64 = 0.0` | — | Flicker Noise Coefficient. | default | none |
| `lambda` | `lambda` | `f64 = 0.0` | 1/V | Channel length modulation param. | default | none |
| `lfgam` | `lfgam` | `f64 = 0.0` | — | Drain feedback parameter. | default | none |
| `lfg1` | `lfg1` | `f64 = 0.0` | 1/V | Dc drain feedback vgs modulation (`psmodel.h` 78): multiplies the trapped `vgs` in the dc feedback (`psmodel.c` 128). | default | none |
| `lfg2` | `lfg2` | `f64 = 0.0` | 1/V | Dc drain feedback vgd modulation (`psmodel.h` 79): multiplies the trapped `vgd` in the dc feedback (`psmodel.c` 128). | default | none |
| `n` | `n` | `f64 = 1.0` | — | Gate junction ideality factor. | default | none |
| `p` | `p` | `f64 = 2.0` | — | Power law (triode region). | default | none |
| `vbi` | `vbi` | `f64 = 1.0` | V | Gate junction potential. | default | none |
| `q` | `q` | `f64 = 2.0` | — | Power Law (Saturated region). | default | none |
| `rd` | `rd` | `f64 = 0.0` | Ω | Drain ohmic resistance. | default | none |
| `rs` | `rs` | `f64 = 0.0` | Ω | Source ohmic resistance. | default | none |
| `taud` | `taud` | `f64 = 0.0` | s | Thermal relaxation time. | default | none |
| `taug` | `taug` | `f64 = 0.0` | s | Drain feedback relaxation time. | default | none |
| `vbd` | `vbd` | `f64 = 1.0` | V | Breakdown potential of diode jnc. | default | none |
| `ver` | `ver` | `f64 = 0.0` | — | Version number of PS model. | default | none |
| `vst` | `vst` | `f64 = 0.0` | V | Crit Poten subthreshold conductn. | default | none |
| `vt0` | `vt0` | `f64 = -2.0` | V | Threshold voltage. | default | none |
| `xc` | `xc` | `f64 = 0.0` | — | Amount of cap. red at pinch-off. | default | none |
| `xi` | `xi` | `f64 = 1000.0` | — | Velocity saturation index. | default | none |
| `z` | `z` | `f64 = 1.0` | — | Rate of velocity saturation. | default | none |
| `hfgam` | `hfgam` | `Option<f64>` | — | High freq drain feedback parm. | computed | none |

## Ngspice parameters with no param

| ngspice | Device | Row of design section 3.9 |
| --- | --- | --- |
| `ic` (the vector of initial conditions) | jfet | `ic-vector`: the scalar params `icvds`, `icvgs` |
| `njf`, `pjf` | jfet | `type-keyword`: the param `polarity` |
| `sens_*` | jfet | `sens` |
| `ic` (the vector of initial conditions) | jfet2 | `ic-vector`: the scalar params `icvds`, `icvgs` |
| `njf`, `pjf` | jfet2 | `type-keyword`: the param `polarity` |
| `sens_*` | jfet2 | `sens` |

## Decisions taken

1. **A real whose default is a constant and whose given-ness the setup does not read is `f64 = default`** (design 3.4 rule 1). **A real whose "given" flag the setup reads, whose default ngspice computes, or that has no default is `Option<f64>`** (rules 2 to 4): ngspice's `xti` of the JFET adds a `pow` term only when it is given, so its default of 3 is not a default; the model task narrows an `Option` to `f64` where the read changes no value, and writes that in its notes.
2. **Selectors and counts are `i32`**, with the range the model accepts written by the model task as a `where` (design 3.3); flags are `bool`.
3. **`polarity`** is the enum of ngspice's type keywords, default the first (the n-type); ngspice has no default, the model card always names one (spec 22.13 rule 9).
4. **`tnom`** is `f64 = 27.0` degrees Celsius, ngspice's built-in nominal temperature (design 3.4 rule 6); `temp` and `dtemp` are as in the passive page (design 3.7 rule 1); `m` is `Option<f64>`, left out `multiplicity()`, else 1 (rule 4).
5. **`ic` and its vectors** are the scalar params `icvds`, `icvgs` of the table: given, the branch is held at the value in the operating point of a transient (section 16 H7).
6. **The `where` column is `none` where ngspice's setup and temperature functions return no error for the parameter**; the model task adds the `where`s of the errors it finds when it reads the setup (design 3.5 rule 1) and lists them in its notes.
7. **Units** come from ngspice's manual and the load function: where ngspice's parameter table gives no description, the row says so and the unit is the one the quantity has in the equation that reads it.
8. **`Jfet2` is a module of its own** (design 3.1 rule 1: `level=2` selects another table). The Parker-Skellern equations are `Jfet2`'s; its params `hfe1`, `hfe2`, `hfg1`, `hfg2`, `lfg1`, `lfg2`, `acgam` have no description in ngspice's table (`jfet2parm.h`); their meanings and units are those of `psmodel.h` 70-103 and the equations of `psmodel.c` that read them.
9. **`vtotc`, `betatce` and `xti` are `Option<f64>`**: `jfettemp.c` reads their given-ness (`vtotc` given selects `vto + vtotc ΔT` over `vto - tcv ΔT`; `betatce` given selects `beta 1.01^(betatce ΔT)` over `beta (T / tnom)^bex`; `xti` given adds the `pow` term).

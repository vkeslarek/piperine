# Interface page: bipolar (`std::spice::bipolar`)

The page of the family `bipolar`: one section per module, one row per param. Written by T62 from design 3, `interface-review.md`, `models/bipolar.md` and `models/parameters.tsv`, and the ngspice-47 setup, temperature and parameter files of each device, by `tools/interface.py` (the rules it applies are the list under "Decisions taken"). Columns as in `passive.md`: *Param* is the MSL name, *ngspice* the ngspice name, *Unit* is `—` for a pure number.

## `Bjt(c, b, e, s)`

ngspice: element `Q`, `.model ... npn|pnp`, level 1 (`bjt/`). The Gummel-Poon model with the extensions of ngspice (`nkf`, the quasi-saturation set `rco`, `vo`, `gamma`, `qco`, the temperature coefficients). The substrate is a port (`s`, design 3.1 rule 5); `rc`, `re`, `rb` above zero give the internal collector, emitter and base nodes, and the substrate junction hangs from the collector or from the base by `subs`.

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `polarity` | `npn`, `pnp` | `BjtPolarity = BjtPolarity::Npn` | — | The type keyword of the model card: `npn`, `pnp`. | default (ngspice has no default: the card names one) | none |
| `off` | `off` | `bool = false` | — | Device initially off. | flag | none |
| `icvbe` | `icvbe` | `Option<f64>` | V | Initial B-E voltage. | computed | none |
| `icvce` | `icvce` | `Option<f64>` | V | Initial C-E voltage. | computed | none |
| `area` | `area` | `Option<f64>` | — | (Emitter) Area factor. | option | none |
| `areab` | `areab` | `Option<f64>` | — | Base area factor. | computed | none |
| `areac` | `areac` | `Option<f64>` | — | Collector area factor. | computed | none |
| `m` | `m` | `Option<f64>` | — | Parallel Multiplier. | option | none |
| `temp` | `temp` | `Option<f64>` | °C | Instance temperature. | option | none |
| `dtemp` | `dtemp` | `f64 = 0.0` | K | Instance temperature delta from circuit. | default | none |
| `subs` | `subs` | `Option<i32>` | — | Vertical or Lateral device. | computed (1 for `Npn`, -1 for `Pnp`; any other value is replaced by it, as `bjtsetup.c` does) | none |
| `tnom` | `tnom` | `f64 = 27.0` | °C | Parameter measurement temperature. | computed (ngspice: the run's nominal temperature, design 3.4 rule 6) | none |
| `is` | `is` | `f64 = 1e-16` | A | Saturation Current. | default | none |
| `ibe` | `ibe` | `Option<f64>` | A | Base-Emitter saturation Current. | option | none |
| `ibc` | `ibc` | `Option<f64>` | A | Base-Collector saturation Current. | option | none |
| `bf` | `bf` | `f64 = 100.0` | — | Ideal forward beta. | default | none |
| `nf` | `nf` | `f64 = 1.0` | — | Forward emission coefficient. | default | none |
| `vaf` | `vaf` | `Option<f64>` | V | Forward Early voltage. | option | none |
| `ikf` | `ikf` | `Option<f64>` | A | Forward beta roll-off corner current. | option | none |
| `ise` | `ise` | `f64 = 0.0` | A | B-E leakage saturation current. | default | none |
| `ne` | `ne` | `f64 = 1.5` | — | B-E leakage emission coefficient. | default | none |
| `br` | `br` | `f64 = 1.0` | — | Ideal reverse beta. | default | none |
| `nr` | `nr` | `f64 = 1.0` | — | Reverse emission coefficient. | default | none |
| `var` | `var` | `Option<f64>` | V | Reverse Early voltage. | option | none |
| `ikr` | `ikr` | `Option<f64>` | A | Reverse beta roll-off corner current. | option | none |
| `isc` | `isc` | `f64 = 0.0` | A | B-C leakage saturation current. | default | none |
| `nc` | `nc` | `f64 = 2.0` | — | B-C leakage emission coefficient. | default | none |
| `rb` | `rb` | `f64 = 0.0` | Ω | Zero bias base resistance. | default | none |
| `irb` | `irb` | `Option<f64>` | A | Current for base resistance=(rb+rbm)/2. | option | none |
| `rbm` | `rbm` | `Option<f64>` | Ω | Minimum base resistance. | computed | none |
| `re` | `re` | `Option<f64>` | Ω | Emitter resistance. | option | none |
| `rc` | `rc` | `Option<f64>` | Ω | Collector resistance. | option | none |
| `cje` | `cje` | `f64 = 0.0` | F | Zero bias B-E depletion capacitance. | default | none |
| `vje` | `vje` | `f64 = 0.75` | V | B-E built in potential. | default | none |
| `mje` | `mje` | `f64 = 0.33` | — | B-E junction grading coefficient. | default | none |
| `tf` | `tf` | `f64 = 0.0` | s | Ideal forward transit time. | default | none |
| `xtf` | `xtf` | `f64 = 0.0` | — | Coefficient for bias dependence of TF. | default | none |
| `vtf` | `vtf` | `Option<f64>` | V | Voltage giving VBC dependence of TF. | option | none |
| `itf` | `itf` | `f64 = 0.0` | A | High current dependence of TF. | default | none |
| `ptf` | `ptf` | `f64 = 0.0` | deg | Excess phase. | default | none |
| `cjc` | `cjc` | `f64 = 0.0` | F | Zero bias B-C depletion capacitance. | default | none |
| `vjc` | `vjc` | `f64 = 0.75` | V | B-C built in potential. | default | none |
| `mjc` | `mjc` | `f64 = 0.33` | — | B-C junction grading coefficient. | default | none |
| `xcjc` | `xcjc` | `f64 = 1.0` | — | Fraction of B-C cap to internal base. | default | none |
| `tr` | `tr` | `f64 = 0.0` | s | Ideal reverse transit time. | default | none |
| `cjs` | `cjs` | `f64 = 0.0` | F | Zero bias Substrate capacitance. | default | none |
| `vjs` | `vjs` | `f64 = 0.75` | V | Substrate junction built in potential. | default | none |
| `mjs` | `mjs` | `f64 = 0.0` | — | Substrate junction grading coefficient. | default | none |
| `xtb` | `xtb` | `f64 = 0.0` | — | Forward and reverse beta temp. exp.: the exponent of `(T/tnom)^xtb` at `tlev` 0 (pure number), the coefficient of `1 + xtb ΔT` at `tlev` 1 (then in 1/K) (`bjttemp.c` 231-235). | default | none |
| `eg` | `eg` | `f64 = 1.11` | eV | Energy gap for IS temp. dependency. | default | none |
| `xti` | `xti` | `f64 = 3.0` | — | Temp. exponent for IS. | default | none |
| `fc` | `fc` | `Option<f64>` | — | Forward bias junction fit parameter. | option | none |
| `kf` | `kf` | `f64 = 0.0` | — | Flicker Noise Coefficient. | default | none |
| `af` | `af` | `f64 = 1.0` | — | Flicker Noise Exponent. | default | none |
| `iss` | `iss` | `Option<f64>` | A | Substrate Jct. Saturation Current. | option | none |
| `ns` | `ns` | `f64 = 1.0` | — | Substrate current emission coefficient. | default | none |
| `rco` | `rco` | `Option<f64>` | Ω | Intrinsic coll. resistance. | option: given enables the quasi-saturation set (`bjtload.c` 507 reads `BJTintCollResistGiven`); a value under 0.01 is clamped to 0.01 (`bjtsetup.c` 163), so a card without `rco` has no quasi-saturation and the internal collector resistance of 0.01 Ω | none |
| `vo` | `vo` | `f64 = 10.0` | V | Epi drift saturation voltage. | default | none |
| `gamma` | `gamma` | `f64 = 1e-11` | — | Epi doping parameter: a pure number, `sqrt(1 + gamma exp(vbc / vt))` (`bjtload.c` 513). | default | none |
| `qco` | `qco` | `f64 = 0.0` | C | Epi Charge parameter. | default | none |
| `tlev` | `tlev` | `i32 = 0` | — | Selects the law of the temperature dependence of the currents and the gain (`bjttemp.c` 166-290): 0 and 1 the SPICE law, `is` by `exp(factlog)` (the energy gap and `xti`), the gain by `(T/tnom)^xtb` at 0 and by `1 + xtb ΔT` at 1; 3 the power laws `is^(1 + tis1 ΔT + tis2 ΔT²)` (and `tise`, `tisc`, `tiss` for the leakage and substrate currents); the gain by its own `tbf1`, `tbf2`, `tbr1`, `tbr2` when one is given. Any other value sets no saturation and no leakage current (`bjttemp.c` 166-183, 245-254): they stay at the zero of the new instance, and the gain factor at its initial 1 (231-235); the transistor carries only its `gmin` currents (twin `temperature_law_outside`). | default | none (ngspice raises no error; ruling 2026-12-22 as for `nlev`) |
| `tlevc` | `tlevc` | `i32 = 0` | — | Selects the law of the temperature dependence of the junction capacitances and potentials (`bjttemp.c` 260-310): 0 the SPICE law (`pbo`, `gmaold`, `gmanew` of the band-gap factor), 1 the linear laws `cje (1 + cte ΔT)`, `vje - tvje ΔT` (likewise `ctc`, `tvjc`, `cts`, `tvjs`); any other value sets none of them (the instance's fields stay zero), so every depletion charge is `0 · ∞`, not a number: an equilibrium solve, which stamps no charge, gives the currents' answer (twin `capacitance_law_outside`), a transient step or a sweep is refused as not finite (ngspice prints NaN in AC and stops a transient). | default | none (ngspice raises no error; ruling 2026-12-22 as for `nlev`) |
| `tbf1` | `tbf1` | `Option<f64>` | 1/K | BF 1. temperature coefficient. | option | none |
| `tbf2` | `tbf2` | `Option<f64>` | 1/K^2 | BF 2. temperature coefficient. | option | none |
| `tbr1` | `tbr1` | `Option<f64>` | 1/K | BR 1. temperature coefficient. | option | none |
| `tbr2` | `tbr2` | `Option<f64>` | 1/K^2 | BR 2. temperature coefficient. | option | none |
| `tikf1` | `tikf1` | `f64 = 0.0` | 1/K | IKF 1. temperature coefficient. | default | none |
| `tikf2` | `tikf2` | `f64 = 0.0` | 1/K^2 | IKF 2. temperature coefficient. | default | none |
| `tikr1` | `tikr1` | `f64 = 0.0` | 1/K | IKR 1. temperature coefficient. | default | none |
| `tikr2` | `tikr2` | `f64 = 0.0` | 1/K^2 | IKR 2. temperature coefficient. | default | none |
| `tirb1` | `tirb1` | `f64 = 0.0` | 1/K | IRB 1. temperature coefficient. | default | none |
| `tirb2` | `tirb2` | `f64 = 0.0` | 1/K^2 | IRB 2. temperature coefficient. | default | none |
| `tnc1` | `tnc1` | `f64 = 0.0` | 1/K | NC 1. temperature coefficient. | default | none |
| `tnc2` | `tnc2` | `f64 = 0.0` | 1/K^2 | NC 2. temperature coefficient. | default | none |
| `tne1` | `tne1` | `f64 = 0.0` | 1/K | NE 1. temperature coefficient. | default | none |
| `tne2` | `tne2` | `f64 = 0.0` | 1/K^2 | NE 2. temperature coefficient. | default | none |
| `tnf1` | `tnf1` | `f64 = 0.0` | 1/K | NF 1. temperature coefficient. | default | none |
| `tnf2` | `tnf2` | `f64 = 0.0` | 1/K^2 | NF 2. temperature coefficient. | default | none |
| `tnr1` | `tnr1` | `f64 = 0.0` | 1/K | NR 1. temperature coefficient. | default | none |
| `tnr2` | `tnr2` | `f64 = 0.0` | 1/K^2 | NR 2. temperature coefficient. | default | none |
| `trb1` | `trb1` | `f64 = 0.0` | 1/K | RB 1. temperature coefficient. | default | none |
| `trb2` | `trb2` | `f64 = 0.0` | 1/K^2 | RB 2. temperature coefficient. | default | none |
| `trc1` | `trc1` | `f64 = 0.0` | 1/K | RC 1. temperature coefficient. | default | none |
| `trc2` | `trc2` | `f64 = 0.0` | 1/K^2 | RC 2. temperature coefficient. | default | none |
| `tre1` | `tre1` | `f64 = 0.0` | 1/K | RE 1. temperature coefficient. | default | none |
| `tre2` | `tre2` | `f64 = 0.0` | 1/K^2 | RE 2. temperature coefficient. | default | none |
| `trm1` | `trm1` | `f64 = 0.0` | 1/K | RBM 1. temperature coefficient. | default | none |
| `trm2` | `trm2` | `f64 = 0.0` | 1/K^2 | RBM 2. temperature coefficient. | default | none |
| `tvaf1` | `tvaf1` | `f64 = 0.0` | 1/K | VAF 1. temperature coefficient. | default | none |
| `tvaf2` | `tvaf2` | `f64 = 0.0` | 1/K^2 | VAF 2. temperature coefficient. | default | none |
| `tvar1` | `tvar1` | `f64 = 0.0` | 1/K | VAR 1. temperature coefficient. | default | none |
| `tvar2` | `tvar2` | `f64 = 0.0` | 1/K^2 | VAR 2. temperature coefficient. | default | none |
| `ctc` | `ctc` | `f64 = 0.0` | 1/K | CJC temperature coefficient. | default | none |
| `cte` | `cte` | `f64 = 0.0` | 1/K | CJE temperature coefficient. | default | none |
| `cts` | `cts` | `f64 = 0.0` | 1/K | CJS temperature coefficient. | default | none |
| `tvjc` | `tvjc` | `f64 = 0.0` | V/K | VJC temperature coefficient: `vjc - tvjc ΔT` at `tlevc` 1 (`bjttemp.c` 289). | default | none |
| `tvje` | `tvje` | `f64 = 0.0` | V/K | VJE temperature coefficient: `vje - tvje ΔT` at `tlevc` 1 (`bjttemp.c` 273). | default | none |
| `tvjs` | `tvjs` | `f64 = 0.0` | V/K | VJS temperature coefficient: `vjs - tvjs ΔT` at `tlevc` 1 (`bjttemp.c` 308). | default | none |
| `titf1` | `titf1` | `f64 = 0.0` | 1/K | ITF 1. temperature coefficient. | default | none |
| `titf2` | `titf2` | `f64 = 0.0` | 1/K^2 | ITF 2. temperature coefficient. | default | none |
| `ttf1` | `ttf1` | `f64 = 0.0` | 1/K | TF 1. temperature coefficient. | default | none |
| `ttf2` | `ttf2` | `f64 = 0.0` | 1/K^2 | TF 2. temperature coefficient. | default | none |
| `ttr1` | `ttr1` | `f64 = 0.0` | 1/K | TR 1. temperature coefficient. | default | none |
| `ttr2` | `ttr2` | `f64 = 0.0` | 1/K^2 | TR 2. temperature coefficient. | default | none |
| `tmje1` | `tmje1` | `f64 = 0.0` | 1/K | MJE 1. temperature coefficient. | default | none |
| `tmje2` | `tmje2` | `f64 = 0.0` | 1/K^2 | MJE 2. temperature coefficient. | default | none |
| `tmjc1` | `tmjc1` | `f64 = 0.0` | 1/K | MJC 1. temperature coefficient. | default | none |
| `tmjc2` | `tmjc2` | `f64 = 0.0` | 1/K^2 | MJC 2. temperature coefficient. | default | none |
| `tmjs1` | `tmjs1` | `f64 = 0.0` | 1/K | MJS 1. temperature coefficient. | default | none |
| `tmjs2` | `tmjs2` | `f64 = 0.0` | 1/K^2 | MJS 2. temperature coefficient. | default | none |
| `tns1` | `tns1` | `f64 = 0.0` | 1/K | NS 1. temperature coefficient. | default | none |
| `tns2` | `tns2` | `f64 = 0.0` | 1/K^2 | NS 2. temperature coefficient. | default | none |
| `nkf` | `nkf` | `Option<f64>` | — | NKF High current beta rolloff exponent. | option | none |
| `tis1` | `tis1` | `f64 = 0.0` | 1/K | IS 1. temperature coefficient. | default | none |
| `tis2` | `tis2` | `f64 = 0.0` | 1/K^2 | IS 2. temperature coefficient. | default | none |
| `tise1` | `tise1` | `f64 = 0.0` | 1/K | ISE 1. temperature coefficient. | default | none |
| `tise2` | `tise2` | `f64 = 0.0` | 1/K^2 | ISE 2. temperature coefficient. | default | none |
| `tisc1` | `tisc1` | `f64 = 0.0` | 1/K | ISC 1. temperature coefficient. | default | none |
| `tisc2` | `tisc2` | `f64 = 0.0` | 1/K^2 | ISC 2. temperature coefficient. | default | none |
| `tiss1` | `tiss1` | `f64 = 0.0` | 1/K | ISS 1. temperature coefficient. | default | none |
| `tiss2` | `tiss2` | `f64 = 0.0` | 1/K^2 | ISS 2. temperature coefficient. | default | none |
| `quasimod` | `quasimod` | `i32 = 0` | — | Selects whether the quasi-saturation parameters follow the temperature (`bjttemp.c` 216): 1 gives `rco` (by `cn`), `vo` (by `d`) and `gamma` (by `xti` and the gap `vg`) their temperature laws; any other value keeps them at their values at `tnom`. Its table text in ngspice is a copy of `tlev`'s; it does not enable the quasi-saturation set (`rco` given does). | default | none (ngspice raises no error and any value other than 1 is the law of 0, `bjttemp.c` 216; ruling 2026-12-22 as for `nlev`) |
| `vg` | `vg` | `f64 = 1.206` | V | Energy gap for QS temp. dependency. | default | none |
| `cn` | `cn` | `Option<f64>` | — | Temperature exponent of RCI. | option | none |
| `d` | `d` | `Option<f64>` | — | Temperature exponent of VO: `vo (T / tnom)^d`, a pure number (`bjttemp.c` 219). | option | none |
| `vbe_max` | `vbe_max` | `f64 = 1e99` | V | Maximum voltage B-E junction. | default | none |
| `vbc_max` | `vbc_max` | `f64 = 1e99` | V | Maximum voltage B-C junction. | default | none |
| `vce_max` | `vce_max` | `f64 = 1e99` | V | Maximum voltage C-E branch. | default | none |
| `pd_max` | `pd_max` | `Option<f64>` | W | Maximum device power dissipation. | option | none |
| `ic_max` | `ic_max` | `f64 = 1e99` | A | Maximum collector current. | default | none |
| `ib_max` | `ib_max` | `f64 = 1e99` | A | Maximum base current. | default | none |
| `te_max` | `te_max` | `f64 = 1e99` | K | Maximum temperature: ngspice-47 stores it (`bjtmpar.c` 521-523, `bjtsetup.c` 401-402) and reads it in no check (`bjtsoachk.c` tests only `vbe_max` to `pd_max`). | default | none |
| `rth0` | `rth0` | `Option<f64>` | K/W | Thermal resistance junction to ambient. | option | none |

## Ngspice parameters with no param

| ngspice | Device | Row of design section 3.9 |
| --- | --- | --- |
| `ic` (the vector of initial conditions) | bjt | `ic-vector`: the scalar params `icvbe`, `icvce` |
| `npn`, `pnp` | bjt | `type-keyword`: the param `polarity` |
| `sens_*` | bjt | `sens` |

## Decisions taken

1. **A real whose default is a constant and whose given-ness the setup does not read is `f64 = default`** (design 3.4 rule 1). **A real whose "given" flag the setup reads, whose default ngspice computes, or that has no default is `Option<f64>`** (rules 2 to 4): ngspice's `rco` enables the quasi-saturation set only when it is given (`bjtload.c` 507), and `subs` is replaced by the polarity's default, so neither is a constant; the model task narrows an `Option` to `f64` where the read changes no value, and writes that in its notes.
2. **Selectors and counts are `i32`**, with the range the model accepts written by the model task as a `where` (design 3.3); flags are `bool`.
3. **`polarity`** is the enum of ngspice's type keywords, default the first (the n-type); ngspice has no default, the model card always names one (spec 22.13 rule 9).
4. **`tnom`** is `f64 = 27.0` degrees Celsius, ngspice's built-in nominal temperature (design 3.4 rule 6); `temp` and `dtemp` are as in the passive page (design 3.7 rule 1); `m` is `Option<f64>`, left out `multiplicity()`, else 1 (rule 4).
5. **`ic` and its vectors** are the scalar params `icvbe`, `icvce` of the table: given, the branch is held at the value in the operating point of a transient (section 16 H7).
6. **The `where` column is `none` where ngspice's setup and temperature functions return no error for the parameter**; the model task adds the `where`s of the errors it finds when it reads the setup (design 3.5 rule 1) and lists them in its notes.
7. **Units** come from ngspice's manual and the load function: where ngspice's parameter table gives no description, the row says so and the unit is the one the quantity has in the equation that reads it.
8. **`subs` is `Option<i32>`**: left out it is 1 (vertical) for an `npn` and -1 (lateral) for a `pnp`; any other value is replaced by that default, as `bjtsetup.c` does (design 3.5 rule 2).
9. **`areab` and `areac`** are `Option<f64>`, left out the emitter `area`.
10. **The quasi-saturation set `rco`, `vo`, `gamma`, `qco`, `vg`, `cn`, `d`** is part of this module; ngspice enables it when `rco` is given (`bjtload.c` 507 reads `BJTintCollResistGiven`; `bjtsetup.c` 163 raises a value under 0.01 to 0.01), so `rco` is an `Option<f64>` and a card that gives it, even as 0, has the set.
11. **`tlev` and `tlevc` carry the laws of the temperature equations as `i32`** with no unit: `tlev` 0, 1 and 3 select the laws of the currents and the gain, `tlevc` 0 and 1 those of the junction capacitances and potentials (the table of the rows `tlev`, `tlevc`); `quasimod` selects whether the quasi-saturation set follows the temperature; each accepts any integer, as ngspice does, and the rows say what another value computes.

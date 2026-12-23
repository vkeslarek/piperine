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

## `Vbic(c, b, e, s)`

ngspice: element `Q`, `.model ... npn|pnp level=4` (or `level=9`) (`vbic/`). VBIC 1.2 with self-heating and excess phase: the transport current with the Early effect through the depletion charges and the high-injection roll-off, the base currents of the intrinsic and extrinsic base, the parasitic substrate transistor, weak avalanche, the Kull quasi-saturation of the epitaxial collector, the B-E breakdown, the depletion charges with the smoothing `aje`, `ajc`, `ajs` and the reach-through `vrt`, `art`. Ports `c, b, e, s` (the substrate is a port, design 3.1 rule 5); `VbicSelfHeating` below adds the thermal port `tj`. Internal nodes: `collector` (`rcx` given), `base` (`rbx` given), `emitter` (`re` given), `substrate` (`rs` given), and always `collector_intrinsic`, `base_parasitic`, `base_intrinsic` (ngspice's `collCI`, `baseBP`, `baseBI`), and the excess-phase nodes `xf1`, `xf2` when `td` is above zero.

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `polarity` | `npn`, `pnp` | `BjtPolarity = BjtPolarity::Npn` | — | The type keyword of the model card: `npn`, `pnp`. | default (ngspice has no default: the card names one) | none |
| `area` | `area` | `f64 = 1.0` | — | Area factor. | default | none |
| `off` | `off` | `bool = false` | — | Device initially off: the first Newton iterate of the operating point starts with the junctions at 0 V instead of at their critical voltage (`vbicload.c` 250-268); it changes the path to the operating point, never the answer (spec 22.13 rule 12). | flag | none |
| `icvbe` | `icvbe` | `Option<f64>` | V | Initial B-E voltage. | computed | none |
| `icvce` | `icvce` | `Option<f64>` | V | Initial C-E voltage. | computed | none |
| `temp` | `temp` | `Option<f64>` | °C | Instance temperature. | option | none |
| `dtemp` | `dtemp` | `f64 = 0.0` | K | Instance delta temperature. | default (ngspice adds it to the instance temperature even when `temp` is given, `vbictemp.c` 39-41: the module adds it on top of `device_kelvin(temp, dtemp)` when `temp` is given) | none |
| `m` | `m` | `Option<f64>` | — | Multiplier. | option | none |
| `selft` | `selft` | `Option<i32>` | — | Self-heating switch: 0 off, 1 on (with `rth` above zero); read by `VbicSelfHeating` only, `Vbic` has no thermal node. | option: left out, self-heating is on when `rth` is above zero; given, it is on only when it is 1 and `rth` is above zero (`vbicsetup.c` 471-481); any other value turns it off, ngspice refuses none | none |
| `tnom` | `tnom` | `f64 = 27.0` | °C | Parameter measurement temperature. | default: `vbicsetup.c` 41-43 sets 27 degrees Celsius when it is left out, not the run's nominal temperature | none |
| `rcx` | `rcx` | `Option<f64>` | Ω | Extrinsic coll resistance: given, stored as at least 0.01 (`vbicmpar.c` 20, 43-49) and the node `collector` exists; left out, 0 and the branch is a short (`vbicsetup.c`). | option: given, `vbicmpar.c` 43-49 stores at least 0.01 and `vbicsetup.c` makes the node `collector`; left out, `vbicsetup.c` sets 0 and the branch is a short | none |
| `rci` | `rci` | `f64 = 0.1` | Ω | Intrinsic coll resistance: a value below 0.01 is read as 0.01 (`vbicmpar.c` 20, 50-56). | default | none |
| `vo` | `vo` | `f64 = 0.0` | V | Epi drift saturation voltage. | default | none |
| `gamm` | `gamm` | `f64 = 0.0` | — | Epi doping parameter. | default | none |
| `hrcf` | `hrcf` | `f64 = 1.0` | — | High current RC factor. | default | none |
| `rbx` | `rbx` | `Option<f64>` | Ω | Extrinsic base resistance: given, stored as at least 0.01 (`vbicmpar.c` 20, 69-75) and the node `base` exists; left out, 0 and the branch is a short (`vbicsetup.c`). | option: given, `vbicmpar.c` 69-75 stores at least 0.01 and `vbicsetup.c` makes the node `base`; left out, `vbicsetup.c` sets 0 and the branch is a short | none |
| `rbi` | `rbi` | `f64 = 0.1` | Ω | Intrinsic base resistance: a value below 0.01 is read as 0.01 (`vbicmpar.c` 20, 76-82). | default | none |
| `re` | `re` | `Option<f64>` | Ω | Intrinsic emitter resistance: given, stored as at least 0.01 (`vbicmpar.c` 20, 83-89) and the node `emitter` exists; left out, 0 and the branch is a short (`vbicsetup.c`). | option: given, `vbicmpar.c` 83-89 stores at least 0.01 and `vbicsetup.c` makes the node `emitter`; left out, `vbicsetup.c` sets 0 and the branch is a short | none |
| `rs` | `rs` | `Option<f64>` | Ω | Intrinsic substrate resistance: given, stored as at least 0.01 (`vbicmpar.c` 20, 90-96) and the node `substrate` exists; left out, 0 and the branch is a short (`vbicsetup.c`). | option: given, `vbicmpar.c` 90-96 stores at least 0.01 and `vbicsetup.c` makes the node `substrate`; left out, `vbicsetup.c` sets 0 and the branch is a short | none |
| `rbp` | `rbp` | `f64 = 0.1` | Ω | Parasitic base resistance: a value below 0.01 is read as 0.01 (`vbicmpar.c` 20, 97-103). | default | none |
| `is` | `is` | `f64 = 1e-16` | A | Transport saturation current. | default | none |
| `nf` | `nf` | `f64 = 1.0` | — | Forward emission coefficient. | default | none |
| `nr` | `nr` | `f64 = 1.0` | — | Reverse emission coefficient. | default | none |
| `fc` | `fc` | `f64 = 0.9` | — | Fwd bias depletion capacitance limit. | default | none |
| `cbeo` | `cbeo` | `f64 = 0.0` | F | Extrinsic B-E overlap capacitance. | default | none |
| `cje` | `cje` | `f64 = 0.0` | F | Zero bias B-E depletion capacitance. | default | none |
| `pe` | `pe` | `f64 = 0.75` | V | B-E built in potential. | default | none |
| `me` | `me` | `f64 = 0.33` | — | B-E junction grading coefficient. | default | none |
| `aje` | `aje` | `f64 = -0.5` | — | B-E capacitance smoothing factor. | default | none |
| `cbco` | `cbco` | `f64 = 0.0` | F | Extrinsic B-C overlap capacitance. | default | none |
| `cjc` | `cjc` | `f64 = 0.0` | F | Zero bias B-C depletion capacitance. | default | none |
| `qco` | `qco` | `f64 = 0.0` | C | Epi charge parameter. | default | none |
| `cjep` | `cjep` | `f64 = 0.0` | F | B-C extrinsic zero bias capacitance. | default | none |
| `pc` | `pc` | `f64 = 0.75` | V | B-C built in potential. | default | none |
| `mc` | `mc` | `f64 = 0.33` | — | B-C junction grading coefficient. | default | none |
| `ajc` | `ajc` | `f64 = -0.5` | — | B-C capacitance smoothing factor. | default | none |
| `cjcp` | `cjcp` | `f64 = 0.0` | F | Zero bias S-C capacitance. | default | none |
| `ps` | `ps` | `f64 = 0.75` | V | S-C junction built in potential. | default | none |
| `ms` | `ms` | `f64 = 0.33` | — | S-C junction grading coefficient. | default | none |
| `ajs` | `ajs` | `f64 = -0.5` | — | S-C capacitance smoothing factor. | default | none |
| `ibei` | `ibei` | `f64 = 1e-18` | A | Ideal B-E saturation current. | default | none |
| `wbe` | `wbe` | `f64 = 1.0` | — | Portion of `ibei` from `Vbei`, `1 - wbe` from `Vbex`: 1 puts the whole B-E current on the intrinsic base, 0 on the extrinsic base. | default | none |
| `nei` | `nei` | `f64 = 1.0` | — | Ideal B-E emission coefficient. | default | none |
| `iben` | `iben` | `f64 = 0.0` | A | Non-ideal B-E saturation current. | default | none |
| `nen` | `nen` | `f64 = 2.0` | — | Non-ideal B-E emission coefficient. | default | none |
| `ibci` | `ibci` | `f64 = 1e-16` | A | Ideal B-C saturation current. | default | none |
| `nci` | `nci` | `f64 = 1.0` | — | Ideal B-C emission coefficient. | default | none |
| `ibcn` | `ibcn` | `f64 = 0.0` | A | Non-ideal B-C saturation current. | default | none |
| `ncn` | `ncn` | `f64 = 2.0` | — | Non-ideal B-C emission coefficient. | default | none |
| `avc1` | `avc1` | `f64 = 0.0` | 1/V | B-C weak avalanche parameter 1. | default | none |
| `avc2` | `avc2` | `f64 = 0.0` | V | B-C weak avalanche parameter 2. | default | none |
| `isp` | `isp` | `f64 = 0.0` | A | Parasitic transport saturation current. | default | none |
| `wsp` | `wsp` | `f64 = 1.0` | — | Portion of ICCP. | default | none |
| `nfp` | `nfp` | `f64 = 1.0` | — | Parasitic fwd emission coefficient. | default | none |
| `ibeip` | `ibeip` | `f64 = 0.0` | A | Ideal parasitic B-E saturation current. | default | none |
| `ibenp` | `ibenp` | `f64 = 0.0` | A | Non-ideal parasitic B-E saturation current. | default | none |
| `ibcip` | `ibcip` | `f64 = 0.0` | A | Ideal parasitic B-C saturation current. | default | none |
| `ncip` | `ncip` | `f64 = 1.0` | — | Ideal parasitic B-C emission coefficient. | default | none |
| `ibcnp` | `ibcnp` | `f64 = 0.0` | A | Nonideal parasitic B-C saturation current. | default | none |
| `ncnp` | `ncnp` | `f64 = 2.0` | — | Nonideal parasitic B-C emission coefficient. | default | none |
| `vef` | `vef` | `f64 = 0.0` | V | Forward Early voltage. | default | none |
| `ver` | `ver` | `f64 = 0.0` | V | Reverse Early voltage. | default | none |
| `ikf` | `ikf` | `f64 = 0.0` | A | Forward knee current. | default | none |
| `ikr` | `ikr` | `f64 = 0.0` | A | Reverse knee current. | default | none |
| `ikp` | `ikp` | `f64 = 0.0` | A | Parasitic knee current. | default | none |
| `tf` | `tf` | `f64 = 0.0` | s | Ideal forward transit time. | default | none |
| `qtf` | `qtf` | `f64 = 0.0` | — | Variation of TF with base-width modulation. | default | none |
| `xtf` | `xtf` | `f64 = 0.0` | — | Coefficient for bias dependence of TF. | default | none |
| `vtf` | `vtf` | `f64 = 0.0` | V | Voltage giving VBC dependence of TF. | default | none |
| `itf` | `itf` | `f64 = 0.0` | A | High current dependence of TF. | default | none |
| `tr` | `tr` | `f64 = 0.0` | s | Ideal reverse transit time. | default | none |
| `td` | `td` | `f64 = 0.0` | s | Forward excess-phase delay time: above zero, the transport current passes the second-order network of the nodes `xf1`, `xf2` (`vbicload.c` 702-748). | default: ngspice reads its given flag only as `given && td > 0` (`vbicsetup.c` 485), which is `td > 0` since the default is 0; above zero the excess-phase nodes `xf1`, `xf2` exist | none |
| `kfn` | `kfn` | `f64 = 0.0` | — | B-E Flicker Noise Coefficient. | default | none |
| `afn` | `afn` | `f64 = 1.0` | — | B-E Flicker Noise Exponent. | default | none |
| `bfn` | `bfn` | `f64 = 1.0` | — | B-E Flicker Noise 1/f dependence. | default | none |
| `xre` | `xre` | `f64 = 0.0` | — | Temperature exponent of RE. | default | none |
| `xrbi` | `xrbi` | `f64 = 0.0` | — | Temperature exponent of RBI. | default | none |
| `xrci` | `xrci` | `f64 = 0.0` | — | Temperature exponent of RCI. | default | none |
| `xrs` | `xrs` | `f64 = 0.0` | — | Temperature exponent of RS. | default | none |
| `xvo` | `xvo` | `f64 = 0.0` | — | Temperature exponent of VO. | default | none |
| `ea` | `ea` | `f64 = 1.12` | eV | Activation energy for IS. | default | none |
| `eaie` | `eaie` | `f64 = 1.12` | eV | Activation energy for IBEI. | default | none |
| `eaic` | `eaic` | `f64 = 1.12` | eV | Activation energy for IBCI/IBEIP. | default | none |
| `eais` | `eais` | `f64 = 1.12` | eV | Activation energy for IBCIP. | default | none |
| `eane` | `eane` | `f64 = 1.12` | eV | Activation energy for IBEN. | default | none |
| `eanc` | `eanc` | `f64 = 1.12` | eV | Activation energy for IBCN/IBENP. | default | none |
| `eans` | `eans` | `f64 = 1.12` | eV | Activation energy for IBCNP. | default | none |
| `xis` | `xis` | `f64 = 3.0` | — | Temperature exponent of IS. | default | none |
| `xii` | `xii` | `f64 = 3.0` | — | Temperature exponent of IBEI,IBCI,IBEIP,IBCIP. | default | none |
| `xin` | `xin` | `f64 = 3.0` | — | Temperature exponent of IBEN,IBCN,IBENP,IBCNP. | default | none |
| `tnf` | `tnf` | `f64 = 0.0` | 1/K | Temperature exponent of NF. | default | none |
| `tavc` | `tavc` | `f64 = 0.0` | 1/K | Temperature exponent of AVC2. | default | none |
| `rth` | `rth` | `f64 = 0.0` | K/W | Thermal resistance from the thermal node to the ambient; above zero it enables self-heating in `VbicSelfHeating` (`Vbic` has no thermal node, as ngspice's four-terminal instance ties it to ground). | default: ngspice reads its given flag only as `given && rth > 0` (`vbicsetup.c` 471-481), which is `rth > 0`; the flag also raises `cth` to 1e-12 (`vbicsetup.c` 482-483), which only a self-heating device reads | none |
| `cth` | `cth` | `f64 = 0.0` | J/K | Thermal capacitance of the thermal node; raised to 1e-12 when `rth` is given (`vbicsetup.c` 482-483). Read by `VbicSelfHeating` only. | default | none |
| `vrt` | `vrt` | `f64 = 0.0` | V | Punch-through voltage of internal B-C junction. | default | none |
| `art` | `art` | `f64 = 0.1` | — | Smoothing parameter for reach-through. | default | none |
| `ccso` | `ccso` | `f64 = 0.0` | F | Fixed C-S capacitance. | default | none |
| `qbm` | `qbm` | `f64 = 0.0` | — | Selects the normalized base charge: below 0.5 VBIC's `qb = (q1 + (q1^(1/nkf) + 4 q2)^nkf) / 2`, else the SGP form `qb = q1 (1 + (1 + 4 q2)^nkf) / 2` (`vbicload.c`). | default | none |
| `nkf` | `nkf` | `f64 = 0.5` | — | High current beta rolloff. | default | none |
| `xikf` | `xikf` | `f64 = 0.0` | — | Temperature exponent of IKF. | default | none |
| `xrcx` | `xrcx` | `f64 = 0.0` | — | Temperature exponent of RCX. | default | none |
| `xrbx` | `xrbx` | `f64 = 0.0` | — | Temperature exponent of RBX. | default | none |
| `xrbp` | `xrbp` | `f64 = 0.0` | — | Temperature exponent of RBP. | default | none |
| `isrr` | `isrr` | `f64 = 1.0` | — | Separate IS for fwd and rev. | default | none |
| `xisr` | `xisr` | `f64 = 0.0` | — | Temperature exponent of ISR. | default | none |
| `dear` | `dear` | `f64 = 0.0` | eV | Delta activation energy for ISRR. | default | none |
| `eap` | `eap` | `f64 = 1.12` | eV | Activation energy for ISP. | default | none |
| `vbbe` | `vbbe` | `f64 = 0.0` | V | B-E breakdown voltage. | default | none |
| `nbbe` | `nbbe` | `f64 = 1.0` | — | B-E breakdown emission coefficient. | default | none |
| `ibbe` | `ibbe` | `f64 = 1e-06` | A | B-E breakdown current. | default | none |
| `tvbbe1` | `tvbbe1` | `f64 = 0.0` | 1/K | Linear temperature coefficient of VBBE. | default | none |
| `tvbbe2` | `tvbbe2` | `f64 = 0.0` | 1/K^2 | Quadratic temperature coefficient of VBBE. | default | none |
| `tnbbe` | `tnbbe` | `f64 = 0.0` | 1/K | Temperature coefficient of NBBE. | default | none |
| `ebbe` | `ebbe` | `f64 = 0.0` | — | `exp(-vbbe / (nbbe vt))`: accepted, and replaced by the value ngspice computes at the device temperature (`vbictemp.c` 338-339, `vbicload.c` `EBBEatT`); the value given is read by nothing. | default | none |
| `dtemp_model` | `dtemp` | `f64 = 0.0` | K | Locale temperature difference: added to the device temperature of the temperature mapping of the model (`vbictemp.c` 176, `vbicload.c` 132), not to the thermal voltage of the limiting nor to the temperature of the thermal noise. | default (renamed: the instance has its own `dtemp`, design 3.2 rule 3 does not merge two meanings) | none |
| `vbe_max` | `vbe_max` | `f64 = 1e99` | V | Maximum voltage B-E junction. | default | none |
| `vbc_max` | `vbc_max` | `f64 = 1e99` | V | Maximum voltage B-C junction. | default | none |
| `vce_max` | `vce_max` | `f64 = 1e99` | V | Maximum voltage C-E branch. | default | none |
| `vsub_max` | `vsub_max` | `f64 = 1e99` | V | Maximum voltage C-substrate branch. | default | none |
| `vbefwd` | `vbefwd` | `f64 = 0.2` | V | Maximum forward voltage of the B-E junction: the bound of the operating-region record, for the B-E and, as ngspice does (`vbicsoachk.c` 91-123), the B-C voltage. | default | none |
| `vbcfwd` | `vbcfwd` | `f64 = 0.2` | V | Maximum forward voltage of the B-C junction: accepted and read by nothing; the operating-region check of `vbicsoachk.c` (96-121) compares the B-C voltage with `vbefwd`. | default | none |
| `vsubfwd` | `vsubfwd` | `f64 = 0.2` | V | Maximum forward voltage C-substrate junction. | default | none |

## `VbicSelfHeating(c, b, e, s, tj)`

The same params as `Vbic` (the table above, row for row); the module exists because a carrier port is never optional (design 3.1 rule 4). It is ngspice's five-terminal instance: the thermal node `tj` (a `Thermal` port, its potential the rise above the device temperature) receives the dissipated power and carries the thermal resistance `rth` and the capacitance `cth` to the ambient (`gnd`), both scaled by `area` and `m` as ngspice scales them. The model equations read the device temperature plus the rise, limited by `limitlog` with ngspice's tolerance of 100 K. Self-heating is on when `rth` is above zero and `selft` is left out or 1 (`vbicsetup.c` 471-481); off, the module contributes nothing to `tj` and reads no rise, as ngspice's instance does with its fifth node.

## `Hicum2(c, b, e, s)`

ngspice: element `Q`, `.model ... npn|pnp`, level 8 (`hicum2/`). HICUM level 2 (version 2.4.0 of the model): the transfer current of the generalized integral charge-control relation, whose hole charge the model iterates in a loop of its own (`calc_it`, `hicumL2.cpp` 997-1080), the base, avalanche, tunnelling and substrate currents, the depletion and minority charges, the vertical non-quasi-static nodes and the lateral NQS shunt of the base resistance. The substrate is a port (`s`, design 3.1 rule 5). `rcx`, `rbx`, `re`, `rsu` given and non-zero, and `rbi0` non-zero, give the internal nodes `ci`, `bp`, `ei`, `si`, `bi`; `flsh` 1 or 2 with `rth` above 0 gives the internal thermal node `tj` of the temperature rise, which this module keeps inside (ngspice creates it when the instance has no fifth terminal, `hicum2setup.c` 633; the node is not named `dt`, HICUM's name, because the instance param `dt` has that name).

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `polarity` | `npn`, `pnp` | `BjtPolarity = BjtPolarity::Npn` | — | The type keyword of the model card: `npn`, `pnp` (ngspice's `type`). | default (ngspice: an unknown type is `npn`, `hicum2setup.c` 38) | none |
| `area` | `area` | `f64 = 1.0` | — | Area factor. | default | none |
| `off` | `off` | `bool = false` | — | Device initially off: a path-only param. It seeds the first Newton iterate with the junctions at 0 V, as ngspice's MODEINITJCT seed and INITFIX test do (`hicumL2.cpp` 1267, 1285, 2749), and changes the path to the operating point, never the answer (spec 22.13 rule 12). | flag | none |
| `ic` | `ic` | `[Option<f64>; 3] = [None, None, None]` | V | Initial conditions in ngspice's order: the B-E, the C-E and the C-S voltage, the third held as the S-C junction voltage (`hicum2param.c` 48-63, `hicumL2.cpp` 1255). | each element an option: a given one holds its branch at its value in the operating point of a transient | none |
| `m` | `m` | `Option<f64>` | — | Multiplier. | option | none |
| `temp` | `temp` | `Option<f64>` | °C | Instance temperature. | option | none |
| `dt` | `dt` | `f64 = 0.0` | K | Instance delta temperature. | default (ngspice adds it to the temperature even when `temp` is given, `hicumL2temp.cpp` 131) | none |
| `tnom` | `tnom` | `f64 = 27.0` | °C | Temperature at which parameters are specified. | computed (ngspice: the run's nominal temperature, design 3.4 rule 6) | none |
| `c10` | `c10` | `f64 = 2e-30` | A^2 s | GICCR constant. | default | none |
| `qp0` | `qp0` | `f64 = 2e-14` | C | Zero-bias hole charge. | default | none |
| `ich` | `ich` | `f64 = 0.0` | A | High-current correction for 2D and 3D effects. | default | none |
| `hf0` | `hf0` | `f64 = 1.0` | — | Weight factor for the low current minority charge. | default | none |
| `hfe` | `hfe` | `f64 = 1.0` | — | Emitter minority charge weighting factor in HBTs. | default | none |
| `hfc` | `hfc` | `f64 = 1.0` | — | Collector minority charge weighting factor in HBTs. | default | none |
| `hjei` | `hjei` | `f64 = 1.0` | — | B-E depletion charge weighting factor in HBTs. | default | none |
| `ahjei` | `ahjei` | `f64 = 0.0` | — | Parameter describing the slope of hjEi(VBE). | default | none |
| `rhjei` | `rhjei` | `f64 = 1.0` | — | Smoothing parameter for hjEi(VBE) at high voltage. | default | none |
| `hjci` | `hjci` | `f64 = 1.0` | — | B-C depletion charge weighting factor in HBTs. | default | none |
| `ibeis` | `ibeis` | `f64 = 1e-18` | A | Internal B-E saturation current. | default | none |
| `mbei` | `mbei` | `f64 = 1.0` | — | Internal B-E current ideality factor. | default | none |
| `ireis` | `ireis` | `f64 = 0.0` | A | Internal B-E recombination saturation current. | default | none |
| `mrei` | `mrei` | `f64 = 2.0` | — | Internal B-E recombination current ideality factor. | default | none |
| `ibeps` | `ibeps` | `f64 = 0.0` | A | Peripheral B-E saturation current. | default | none |
| `mbep` | `mbep` | `f64 = 1.0` | — | Peripheral B-E current ideality factor. | default | none |
| `ireps` | `ireps` | `f64 = 0.0` | A | Peripheral B-E recombination saturation current. | default | none |
| `mrep` | `mrep` | `f64 = 2.0` | — | Peripheral B-E recombination current ideality factor. | default | none |
| `mcf` | `mcf` | `f64 = 1.0` | — | Non-ideality factor for III-V HBTs. | default | none |
| `tbhrec` | `tbhrec` | `f64 = 0.0` | s | Base current recombination time constant at B-C barrier for high forward injection. | default | none |
| `ibcis` | `ibcis` | `f64 = 1e-16` | A | Internal B-C saturation current. | default | none |
| `mbci` | `mbci` | `f64 = 1.0` | — | Internal B-C current ideality factor. | default | none |
| `ibcxs` | `ibcxs` | `f64 = 0.0` | A | External B-C saturation current. | default | none |
| `mbcx` | `mbcx` | `f64 = 1.0` | — | External B-C current ideality factor. | default | none |
| `ibets` | `ibets` | `f64 = 0.0` | A | B-E tunneling saturation current. | default | none |
| `abet` | `abet` | `f64 = 40.0` | — | Exponent factor for tunneling current. | default | none |
| `tunode` | `tunode` | `i32 = 1` | — | Specifies the base node connection for the tunneling current. | default | none (ngspice returns no error: 1 puts the tunnelling current on the peripheral junction `bp`-`ei`, 0 on the internal one `bi`-`ei`; any other value computes no tunnelling current, `hicumL2.cpp` 801-840, and stamps that zero on `bi`-`ei`, 2295) |
| `favl` | `favl` | `Option<f64>` | 1/V | Avalanche current factor. | option: given, even as 0, limits the internal B-C voltage against the avalanche voltage `3 vdci_t` (`hicumL2.cpp` 1759); the avalanche current itself needs `favl > 0` and `cjci0 > 0` (`hicumL2.cpp` 1131); left out, 0 | none |
| `qavl` | `qavl` | `f64 = 0.0` | C | Exponent factor for avalanche current. | default | none |
| `kavl` | `kavl` | `f64 = 0.0` | — | Flag/factor for turning strong avalanche on. | default | none |
| `alfav` | `alfav` | `f64 = 0.0` | 1/K | Relative TC for FAVL. | default | none |
| `alqav` | `alqav` | `f64 = 0.0` | 1/K | Relative TC for QAVL. | default | none |
| `alkav` | `alkav` | `f64 = 0.0` | 1/K | Relative TC for KAVL. | default | none |
| `rbi0` | `rbi0` | `f64 = 0.0` | Ω | Zero bias internal base resistance. | default | none |
| `rbx` | `rbx` | `f64 = 0.0` | Ω | External base series resistance. | default (ngspice reads `rbxGiven && rbx != 0`, `hicumL2.cpp` 2250, which with the default 0 is `rbx != 0`): non-zero gives the external base node `bp` (`hicum2setup.c` 573); 0 makes `b` and `bp` one node | none |
| `fgeo` | `fgeo` | `f64 = 0.6557` | — | Factor for geometry dependence of emitter current crowding. | default | none |
| `fdqr0` | `fdqr0` | `f64 = 0.0` | — | Correction factor for modulation by B-E and B-C space charge layer. | default | none |
| `fcrbi` | `fcrbi` | `f64 = 0.0` | — | Ratio of HF shunt to total internal capacitance (lateral NQS effect). | default | none |
| `fqi` | `fqi` | `f64 = 1.0` | — | Ration of internal to total minority charge. | default | none |
| `re` | `re` | `f64 = 0.0` | Ω | Emitter series resistance. | default (ngspice reads `reGiven && re != 0`, `hicumL2.cpp` 2257, which with the default 0 is `re != 0`): non-zero gives the internal emitter node `ei` (`hicum2setup.c` 588); 0 makes `e` and `ei` one node | none |
| `rcx` | `rcx` | `f64 = 0.0` | Ω | External collector series resistance. | default (ngspice reads `rcxGiven && rcx != 0`, `hicumL2.cpp` 2243, which with the default 0 is `rcx != 0`): non-zero gives the internal collector node `ci` (`hicum2setup.c` 557); 0 makes `c` and `ci` one node | none |
| `itss` | `itss` | `f64 = 0.0` | A | Substrate transistor transfer saturation current. | default | none |
| `msf` | `msf` | `f64 = 1.0` | — | Forward ideality factor of substrate transfer current. | default | none |
| `iscs` | `iscs` | `f64 = 0.0` | A | C-S diode saturation current. | default | none |
| `msc` | `msc` | `f64 = 1.0` | — | Ideality factor of C-S diode current. | default | none |
| `tsf` | `tsf` | `f64 = 0.0` | s | Transit time for forward operation of substrate transistor. | default | none |
| `rsu` | `rsu` | `f64 = 0.0` | Ω | Substrate series resistance. | default (ngspice reads `rsuGiven && rsu != 0`, `hicumL2.cpp` 2264, which with the default 0 is `rsu != 0`): non-zero gives the internal substrate node `si` (`hicum2setup.c` 603); 0 makes `s` and `si` one node | none |
| `csu` | `csu` | `f64 = 0.0` | F | Substrate shunt capacitance. | default | none |
| `cjei0` | `cjei0` | `f64 = 1e-20` | F | Internal B-E zero-bias depletion capacitance. | default | none |
| `vdei` | `vdei` | `f64 = 0.9` | V | Internal B-E built-in potential. | default | none |
| `zei` | `zei` | `f64 = 0.5` | — | Internal B-E grading coefficient. | default | none |
| `ajei` | `ajei` | `f64 = 2.5` | — | Ratio of maximum to zero-bias value of internal B-E capacitance. | default | none |
| `cjep0` | `cjep0` | `f64 = 1e-20` | F | Peripheral B-E zero-bias depletion capacitance. | default | none |
| `vdep` | `vdep` | `f64 = 0.9` | V | Peripheral B-E built-in potential. | default | none |
| `zep` | `zep` | `f64 = 0.5` | — | Peripheral B-E grading coefficient. | default | none |
| `ajep` | `ajep` | `f64 = 2.5` | — | Ratio of maximum to zero-bias value of peripheral B-E capacitance. | default | none |
| `cjci0` | `cjci0` | `f64 = 1e-20` | F | Internal B-C zero-bias depletion capacitance. | default | none |
| `vdci` | `vdci` | `f64 = 0.7` | V | Internal B-C built-in potential. | default | none |
| `zci` | `zci` | `f64 = 0.4` | — | Internal B-C grading coefficient. | default | none |
| `vptci` | `vptci` | `f64 = 100.0` | V | Internal B-C punch-through voltage. | default | none |
| `cjcx0` | `cjcx0` | `f64 = 1e-20` | F | External B-C zero-bias depletion capacitance. | default | none |
| `vdcx` | `vdcx` | `f64 = 0.7` | V | External B-C built-in potential. | default | none |
| `zcx` | `zcx` | `f64 = 0.4` | — | External B-C grading coefficient. | default | none |
| `vptcx` | `vptcx` | `f64 = 100.0` | V | External B-C punch-through voltage. | default | none |
| `fbcpar` | `fbcpar` | `f64 = 0.0` | — | Partitioning factor of parasitic B-C cap. | default | none |
| `fbepar` | `fbepar` | `f64 = 1.0` | — | Partitioning factor of parasitic B-E cap. | default | none |
| `cjs0` | `cjs0` | `f64 = 0.0` | F | C-S zero-bias depletion capacitance. | default | none |
| `vds` | `vds` | `f64 = 0.6` | V | C-S built-in potential. | default | none |
| `zs` | `zs` | `f64 = 0.5` | — | C-S grading coefficient. | default | none |
| `vpts` | `vpts` | `f64 = 100.0` | V | C-S punch-through voltage. | default | none |
| `cscp0` | `cscp0` | `f64 = 0.0` | F | Perimeter S-C zero-bias depletion capacitance. | default | none |
| `vdsp` | `vdsp` | `f64 = 0.6` | V | Perimeter S-C built-in potential. | default | none |
| `zsp` | `zsp` | `f64 = 0.5` | — | Perimeter S-C grading coefficient. | default | none |
| `vptsp` | `vptsp` | `f64 = 100.0` | V | Perimeter S-C punch-through voltage. | default | none |
| `t0` | `t0` | `f64 = 0.0` | s | Low current forward transit time at VBC=0V. | default (ngspice reads `t0Given && t0 > 0`, `hicum2setup.c` 477, which with the default 0 is `t0 > 0`): above 0, with `alit` or `alqf` above 0 and `flnqs` non-zero or `flcomp` under 2.3, turns on the vertical NQS nodes `xf`, `xf1`, `xf2` (`hicum2setup.c` 646) | none |
| `dt0h` | `dt0h` | `f64 = 0.0` | s | Time constant for base and B-C space charge layer width modulation. | default | none |
| `tbvl` | `tbvl` | `f64 = 0.0` | s | Time constant for modeling carrier jam at low VCE. | default | none |
| `tef0` | `tef0` | `f64 = 0.0` | s | Neutral emitter storage time. | default | none |
| `gtfe` | `gtfe` | `f64 = 1.0` | — | Exponent factor for current dependence of neutral emitter storage time. | default | none |
| `thcs` | `thcs` | `f64 = 0.0` | s | Saturation time constant at high current densities. | default | none |
| `ahc` | `ahc` | `f64 = 0.1` | — | Smoothing factor for current dependence of base and collector transit time. | default | none |
| `fthc` | `fthc` | `f64 = 0.0` | — | Partitioning factor for base and collector portion. | default | none |
| `rci0` | `rci0` | `f64 = 150.0` | Ω | Internal collector resistance at low electric field. | default | none |
| `vlim` | `vlim` | `f64 = 0.5` | V | Voltage separating ohmic and saturation velocity regime. | default | none |
| `vces` | `vces` | `f64 = 0.1` | V | Internal C-E saturation voltage. | default | none |
| `vpt` | `vpt` | `f64 = 100.0` | V | Collector punch-through voltage. | default | none |
| `aick` | `aick` | `f64 = 0.001` | — | Smoothing term for ICK. | default | none |
| `delck` | `delck` | `f64 = 2.0` | — | Fitting factor for critical current. | default | none |
| `tr` | `tr` | `f64 = 0.0` | s | Storage time for inverse operation. | default | none |
| `vcbar` | `vcbar` | `f64 = 0.0` | V | Barrier voltage. | default | none |
| `icbar` | `icbar` | `f64 = 0.0` | A | Normalization parameter. | default | none |
| `acbar` | `acbar` | `f64 = 0.01` | — | Smoothing parameter for barrier voltage. | default | none |
| `cbepar` | `cbepar` | `f64 = 0.0` | F | Total parasitic B-E capacitance. | default | none |
| `cbcpar` | `cbcpar` | `f64 = 0.0` | F | Total parasitic B-C capacitance. | default | none |
| `alqf` | `alqf` | `f64 = 0.167` | — | Factor for additional delay time of minority charge. | default | none |
| `alit` | `alit` | `f64 = 0.333` | — | Factor for additional delay time of transfer current. | default | none |
| `flnqs` | `flnqs` | `i32 = 0` | — | Flag for turning on and off of vertical NQS effect. | default | none (ngspice returns no error: non-zero turns on the vertical NQS nodes, with `t0` and `alit` or `alqf`, `hicum2setup.c` 477) |
| `kf` | `kf` | `f64 = 0.0` | A^(1-af) | Flicker noise coefficient. | default | none |
| `af` | `af` | `f64 = 2.0` | — | Flicker noise exponent factor. | default | none |
| `cfbe` | `cfbe` | `i32 = -1` | — | Flag for determining where to tag the flicker noise source. | default | none (ngspice returns no error: -1 puts the flicker noise of the base current on `bi`-`ei`, any other value on `bp`-`ei`, `hicum2noise.c` 185) |
| `flcono` | `flcono` | `i32 = 0` | — | Flag for turning on and off of correlated noise implementation. | default | none (ngspice returns no error, and reads it nowhere: ngspice-47 has no correlated noise, Decisions taken) |
| `kfre` | `kfre` | `f64 = 0.0` | A^(1-afre) | Emitter resistance flicker noise coefficient. | default | none |
| `afre` | `afre` | `f64 = 2.0` | — | Emitter resistance flicker noise exponent factor. | default | none |
| `latb` | `latb` | `f64 = 0.0` | — | Scaling factor for collector minority charge in direction of emitter width. | default | none |
| `latl` | `latl` | `f64 = 0.0` | — | Scaling factor for collector minority charge in direction of emitter length. | default | none |
| `vgb` | `vgb` | `f64 = 1.17` | V | Bandgap voltage extrapolated to 0 K. | default | none |
| `alt0` | `alt0` | `f64 = 0.0` | 1/K | First order relative TC of parameter T0. | default | none |
| `kt0` | `kt0` | `f64 = 0.0` | 1/K^2 | Second order relative TC of parameter T0. | default | none |
| `zetaci` | `zetaci` | `f64 = 0.0` | — | Temperature exponent for RCI0. | default | none |
| `alvs` | `alvs` | `f64 = 0.0` | 1/K | Relative TC of saturation drift velocity. | default | none |
| `alces` | `alces` | `f64 = 0.0` | 1/K | Relative TC of VCES. | default | none |
| `zetarbi` | `zetarbi` | `f64 = 0.0` | — | Temperature exponent of internal base resistance. | default | none |
| `zetarbx` | `zetarbx` | `f64 = 0.0` | — | Temperature exponent of external base resistance. | default | none |
| `zetarcx` | `zetarcx` | `f64 = 0.0` | — | Temperature exponent of external collector resistance. | default | none |
| `zetare` | `zetare` | `f64 = 0.0` | — | Temperature exponent of emitter resistance. | default | none |
| `zetacx` | `zetacx` | `f64 = 1.0` | — | Temperature exponent of mobility in substrate transistor transit time. | default | none |
| `vge` | `vge` | `f64 = 1.17` | V | Effective emitter bandgap voltage. | default | none |
| `vgc` | `vgc` | `f64 = 1.17` | V | Effective collector bandgap voltage. | default | none |
| `vgs` | `vgs` | `f64 = 1.17` | V | Effective substrate bandgap voltage. | default | none |
| `f1vg` | `f1vg` | `f64 = -0.000102377` | V/K | Coefficient K1 in T-dependent band-gap equation. | default | none |
| `f2vg` | `f2vg` | `f64 = 0.00043215` | V/K | Coefficient K2 in T-dependent band-gap equation. | default | none |
| `zetact` | `zetact` | `f64 = 3.0` | — | Exponent coefficient in transfer current temperature dependence. | default | none |
| `zetabet` | `zetabet` | `f64 = 3.5` | — | Exponent coefficient in B-E junction current temperature dependence. | default | none |
| `alb` | `alb` | `f64 = 0.0` | 1/K | Relative TC of forward current gain for V2.1 model. | default | none |
| `dvgbe` | `dvgbe` | `f64 = 0.0` | V | Bandgap difference between B and B-E junction used for hjEi0 and hf0. | default | none |
| `zetahjei` | `zetahjei` | `f64 = 1.0` | — | Temperature coefficient for ahjEi. | default | none |
| `zetavgbe` | `zetavgbe` | `f64 = 1.0` | — | Temperature coefficient for hjEi0. | default | none |
| `flsh` | `flsh` | `i32 = 0` | — | Flag for turning on and off self-heating effect. | default | none (ngspice returns no error: 1 or 2 turns on self-heating with `rth` given and above 0, `hicum2setup.c` 476; 1 heats with the power of the transfer and avalanche currents, 2 adds the power of the junction currents, of `rbi` and of the series resistances, `hicumL2.cpp` 2113-2140) |
| `rth` | `rth` | `f64 = 0.0` | K/W | Thermal resistance. | default (ngspice reads `rthGiven && rth > 0`, `hicum2setup.c` 476, which with the default 0 is `rth > 0`; `rthGiven` also raises a `cth` under 1e-12 to 1e-12, `hicum2setup.c` 460, which only the self-heating reads): above 0 with `flsh` 1 or 2 turns on self-heating | none |
| `zetarth` | `zetarth` | `f64 = 0.0` | — | Temperature coefficient for Rth. | default | none |
| `alrth` | `alrth` | `f64 = 0.0` | 1/K | First order relative TC of parameter Rth. | default | none |
| `cth` | `cth` | `f64 = 0.0` | J/K | Thermal capacitance. | default | none |
| `flcomp` | `flcomp` | `f64 = 0.0` | — | Flag for compatibility with v2.1 model (0=v2.1). | default (a real in ngspice's table: the version number of the model the card was written for, compared with 2.3 and 2.4) | none |
| `vbe_max` | `vbe_max` | `f64 = 1e99` | V | Maximum voltage B-E junction. | default | none |
| `vbc_max` | `vbc_max` | `f64 = 1e99` | V | Maximum voltage B-C junction. | default | none |
| `vce_max` | `vce_max` | `f64 = 1e99` | V | Maximum voltage C-E branch. | default | none |

## `Hicum2SelfHeating(c, b, e, s, tj)`

The same params as `Hicum2` (the table above, row for row); the module exists because a carrier port is never optional (design 3.1 rule 4): it is ngspice's instance with its fifth terminal `temp`. The thermal port `tj` (`Thermal`) carries the temperature rise over the device temperature: the module computes its temperature from `device_kelvin(...) + dt + potential(tj)`, gives the dissipated power to `tj` and puts the thermal resistance `rth` and capacitance `cth` between `tj` and the reference. With `flsh` 0, or `rth` left out or 0, ngspice disconnects the terminal (`hicum2setup.c` 641) and the module leaves `tj` without a branch.

## Ngspice parameters with no param

| ngspice | Device | Row of design section 3.9 |
| --- | --- | --- |
| `ic` (the vector of initial conditions) | bjt | `ic-vector`: the scalar params `icvbe`, `icvce` |
| `npn`, `pnp` | bjt | `type-keyword`: the param `polarity` |
| `sens_*` | bjt | `sens` |
| `ic` (the vector of initial conditions) | vbic | `ic-vector`: the scalar params `icvbe`, `icvce` |
| `vers`, `vref` | vbic | `level-version`: the module |
| `npn`, `pnp` | vbic | `type-keyword`: the param `polarity` |
| `sens_*` | vbic | `sens` |
| `version` | hicum2 | `level-version`: the module |
| `type`, `npn`, `pnp` | hicum2 | `type-keyword`: the param `polarity` |
| `tk`, `dtsh`, `it` | hicum2 | `read-only`: ngspice's table marks them settable, but `hicum2param.c` refuses them (`E_BADPARM`); they are the operating-point variables `tk`, `dtsh`, `it` |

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
12. **`Vbic` and `VbicSelfHeating` are ngspice's four- and five-terminal VBIC** (design 3.1 rule 4). ngspice ties a missing thermal node to ground (`inp2q.c` 80-82), so its four-terminal instance reads a rise of zero whatever `rth` is: `Vbic` has no thermal port and reads none, and `rth`, `cth`, `selft` are params of both modules (they are ngspice's model params), inert in `Vbic`. `level=4` and `level=9` both select this table; neither is a param. The thermal port of `VbicSelfHeating` is `tj` (design 3.2 rule 5, the name of a junction-temperature terminal; coordinator ruling 2026-12-22, as `Hicum2SelfHeating`, `DiodeSelfHeating` and `VdmosSelfHeating`): an ngspice element's nodes have no names, and `dt` is an instance param of HICUM, so the port takes the name the library gives every thermal terminal.
13. **`selft` is `Option<i32>`, `td` and `rth` are `f64 = 0.0`**: the setup reads the given flags of `td` and `rth` only together with `> 0` (`vbicsetup.c` 471-489), so a default of 0 gives the same results; `selft` changes the result when given (any value but 1 turns self-heating off) and when left out (on), so it stays an `Option`. ngspice refuses no value of any VBIC param: there is no `where`. Its setter replaces seven: a given `rcx`, `rci`, `rbx`, `rbi`, `re`, `rs` or `rbp` below 0.01, zero and negative values included, is stored as 0.01 (`R_MIN`, `vbicmpar.c` 20, 43-103), and the module reads each as `value.max(0.01)`. So a given `rcx`, `rbx`, `re`, `rs` always has its node (`vbicsetup.c` tests the stored value against 0): these four are `Option<f64>`, given the node and the clamped value, left out a short; `rci`, `rbi`, `rbp` default to 0.1, above the bound, and their nodes always exist.
14. **The model's `dtemp` is the param `dtemp_model`**: the model and the instance both have a `dtemp`, with two meanings (the instance's is added to the run's temperature, the model's only to the device temperature of the temperature mapping, `vbictemp.c` 176 and `vbicload.c` 132), so design 3.2 rule 3 does not merge them and the module needs two names. This is the row `(vbic, model, dtemp) -> dtemp_model` of the closed rename table of design 3.2 rule 2 and spec 22.13 rule 6 (coordinator ruling 2026-12-22).
15. **The instance temperature is ngspice's**: `vbictemp.c` 39-41 adds the instance `dtemp` to `temp` when both are given, where `device_kelvin(temp, dtemp)` ignores `dtemp`; the module calls `device_kelvin` and adds `dtemp` when `temp` is given (spec 22.13 rule 10 is kept: the call is there, and the sum is ngspice's).
16. **`ebbe` and `vbcfwd` are params that nothing reads**: ngspice accepts both and replaces `ebbe` by its own value (`vbictemp.c` 338-339), and its operating-region check reads `vbefwd` for the B-C voltage too (`vbicsoachk.c` 91-123). They are params because ngspice accepts them (design 3.9 is closed); their `///` says they are not read. **Coverage** (coordinator ruling 2 of the second lane-d fix round): every param of `Vbic` and `VbicSelfHeating` is set by name in some twin, so the ceiling of `bipolar/vbic` in `coverage.tsv`, the count of params no twin sets (`src/spice/gates.rs`), is 0. Every param but nine also moves a compared answer above its contract (measured with ngspice-47, the param removed). **The nine inert by effect**, each with its reason and what holds it instead: `vbe_max`, `vbc_max`, `vce_max`, `vsub_max`, `vbefwd`, `vbcfwd`, `vsubfwd` only write records (`vbicsoachk.c` prints and changes no vector), so the cell `soa_limits` holds that they change nothing and the test `the_vbic_writes_a_record_for_each_bound_ngspice_warns_of` holds the records of the twin `safe_operating_area` to the warnings ngspice-47 prints for it under `.options warn=2`; `ebbe` is replaced, as above; `off` changes the path to the operating point, never the answer (spec 22.13 rule 12; `vbicload.c` 250-268): the cell `cut_off` sets it where the circuit has one operating point, and ngspice-47 brings a latch of two npn with `off` on one to the same state as without it (its source stepping starts from zero). `icvbe` and `icvce` move the answer: the deck `initial_conditions` has no `.ic` line, so ngspice's `uic` start takes the junction voltages from them (`vbicload.c` 238-249; `vbicgetic.c` reads the node `.ic` only for a value not given), and removing either moves the answer by more than 300 times the contract.
17. **`vers` and `vref`** (the VBIC revision, 1.2, and a reference version) are read by no equation of `vbic/`: they are the `level-version` row of design 3.9.
18. **Units** are those of the VBIC 1.2 parameter list (`gamm`, `hrcf`, `qtf`, `wbe`, `wsp`, `art`, `qbm`, the `x...` exponents and the noise coefficients are pure numbers; `avc1` is 1/V and `avc2` V; `tnf`, `tavc`, `tnbbe`, `tvbbe1` are 1/K and `tvbbe2` 1/K^2; the activation energies are eV).
19. **The reported quantities** of `vbicask.c` are named `let`s of the `analog` block (design 3.8): `vbe`, `vbc`, `ic`, `ib`, `ie`, `p`, `beta`, `gm`, `go`, `gpi`, `gmu`, `gx`, `cbe`, `cbex`, `cbc`, `cbcx`, `cbep`, `cbcp`, `qbe`, `qbc`; the substrate current `is` is `is_` (design 3.8 rule 1): spec 21 rule 5 accepts a `let is` in the `analog` block, but the param `is` keeps the path `<instance>.is` and the shadowing `let` is not listed, so the host could not read the current under ngspice's name; the trailing `_` is the one spec 22.13 rule 6 gives a keyword. The rename table of `generate.rs` has no row for it: it renames card names, and a reported quantity is on no card. `power` and `betad` are ngspice aliases of `p` and `beta`.
20. **The safe-operating-area check** (`vbicsoachk.c`) is an `on settle()` reaction in the form of `Capacitor`'s: a record with the fields `voltage` and `limit` on a stream of its own per exceeded limit (`vbic_base_emitter_over_voltage` for `vbe_max`, `vbic_base_collector_over_voltage` for `vbc_max`, `vbic_collector_emitter_over_voltage` for `vce_max`, `vbic_collector_substrate_over_voltage` for `vsub_max`), one on `vbic_substrate_forward_bias` when the substrate junction is forward biased beyond `vsubfwd`, and the operating-region record (off, saturation, forward, reverse) that ngspice prints only under `.option soacheck=2`: here it is a stream of its own, which a host reads by subscribing to it.
21. **`Hicum2` keeps the thermal node inside; `Hicum2SelfHeating` makes it the port `tj`** (design 3.1 rule 4, 3.2 rule 5). ngspice's names win (ruling 2026-12-22): the instance param is `dt` (`IP("dt", HICUM_DTEMP)`, `hicum2.c`), as ngspice names it, and `temp` stays; ngspice adds `dt` to a given `temp` too (`hicumL2temp.cpp` 129-131), so the module reads `device_kelvin(temp, 0.0) + dt`, not the `device_kelvin(temp, dtemp)` of spec 22.13 rule 10, which names that exception; so the thermal node cannot be `dt`, HICUM's own name for it (`dT`), nor `temp`, ngspice's name of the fifth terminal and of a param. It is `tj`, the name design 3.2 rule 5 gives a junction-temperature terminal, in both modules (a port of `Hicum2SelfHeating`, an internal node of `Hicum2`). Both modules have the same params and share their equations through the functions of `hicum2.msl`.
22. **HICUM's `ic` is the param `ic: [Option<f64>; 3] = [None, None, None]`** in ngspice's order, the B-E, the C-E and the C-S voltage (`hicum2param.c` 48-63, the fields `HICUMicVBE`, `HICUMicVCE`, `HICUMicVCS`): ngspice's table has only the vector, so the vector is the param (rulings 2026-12-22, and 9 of the lane-d fix round). A card giving k values gives the first k, as ngspice's vector of one, two or three elements does; each given value holds its branch in the operating point of a transient (section 16 H7), node differences with no sign. A value left out holds nothing: the branch takes the operating point, where ngspice takes the node difference of the `.ic` values (`hicum2getic.c` 33-47). ngspice names the third the C-S voltage (`hicum2getic.c` 43-47) but its load uses it as the S-C junction voltage (`hicumL2.cpp` 1255): the module holds `v(si, ci)` at it, as the load does. The reported collector current, ngspice's `ic`, collides with the param and is `ic_` (spec 21 rule 5, as VBIC's `is_`).
23. **`favl` is the one `Option<f64>` of the model**: `hicumL2.cpp` 1759 limits the B-C voltage when it is given, even as 0. `rbx`, `re`, `rcx`, `rsu`, `t0`, `rth`, which the map lists as given-ness reads, are `f64 = 0.0`: ngspice reads each as `given && value != 0` (or `> 0`), which with the default 0 is the value test alone (decision 1: the read changes no value). The table says where each is read.
24. **`tunode`, `flnqs`, `cfbe`, `flcono`, `flsh` are `i32`** (`IF_INTEGER` in ngspice's table), **`flcomp` is `f64`** (`IF_REAL`: a version number). ngspice returns no error for any of their values, so none has a `where` (design 3.5 rule 1); the table states what each value does.
25. **`tk`, `dtsh`, `it` are not params**: ngspice's table writes them `IOPU`, but `HICUMparam` returns `E_BADPARM` for them; they are the device temperature, its rise by self-heating and the transfer current, reported as operating-point variables. They are the row `read-only` of design 3.9 (ruling 2026-12-22).
26. **`flcono` is a param that changes nothing**: ngspice-47 reads it nowhere (`hicum2noise.c` has no correlated noise); the module keeps it so a card that sets it is accepted, and its noise has no correlation term, as ngspice's.
27. **A pnp is HICUM's, the type applied once** (ruling 6 of the lane-d fix round, 2026-12-22): the junction voltages are `type` times the node differences and the currents and charges are contributed as `type` times the model's values, so a pnp is the npn of the same card mirrored. ngspice-47 multiplies the junction voltages by `type` a second time (`hicumL2.cpp` 1790-1797) and its pnp solves no circuit, so a pnp has no oracle: its matrix cell is a `reason` and a closed-form test holds the pnp to the mirrored npn (`deviations.md` HICUM-1).
28. **Coverage by effect** (ruling 10 of the lane-d fix round): every param is set by a twin of `tests/spice/bipolar/hicum2/` in a cell where removing it moves ngspice-47's answer above the cell's contract (measured on scratch decks), `kf`, `af` and `cfbe` through the per-source noise cells. Six are inert by effect, moving no compared output, and each is still set by name in a twin of the directory: `off` (in `area_multiplier`) changes the path to the operating point, never the answer (spec 22.13 rule 12), a path-only param; `flcono` (in `parameter_coverage`) is read by no ngspice file (decision 26); `vbe_max`, `vbc_max`, `vce_max` (in `parameter_coverage`) only print warnings in ngspice (`hicum2soachk.c`), which no contract compares, and the records the module writes past each bound are read by `a_hicum2_past_each_safe_operating_area_bound_writes_its_record_and_one_inside_writes_none` (bench `soa_records.msl`); `polarity` (in `gummel_pnp.msl`, the fixture of the reason cell `gummel_pnp`) has no oracle (`deviations.md` HICUM-1) and is held by the closed form `a_hicum2_pnp_is_the_npn_mirrored`. `Hicum2SelfHeating` shares every equation and is run by `self_heating_port`. The ceiling of `coverage.tsv` is the gate's by-name count, the params no MSL twin of the directory sets: 0 for both modules.
29. **The units are HICUM's manual's**: `c10` is A²s, `qp0` and `qavl` are charges, `favl` is 1/V, `vlim` is a voltage; the generic table of the tool gives other units to these names for other devices.

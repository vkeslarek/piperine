# Interface page: bsim (`std::spice::bsim`)

The page of the family `bsim`: one section per module, one row per param. The sections of `Bsim3`, `Bsim3V32`, `Bsim3V1`, `Bsim3V0` are written by T100 from design 3, `models/bsim.md`, the ngspice-47 files `bsim3/{b3,b3set,b3temp,b3check,b3ld,b3noi,b3ask,b3soachk}.c` and `devsup.c` (the ACM functions), and the BSIM3v3.3 manual (units, appendix A), by `tools/interface.py bsim3` (its bsim3 block). Columns as in `passive.md`: *Param* is the MSL name, *ngspice* the ngspice name, *Unit* is `—` for a pure number.

## `Bsim3(d, g, s, b)`

ngspice: element `M`, `.model ... nmos|pmos`, level 8 and 49 with `version` 3.3.0 (`bsim3/`, 11 546 lines of C). The BSIM3v3.3.0 transistor of Berkeley: four ports; internal nodes `drain` and `source` behind the drain and source resistances (`rsh nrd`, or the ACM resistances when `acm` is not 0) when they are not 0, and `charge` (the NQS charge) when `nqsmod` is 1. 17 states. Noise sources `rd`, `rs`, `id`, `1overf`. Newton limiting `fetlim`, `limvds`, `pnjlim`. The size- and temperature-dependent parameters (ngspice's `pParam`) are body `let`s: each base `X` of the 83 binned sets is `X + lX / leff + wX / weff + pX / (leff weff)` (µm when `binunit` is 1). Reported quantities (`b3ask.c`, 30): `gmbs`, `gm`, `gds`, `vdsat`, `vth`, `id`, `vbs`, `vgs`, `vds`, `ibd`, `ibs`, `gbd`, `gbs`, `qb`, `cqb`, `qg`, `cqg`, `qd`, `cqd`, `cgg`, `cgd`, `cgs`, `cdg`, `cdd`, `cds`, `cbg`, `cbd`, `cbs`, `capbd`, `capbs`.

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `polarity` | `nmos`, `pmos` | `MosfetPolarity = MosfetPolarity::Nmos` | — | The type keyword of the model card: `nmos`, `pmos` (ngspice's `type`, +1 or -1). | default (ngspice has no default: the card names one) | none |
| `l` | `l` | `f64 = 5e-06` | m | Length. | default | none |
| `w` | `w` | `f64 = 5e-06` | m | Width. | default | none |
| `m` | `m` | `Option<f64>` | — | Parallel multiplier. | option: left out `multiplicity()`, else 1 (design 3.7 rule 4) | none |
| `ad` | `ad` | `Option<f64>` | m^2 | Drain area. | option: left out 0; `acm` 2, 3, 12 (with `calcacm` 1) read the given-ness and compute the area from `hdif`, `wmlt`, `w` (`devsup.c` 280-330) | none |
| `as_` | `as` | `Option<f64>` | m^2 | Source area. | option: as `ad`, for the source | none |
| `pd` | `pd` | `Option<f64>` | m | Drain perimeter. | option: as `ad`, the perimeter | none |
| `ps` | `ps` | `Option<f64>` | m | Source perimeter. | option: as `ad`, the source perimeter | none |
| `nrd` | `nrd` | `Option<f64>` | — | Number of squares in drain. | computed: left out 1 when `acm` is 0, else 0 (`b3set.c` 933); `acm` 2, 3, 12, 13 read the given-ness (`devsup.c` 217) | none |
| `nrs` | `nrs` | `Option<f64>` | — | Number of squares in source. | computed: as `nrd` (`b3set.c` 956) | none |
| `off` | `off` | `bool = false` | — | Device is initially off. It seeds the first Newton iterate of an equilibrium solve with every limited voltage at zero (`b3ld.c` 203-215): a path-only param, it changes the path to the operating point and never the answer (spec §22.13 rule 12). | flag | none |
| `nqsmod` | `nqsmod` | `i32 = 0` | — | Non-quasi-static model selector. | default: one param for the instance and the model rows (design 3.2 rule 1); a value other than 0 or 1 is replaced by 0, as `b3set.c` 73 and 966 do (a body `let`) | none |
| `acnqsmod` | `acnqsmod` | `i32 = 0` | — | AC NQS model selector. | default: one param for the instance and the model rows; a value other than 0 or 1 is replaced by 0 (`b3set.c` 79, 973; a body `let`) | none |
| `geo` | `geo` | `i32 = 0` | — | ACM model drain/source connection. | default | none (`devsup.c` 309-333: 0 and 2 leave the drain unshared, 0 and 1 the source, any other value shares both) |
| `delvto` | `delvto` | `f64 = 0.0` | V | Zero bias threshold voltage variation. | default | none |
| `mulu0` | `mulu0` | `f64 = 1.0` | — | Low field mobility multiplier. | default | none |
| `icvgs` | `icvgs` | `Option<f64>` | V | GS initial voltage. | option: given, the branch is held at it in the operating point of a transient; left out, the seed of `MODEINITJCT` is 0 (`b3set.c` 946) | none |
| `icvds` | `icvds` | `Option<f64>` | V | DS initial voltage. | option: as `icvgs` | none |
| `icvbs` | `icvbs` | `Option<f64>` | V | BS initial voltage. | option: as `icvgs` | none |
| `capmod` | `capmod` | `i32 = 3` | — | Capacitance model selector. | default | `capmod >= 0 && capmod <= 3` (`b3ld.c` 1255-2240: one branch each; another value reads unset charges) |
| `mobmod` | `mobmod` | `i32 = 1` | — | Mobility model selector. | default | none (`b3ld.c` 804-822: any value but 1 and 2 runs the third form) |
| `noimod` | `noimod` | `i32 = 1` | — | Noise model selector. | default | `noimod >= 1 && noimod <= 6` (`b3noi.c` 181-218: any other value adds an unset local as the channel noise) |
| `acm` | `acm` | `i32 = 0` | — | Area calculation method selector. | default | `acm` one of 0, 1, 2, 3, 11, 12, 13 (`devsup.c` 208, 263, 382: any other value leaves the resistances and saturation currents unset) |
| `calcacm` | `calcacm` | `i32 = 0` | — | Area calculation method ACM=12. | default | none (`devsup.c` 281, 294, 491, 510 test `== 1`) |
| `paramchk` | `paramchk` | `i32 = 0` | — | Model parameter checking selector. | default | none (`b3check.c` 234 tests `== 1`) |
| `binunit` | `binunit` | `i32 = 1` | — | Bin unit selector. | default | none (`b3temp.c` 240 tests `== 1`) |
| `tox` | `tox` | `f64 = 1.5e-08` | m | Gate oxide thickness in meters. | default | `tox > 0.0` (`b3check.c` 61, fatal) |
| `toxm` | `toxm` | `Option<f64>` | m | Gate oxide thickness used in extraction. | computed: left out `tox` (`b3set.c` 88) | given, `> 0.0` (`b3check.c` 67, fatal) |
| `cdsc` | `cdsc` | `f64 = 0.00024` | F/m^2 | Drain/Source and channel coupling capacitance. | default | none |
| `cdscb` | `cdscb` | `f64 = 0.0` | F/(V m^2) | Body-bias dependence of cdsc. | default | none |
| `cdscd` | `cdscd` | `f64 = 0.0` | F/(V m^2) | Drain-bias dependence of cdsc. | default | none |
| `cit` | `cit` | `f64 = 0.0` | F/m^2 | Interface state capacitance. | default | none |
| `nfactor` | `nfactor` | `f64 = 1.0` | — | Subthreshold swing Coefficient. | default | none |
| `xj` | `xj` | `f64 = 1.5e-07` | m | Junction depth in meters. | default | none |
| `vsat` | `vsat` | `f64 = 80000.0` | m/s | Saturation velocity at tnom. | default | none |
| `at` | `at` | `f64 = 33000.0` | m/s | Temperature coefficient of vsat. | default | none |
| `a0` | `a0` | `f64 = 1.0` | — | Non-uniform depletion width effect coefficient. | default | none |
| `ags` | `ags` | `f64 = 0.0` | 1/V | Gate bias coefficient of Abulk. | default | none |
| `a1` | `a1` | `f64 = 0.0` | 1/V | Non-saturation effect coefficient. | default | none |
| `a2` | `a2` | `f64 = 1.0` | — | Non-saturation effect coefficient. | default | none |
| `keta` | `keta` | `f64 = -0.047` | 1/V | Body-bias coefficient of non-uniform depletion width effect. | default | none |
| `nsub` | `nsub` | `f64 = 6e16` | cm^-3 | Substrate doping concentration. | default (`b3temp.c` 640 reads its given-ness only for a warning) | none |
| `nch` | `nch` | `Option<f64>` | cm^-3 | Channel doping concentration. A value above 1e20 is read in m^-3 and multiplied by 1e-6 before the binning (`b3mpar.c`). | computed: left out 1.7e17, but when `gamma1` is given the binned value after the check is `3.021e22 (gamma1 cox)^2` (`b3temp.c` 617) | none |
| `ngate` | `ngate` | `f64 = 0.0` | cm^-3 | Poly-gate doping concentration. A value above 1.000001e24 is read in m^-3 and multiplied by 1e-6 before the binning (`b3mpar.c`). | default | none |
| `gamma1` | `gamma1` | `Option<f64>` | V^0.5 | Vth body coefficient. | computed: left out `5.753e-12 sqrt(nch) / cox` binned (`b3temp.c` 667), unless `k1` or `k2` is given | none |
| `gamma2` | `gamma2` | `Option<f64>` | V^0.5 | Vth body coefficient. | computed: left out `5.753e-12 sqrt(nsub) / cox` binned (`b3temp.c` 671) | none |
| `vbx` | `vbx` | `Option<f64>` | V | Vth transition body Voltage. | computed: left out `phi - 7.7348e-4 nch xt^2` binned (`b3temp.c` 659), forced negative | none |
| `vbm` | `vbm` | `f64 = -3.0` | V | Maximum body voltage. | default | none |
| `xt` | `xt` | `f64 = 1.55e-7` | m | Doping depth. | default (the given-ness is read only for a warning, `b3temp.c` 644) | none |
| `k1` | `k1` | `Option<f64>` | V^0.5 | Bulk effect coefficient 1. | computed: when `k1` and `k2` are both left out, both follow from `gamma1`, `gamma2`, `vbx`, `vbm` (`b3temp.c` 676-683); when only one is given, the other is 0.53 or -0.0186 (`b3temp.c` 628-640) | none |
| `kt1` | `kt1` | `f64 = -0.11` | V | Temperature coefficient of Vth. | default | none |
| `kt1l` | `kt1l` | `f64 = 0.0` | V m | Temperature coefficient of Vth. | default | none |
| `kt2` | `kt2` | `f64 = 0.022` | — | Body-coefficient of kt1. | default | none |
| `k2` | `k2` | `Option<f64>` | — | Bulk effect coefficient 2. | computed: as `k1` | none |
| `k3` | `k3` | `f64 = 80.0` | — | Narrow width effect coefficient. | default | none |
| `k3b` | `k3b` | `f64 = 0.0` | 1/V | Body effect coefficient of k3. | default | none |
| `w0` | `w0` | `f64 = 2.5e-06` | m | Narrow width effect parameter. | default | none |
| `nlx` | `nlx` | `f64 = 1.74e-07` | m | Lateral non-uniform doping effect. | default | none |
| `dvt0` | `dvt0` | `f64 = 2.2` | — | Short channel effect coeff. 0. | default | none |
| `dvt1` | `dvt1` | `f64 = 0.53` | — | Short channel effect coeff. 1. | default | none |
| `dvt2` | `dvt2` | `f64 = -0.032` | 1/V | Short channel effect coeff. 2. | default | none |
| `dvt0w` | `dvt0w` | `f64 = 0.0` | 1/m | Narrow Width coeff. 0. | default | none |
| `dvt1w` | `dvt1w` | `f64 = 5300000.0` | 1/m | Narrow Width effect coeff. 1. | default | none |
| `dvt2w` | `dvt2w` | `f64 = -0.032` | 1/V | Narrow Width effect coeff. 2. | default | none |
| `drout` | `drout` | `f64 = 0.56` | — | DIBL coefficient of output resistance. | default | none |
| `dsub` | `dsub` | `Option<f64>` | — | DIBL coefficient in the subthreshold region. | computed: left out `drout` (`b3set.c` 157) | none |
| `vth0` | `vth0` | `Option<f64>` | V | Threshold voltage. | computed: left out `type (vfb + phi + k1 sqrt(phi))` binned (`b3temp.c` 701); the setup's ±0.7 is replaced before any read | none |
| `ua` | `ua` | `f64 = 2.25e-09` | m/V | Linear gate dependence of mobility. | default | none |
| `ua1` | `ua1` | `f64 = 4.31e-09` | m/V | Temperature coefficient of ua. | default | none |
| `ub` | `ub` | `f64 = 5.87e-19` | (m/V)^2 | Quadratic gate dependence of mobility. | default | none |
| `ub1` | `ub1` | `f64 = -7.61e-18` | (m/V)^2 | Temperature coefficient of ub. | default | none |
| `uc` | `uc` | `Option<f64>` | m/V^2 (`mobmod` 1, 2), 1/V (`mobmod` 3) | Body-bias dependence of mobility. | computed: left out -0.0465 when `mobmod` is 3, else -0.0465e-9 (`b3set.c` 170) | none |
| `uc1` | `uc1` | `Option<f64>` | m/V^2 (`mobmod` 1, 2), 1/V (`mobmod` 3) | Temperature coefficient of uc. | computed: left out -0.056 when `mobmod` is 3, else -0.056e-9 (`b3set.c` 172) | none |
| `u0` | `u0` | `Option<f64>` | m^2/(V s) (a value above 1 is read in cm^2/(V s)) | Low-field mobility at Tnom. | computed: left out 0.067 for `Nmos`, 0.025 for `Pmos` (`b3set.c` 174) | none |
| `ute` | `ute` | `f64 = -1.5` | — | Temperature coefficient of mobility. | default | none |
| `voff` | `voff` | `f64 = -0.08` | V | Threshold voltage offset. | default | none |
| `tnom` | `tnom` | `f64 = 27.0` | °C | Parameter measurement temperature. | computed (ngspice: the run's nominal temperature, design 3.4 rule 6) | none |
| `cgso` | `cgso` | `Option<f64>` | F/m | Gate-source overlap capacitance per width. | computed: left out `dlc cox - cgsl` when `dlc` is given and positive, else `0.6 xj cox` (`b3set.c` 829) | none |
| `cgdo` | `cgdo` | `Option<f64>` | F/m | Gate-drain overlap capacitance per width. | computed: left out `dlc cox - cgdl` when `dlc` is given and positive, else `0.6 xj cox` (`b3set.c` 821) | none |
| `cgbo` | `cgbo` | `Option<f64>` | F/m | Gate-bulk overlap capacitance per length. | computed: left out `2 dwc cox` (`b3set.c` 838) | none |
| `xpart` | `xpart` | `f64 = 0.0` | — | Channel charge partitioning. | default | none |
| `elm` | `elm` | `f64 = 5.0` | — | Non-quasi-static Elmore Constant Parameter. The library divides `tconst` by `leffCV^3`, as the model defines it (`b3temp.c` 620-621, `b3v32temp.c` 689-690), where ngspice's instance copy divides by a stale `sqrt(1 + nlx/leff)` (deviations BSIM3-3 of `Bsim3`, BSIM3V32-2 of `Bsim3V32`); the closed-form tests `the_bsim3_elmore_constant_is_the_intended_tconst_of_its_sized_elm` and `the_bsim3_v32_relaxation_constant_is_the_intended_tconst` hold the formula. | default | none |
| `delta` | `delta` | `f64 = 0.01` | V | Effective Vds parameter. | default | none |
| `rsh` | `rsh` | `f64 = 0.0` | Ω/□ | Source-drain sheet resistance. | default | none |
| `rdsw` | `rdsw` | `f64 = 0.0` | Ω µm^wr | Source-drain resistance per width. | default | none |
| `prwg` | `prwg` | `f64 = 0.0` | 1/V | Gate-bias effect on parasitic resistance. | default | none |
| `prwb` | `prwb` | `f64 = 0.0` | V^-0.5 | Body-effect on parasitic resistance. | default | none |
| `prt` | `prt` | `f64 = 0.0` | Ω µm^wr | Temperature coefficient of parasitic resistance. | default | none |
| `eta0` | `eta0` | `f64 = 0.08` | — | Subthreshold region DIBL coefficient. | default | none |
| `etab` | `etab` | `f64 = -0.07` | 1/V | Subthreshold region DIBL coefficient. | default | none |
| `pclm` | `pclm` | `f64 = 1.3` | — | Channel length modulation Coefficient. | default | none |
| `pdiblc1` | `pdiblc1` | `f64 = 0.39` | — | Drain-induced barrier lowering coefficient. | default | none |
| `pdiblc2` | `pdiblc2` | `f64 = 0.0086` | — | Drain-induced barrier lowering coefficient. | default | none |
| `pdiblcb` | `pdiblcb` | `f64 = 0.0` | 1/V | Body-effect on drain-induced barrier lowering. | default | none |
| `pscbe1` | `pscbe1` | `f64 = 424000000.0` | V/m | Substrate current body-effect coefficient. | default | none |
| `pscbe2` | `pscbe2` | `f64 = 1e-05` | m/V | Substrate current body-effect coefficient. | default | none |
| `pvag` | `pvag` | `f64 = 0.0` | — | Gate dependence of output resistance parameter. | default | none |
| `js` | `js` | `f64 = 0.0001` | A/m^2 | Source/drain junction reverse saturation current density. | default | none |
| `jsw` | `jsw` | `f64 = 0.0` | A/m | Sidewall junction reverse saturation current density. | default | none |
| `pb` | `pb` | `f64 = 1.0` | V | Source/drain junction built-in potential. | default | none |
| `nj` | `nj` | `f64 = 1.0` | — | Source/drain junction emission coefficient. | default | none |
| `xti` | `xti` | `f64 = 3.0` | — | Junction current temperature exponent. | default | none |
| `mj` | `mj` | `f64 = 0.5` | — | Source/drain bottom junction capacitance grading coefficient. | default | none |
| `pbsw` | `pbsw` | `f64 = 1.0` | V | Source/drain sidewall junction capacitance built in potential. | default | none |
| `mjsw` | `mjsw` | `f64 = 0.33` | — | Source/drain sidewall junction capacitance grading coefficient. | default | none |
| `pbswg` | `pbswg` | `Option<f64>` | V | Source/drain (gate side) sidewall junction capacitance built in potential. | computed: left out `pbsw` (`b3set.c` 859) | none |
| `mjswg` | `mjswg` | `Option<f64>` | — | Source/drain (gate side) sidewall junction capacitance grading coefficient. | computed: left out `mjsw` (`b3set.c` 865) | none |
| `cj` | `cj` | `f64 = 0.0005` | F/m^2 | Source/drain bottom junction capacitance per unit area. | default | none |
| `vfbcv` | `vfbcv` | `f64 = -1.0` | V | Flat Band Voltage parameter for capmod=0 only. | default | none |
| `vfb` | `vfb` | `Option<f64>` | V | Flat Band Voltage. | computed: left out `type vth0 - phi - k1 sqrt(phi)` binned when `vth0` is given, else -1 (`b3temp.c` 693) | none |
| `cjsw` | `cjsw` | `f64 = 5e-10` | F/m | Source/drain sidewall junction capacitance per unit periphery. | default | none |
| `cjswg` | `cjswg` | `Option<f64>` | F/m | Source/drain (gate side) sidewall junction capacitance per unit width. | computed: left out `cjsw` (`b3set.c` 849) | none |
| `tpb` | `tpb` | `f64 = 0.0` | V/K | Temperature coefficient of pb. | default | none |
| `tcj` | `tcj` | `f64 = 0.0` | 1/K | Temperature coefficient of cj. | default | none |
| `tpbsw` | `tpbsw` | `f64 = 0.0` | V/K | Temperature coefficient of pbsw. | default | none |
| `tcjsw` | `tcjsw` | `f64 = 0.0` | 1/K | Temperature coefficient of cjsw. | default | none |
| `tpbswg` | `tpbswg` | `f64 = 0.0` | V/K | Temperature coefficient of pbswg. | default | none |
| `tcjswg` | `tcjswg` | `f64 = 0.0` | 1/K | Temperature coefficient of cjswg. | default | none |
| `acde` | `acde` | `f64 = 1.0` | m/V | Exponential coefficient for finite charge thickness. | default | none |
| `moin` | `moin` | `f64 = 15.0` | V^0.5 | Coefficient for gate-bias dependent surface potential. | default | none |
| `noff` | `noff` | `f64 = 1.0` | — | C-V turn-on/off parameter. | default | none |
| `voffcv` | `voffcv` | `f64 = 0.0` | V | C-V lateral-shift parameter. | default | none |
| `lintnoi` | `lintnoi` | `f64 = 0.0` | m | Lint offset for noise calculation. | default | none |
| `lint` | `lint` | `f64 = 0.0` | m | Length reduction parameter. | default | none |
| `ll` | `ll` | `f64 = 0.0` | m^(1+lln) | Length reduction parameter. | default | none |
| `llc` | `llc` | `Option<f64>` | m^(1+lln) | Length reduction parameter for CV. | computed: left out `ll` (`b3set.c` 768) | none |
| `lln` | `lln` | `f64 = 1.0` | — | Length reduction parameter. | default | none |
| `lw` | `lw` | `f64 = 0.0` | m^(1+lwn) | Length reduction parameter. | default | none |
| `lwc` | `lwc` | `Option<f64>` | m^(1+lwn) | Length reduction parameter for CV. | computed: left out `lw` (`b3set.c` 774) | none |
| `lwn` | `lwn` | `f64 = 1.0` | — | Length reduction parameter. | default | none |
| `lwl` | `lwl` | `f64 = 0.0` | m^(1+lln+lwn) | Length reduction parameter. | default | none |
| `lwlc` | `lwlc` | `Option<f64>` | m^(1+lln+lwn) | Length reduction parameter for CV. | computed: left out `lwl` (`b3set.c` 780) | none |
| `lmin` | `lmin` | `f64 = 0.0` | m | Minimum length for the model. | default | none |
| `lmax` | `lmax` | `f64 = 1.0` | m | Maximum length for the model. | default | none |
| `xl` | `xl` | `f64 = 0.0` | m | Length correction parameter. | default | `leff > 0` (`b3temp.c` 203, fatal) and `lintnoi <= leff / 2` (`b3check.c` 73, fatal) |
| `xw` | `xw` | `f64 = 0.0` | m | Width correction parameter. | default | none |
| `wr` | `wr` | `f64 = 1.0` | — | Width dependence of rds. | default | none |
| `wint` | `wint` | `f64 = 0.0` | m | Width reduction parameter. | default | none |
| `dwg` | `dwg` | `f64 = 0.0` | m/V | Width reduction parameter. | default | none |
| `dwb` | `dwb` | `f64 = 0.0` | m/V^0.5 | Width reduction parameter. | default | none |
| `wl` | `wl` | `f64 = 0.0` | m^(1+wln) | Width reduction parameter. | default | none |
| `wlc` | `wlc` | `Option<f64>` | m^(1+wln) | Width reduction parameter for CV. | computed: left out `wl` (`b3set.c` 790) | none |
| `wln` | `wln` | `f64 = 1.0` | — | Width reduction parameter. | default | none |
| `ww` | `ww` | `f64 = 0.0` | m^(1+wwn) | Width reduction parameter. | default | none |
| `wwc` | `wwc` | `Option<f64>` | m^(1+wwn) | Width reduction parameter for CV. | computed: left out `ww` (`b3set.c` 796) | none |
| `wwn` | `wwn` | `f64 = 1.0` | — | Width reduction parameter. | default | none |
| `wwl` | `wwl` | `f64 = 0.0` | m^(1+wln+wwn) | Width reduction parameter. | default | `weff > 0` (`b3temp.c` 211, fatal) |
| `wwlc` | `wwlc` | `Option<f64>` | m^(1+wln+wwn) | Width reduction parameter for CV. | computed: left out `wwl` (`b3set.c` 802) | none |
| `wmin` | `wmin` | `f64 = 0.0` | m | Minimum width for the model. | default | none |
| `wmax` | `wmax` | `f64 = 1.0` | m | Maximum width for the model. | default | none |
| `b0` | `b0` | `f64 = 0.0` | m | Abulk narrow width parameter. | default | none |
| `b1` | `b1` | `f64 = 0.0` | m | Abulk narrow width parameter. | default | none |
| `cgsl` | `cgsl` | `f64 = 0.0` | F/m | New C-V model parameter. | default | none |
| `cgdl` | `cgdl` | `f64 = 0.0` | F/m | New C-V model parameter. | default | none |
| `ckappa` | `ckappa` | `f64 = 0.6` | V | New C-V model parameter. | default | none |
| `cf` | `cf` | `Option<f64>` | F/m | Fringe capacitance parameter. | computed: left out `2 EPSOX / PI log(1 + 0.4e-6 / tox)` (`b3set.c` 818) | none |
| `clc` | `clc` | `f64 = 1e-07` | m | Vdsat parameter for C-V model. | default | none |
| `cle` | `cle` | `f64 = 0.6` | — | Vdsat parameter for C-V model. | default | none |
| `dwc` | `dwc` | `Option<f64>` | m | Delta W for C-V model. | computed: left out `wint` (`b3set.c` 808) | `weffCV > 0` (`b3temp.c` 227, fatal) |
| `dlc` | `dlc` | `Option<f64>` | m | Delta L for C-V model. | computed: left out `lint` (`b3set.c` 810); its given-ness also selects the default of `cgso` and `cgdo` | `leffCV > 0` (`b3temp.c` 219, fatal) |
| `hdif` | `hdif` | `f64 = 0.0` | m | ACM Parameter: Distance Gate - contact. | default | none |
| `ldif` | `ldif` | `f64 = 0.0` | m | ACM Parameter: Length of LDD Gate-Source/Drain. | default | none |
| `ld` | `ld` | `f64 = 0.0` | m | ACM Parameter: Length of LDD under Gate. | default | none |
| `rd` | `rd` | `f64 = 0.0` | Ω m | ACM Parameter: Resistance of LDD drain side. | default | none |
| `rs` | `rs` | `f64 = 0.0` | Ω m | ACM Parameter: Resistance of LDD source side. | default | none |
| `rdc` | `rdc` | `f64 = 0.0` | Ω | ACM Parameter: Resistance contact drain side. | default | none |
| `rsc` | `rsc` | `f64 = 0.0` | Ω | ACM Parameter: Resistance contact source side. | default | none |
| `wmlt` | `wmlt` | `f64 = 1.0` | — | ACM Parameter: Width shrink factor. | default | none |
| `alpha0` | `alpha0` | `f64 = 0.0` | m/V | Substrate current model parameter. | default | none |
| `alpha1` | `alpha1` | `f64 = 0.0` | 1/V | Substrate current model parameter. | default | none |
| `beta0` | `beta0` | `f64 = 30.0` | V | Substrate current model parameter. | default | none |
| `ijth` | `ijth` | `f64 = 0.1` | A | Diode limiting current. | default | `ijth >= 0.0` (`b3check.c` 200, fatal) |
| `lcdsc` | `lcdsc` | `f64 = 0.0` | (F/m^2) µm | Length dependence of cdsc: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `cdsc` (`b3temp.c` 252-588). | default | none |
| `lcdscb` | `lcdscb` | `f64 = 0.0` | (F/(V m^2)) µm | Length dependence of cdscb: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `cdscb` (`b3temp.c` 252-588). | default | none |
| `lcdscd` | `lcdscd` | `f64 = 0.0` | (F/(V m^2)) µm | Length dependence of cdscd: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `cdscd` (`b3temp.c` 252-588). | default | none |
| `lcit` | `lcit` | `f64 = 0.0` | (F/m^2) µm | Length dependence of cit: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `cit` (`b3temp.c` 252-588). | default | none |
| `lnfactor` | `lnfactor` | `f64 = 0.0` | µm | Length dependence of nfactor: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `nfactor` (`b3temp.c` 252-588). | default | none |
| `lxj` | `lxj` | `f64 = 0.0` | (m) µm | Length dependence of xj: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `xj` (`b3temp.c` 252-588). | default | none |
| `lvsat` | `lvsat` | `f64 = 0.0` | (m/s) µm | Length dependence of vsat: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `vsat` (`b3temp.c` 252-588). | default | none |
| `lat` | `lat` | `f64 = 0.0` | (m/s) µm | Length dependence of at: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `at` (`b3temp.c` 252-588). | default | none |
| `la0` | `la0` | `f64 = 0.0` | µm | Length dependence of a0: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `a0` (`b3temp.c` 252-588). | default | none |
| `lags` | `lags` | `f64 = 0.0` | (1/V) µm | Length dependence of ags: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `ags` (`b3temp.c` 252-588). | default | none |
| `la1` | `la1` | `f64 = 0.0` | (1/V) µm | Length dependence of a1: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `a1` (`b3temp.c` 252-588). | default | none |
| `la2` | `la2` | `f64 = 0.0` | µm | Length dependence of a2: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `a2` (`b3temp.c` 252-588). | default | none |
| `lketa` | `lketa` | `f64 = 0.0` | (1/V) µm | Length dependence of keta: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `keta` (`b3temp.c` 252-588). | default | none |
| `lnsub` | `lnsub` | `f64 = 0.0` | (cm^-3) µm | Length dependence of nsub: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `nsub` (`b3temp.c` 252-588). | default | none |
| `lnch` | `lnch` | `f64 = 0.0` | (cm^-3) µm | Length dependence of nch: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `nch` (`b3temp.c` 252-588). A value above 1e20 is read in m^-3 and multiplied by 1e-6 before the binning (`b3mpar.c`). | default | none |
| `lngate` | `lngate` | `f64 = 0.0` | (cm^-3) µm | Length dependence of ngate: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `ngate` (`b3temp.c` 252-588). A value above 1e23 is read in m^-3 and multiplied by 1e-6 before the binning (`b3mpar.c`). | default | none |
| `lgamma1` | `lgamma1` | `f64 = 0.0` | (V^0.5) µm | Length dependence of gamma1: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `gamma1` (`b3temp.c` 252-588). | default (ngspice zero-allocates the model and the setup sets no value; the binning reads 0) | none |
| `lgamma2` | `lgamma2` | `f64 = 0.0` | (V^0.5) µm | Length dependence of gamma2: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `gamma2` (`b3temp.c` 252-588). | default (ngspice zero-allocates the model and the setup sets no value; the binning reads 0) | none |
| `lvbx` | `lvbx` | `f64 = 0.0` | (V) µm | Length dependence of vbx: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `vbx` (`b3temp.c` 252-588). | default (ngspice zero-allocates the model and the setup sets no value; the binning reads 0) | none |
| `lvbm` | `lvbm` | `f64 = 0.0` | (V) µm | Length dependence of vbm: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `vbm` (`b3temp.c` 252-588). | default | none |
| `lxt` | `lxt` | `f64 = 0.0` | (m) µm | Length dependence of xt: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `xt` (`b3temp.c` 252-588). | default | none |
| `lk1` | `lk1` | `f64 = 0.0` | (V^0.5) µm | Length dependence of k1: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `k1` (`b3temp.c` 252-588). | default (ngspice zero-allocates the model and the setup sets no value; the binning reads 0) | none |
| `lkt1` | `lkt1` | `f64 = 0.0` | (V) µm | Length dependence of kt1: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `kt1` (`b3temp.c` 252-588). | default | none |
| `lkt1l` | `lkt1l` | `f64 = 0.0` | (V m) µm | Length dependence of kt1l: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `kt1l` (`b3temp.c` 252-588). | default | none |
| `lkt2` | `lkt2` | `f64 = 0.0` | µm | Length dependence of kt2: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `kt2` (`b3temp.c` 252-588). | default | none |
| `lk2` | `lk2` | `f64 = 0.0` | µm | Length dependence of k2: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `k2` (`b3temp.c` 252-588). | default (ngspice zero-allocates the model and the setup sets no value; the binning reads 0) | none |
| `lk3` | `lk3` | `f64 = 0.0` | µm | Length dependence of k3: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `k3` (`b3temp.c` 252-588). | default | none |
| `lk3b` | `lk3b` | `f64 = 0.0` | (1/V) µm | Length dependence of k3b: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `k3b` (`b3temp.c` 252-588). | default | none |
| `lw0` | `lw0` | `f64 = 0.0` | (m) µm | Length dependence of w0: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `w0` (`b3temp.c` 252-588). | default | none |
| `lnlx` | `lnlx` | `f64 = 0.0` | (m) µm | Length dependence of nlx: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `nlx` (`b3temp.c` 252-588). | default | none |
| `ldvt0` | `ldvt0` | `f64 = 0.0` | µm | Length dependence of dvt0: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `dvt0` (`b3temp.c` 252-588). | default | none |
| `ldvt1` | `ldvt1` | `f64 = 0.0` | µm | Length dependence of dvt1: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `dvt1` (`b3temp.c` 252-588). | default | none |
| `ldvt2` | `ldvt2` | `f64 = 0.0` | (1/V) µm | Length dependence of dvt2: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `dvt2` (`b3temp.c` 252-588). | default | none |
| `ldvt0w` | `ldvt0w` | `f64 = 0.0` | (1/m) µm | Length dependence of dvt0w: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `dvt0w` (`b3temp.c` 252-588). | default | none |
| `ldvt1w` | `ldvt1w` | `f64 = 0.0` | (1/m) µm | Length dependence of dvt1w: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `dvt1w` (`b3temp.c` 252-588). | default | none |
| `ldvt2w` | `ldvt2w` | `f64 = 0.0` | (1/V) µm | Length dependence of dvt2w: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `dvt2w` (`b3temp.c` 252-588). | default | none |
| `ldrout` | `ldrout` | `f64 = 0.0` | µm | Length dependence of drout: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `drout` (`b3temp.c` 252-588). | default | none |
| `ldsub` | `ldsub` | `f64 = 0.0` | µm | Length dependence of dsub: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `dsub` (`b3temp.c` 252-588). | default | none |
| `lvth0` | `lvth0` | `f64 = 0.0` | (V) µm | Length dependence of vth0: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `vth0` (`b3temp.c` 252-588). | default | none |
| `lua` | `lua` | `f64 = 0.0` | (m/V) µm | Length dependence of ua: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `ua` (`b3temp.c` 252-588). | default | none |
| `lua1` | `lua1` | `f64 = 0.0` | (m/V) µm | Length dependence of ua1: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `ua1` (`b3temp.c` 252-588). | default | none |
| `lub` | `lub` | `f64 = 0.0` | ((m/V)^2) µm | Length dependence of ub: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `ub` (`b3temp.c` 252-588). | default | none |
| `lub1` | `lub1` | `f64 = 0.0` | ((m/V)^2) µm | Length dependence of ub1: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `ub1` (`b3temp.c` 252-588). | default | none |
| `luc` | `luc` | `f64 = 0.0` | (m/V^2 (`mobmod` 1, 2), 1/V (`mobmod` 3)) µm | Length dependence of uc: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `uc` (`b3temp.c` 252-588). | default | none |
| `luc1` | `luc1` | `f64 = 0.0` | (m/V^2 (`mobmod` 1, 2), 1/V (`mobmod` 3)) µm | Length dependence of uc1: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `uc1` (`b3temp.c` 252-588). | default | none |
| `lu0` | `lu0` | `f64 = 0.0` | (m^2/(V s) (a value above 1 is read in cm^2/(V s))) µm | Length dependence of u0: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `u0` (`b3temp.c` 252-588). | default | none |
| `lute` | `lute` | `f64 = 0.0` | µm | Length dependence of ute: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `ute` (`b3temp.c` 252-588). | default | none |
| `lvoff` | `lvoff` | `f64 = 0.0` | (V) µm | Length dependence of voff: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `voff` (`b3temp.c` 252-588). | default | none |
| `lelm` | `lelm` | `f64 = 0.0` | µm | Length dependence of elm: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `elm` (`b3temp.c` 252-588). The library divides `tconst` by `leffCV^3`, as the model defines it (`b3temp.c` 620-621, `b3v32temp.c` 689-690), where ngspice's instance copy divides by a stale `sqrt(1 + nlx/leff)` (deviations BSIM3-3 of `Bsim3`, BSIM3V32-2 of `Bsim3V32`); the closed-form tests `the_bsim3_elmore_constant_is_the_intended_tconst_of_its_sized_elm` and `the_bsim3_v32_relaxation_constant_is_the_intended_tconst` hold the formula. | default | none |
| `ldelta` | `ldelta` | `f64 = 0.0` | (V) µm | Length dependence of delta: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `delta` (`b3temp.c` 252-588). | default | none |
| `lrdsw` | `lrdsw` | `f64 = 0.0` | (Ω µm^wr) µm | Length dependence of rdsw: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `rdsw` (`b3temp.c` 252-588). | default | none |
| `lprwg` | `lprwg` | `f64 = 0.0` | (1/V) µm | Length dependence of prwg: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `prwg` (`b3temp.c` 252-588). | default | none |
| `lprwb` | `lprwb` | `f64 = 0.0` | (V^-0.5) µm | Length dependence of prwb: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `prwb` (`b3temp.c` 252-588). | default | none |
| `lprt` | `lprt` | `f64 = 0.0` | (Ω µm^wr) µm | Length dependence of prt: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `prt` (`b3temp.c` 252-588). | default | none |
| `leta0` | `leta0` | `f64 = 0.0` | µm | Length dependence of eta0: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `eta0` (`b3temp.c` 252-588). | default | none |
| `letab` | `letab` | `f64 = -0.0` | (1/V) µm | Length dependence of etab: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `etab` (`b3temp.c` 252-588). | default | none |
| `lpclm` | `lpclm` | `f64 = 0.0` | µm | Length dependence of pclm: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `pclm` (`b3temp.c` 252-588). | default | none |
| `lpdiblc1` | `lpdiblc1` | `f64 = 0.0` | µm | Length dependence of pdiblc1: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `pdiblc1` (`b3temp.c` 252-588). | default | none |
| `lpdiblc2` | `lpdiblc2` | `f64 = 0.0` | µm | Length dependence of pdiblc2: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `pdiblc2` (`b3temp.c` 252-588). | default | none |
| `lpdiblcb` | `lpdiblcb` | `f64 = 0.0` | (1/V) µm | Length dependence of pdiblcb: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `pdiblcb` (`b3temp.c` 252-588). | default | none |
| `lpscbe1` | `lpscbe1` | `f64 = 0.0` | (V/m) µm | Length dependence of pscbe1: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `pscbe1` (`b3temp.c` 252-588). | default | none |
| `lpscbe2` | `lpscbe2` | `f64 = 0.0` | (m/V) µm | Length dependence of pscbe2: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `pscbe2` (`b3temp.c` 252-588). | default | none |
| `lpvag` | `lpvag` | `f64 = 0.0` | µm | Length dependence of pvag: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `pvag` (`b3temp.c` 252-588). | default | none |
| `lwr` | `lwr` | `f64 = 0.0` | µm | Length dependence of wr: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `wr` (`b3temp.c` 252-588). | default | none |
| `ldwg` | `ldwg` | `f64 = 0.0` | (m/V) µm | Length dependence of dwg: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `dwg` (`b3temp.c` 252-588). | default | none |
| `ldwb` | `ldwb` | `f64 = 0.0` | (m/V^0.5) µm | Length dependence of dwb: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `dwb` (`b3temp.c` 252-588). | default | none |
| `lb0` | `lb0` | `f64 = 0.0` | (m) µm | Length dependence of b0: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `b0` (`b3temp.c` 252-588). | default | none |
| `lb1` | `lb1` | `f64 = 0.0` | (m) µm | Length dependence of b1: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `b1` (`b3temp.c` 252-588). | default | none |
| `lcgsl` | `lcgsl` | `f64 = 0.0` | (F/m) µm | Length dependence of cgsl: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `cgsl` (`b3temp.c` 252-588). | default | none |
| `lcgdl` | `lcgdl` | `f64 = 0.0` | (F/m) µm | Length dependence of cgdl: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `cgdl` (`b3temp.c` 252-588). | default | none |
| `lckappa` | `lckappa` | `f64 = 0.0` | (V) µm | Length dependence of ckappa: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `ckappa` (`b3temp.c` 252-588). | default | none |
| `lcf` | `lcf` | `f64 = 0.0` | (F/m) µm | Length dependence of cf: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `cf` (`b3temp.c` 252-588). | default | none |
| `lclc` | `lclc` | `f64 = 0.0` | (m) µm | Length dependence of clc: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `clc` (`b3temp.c` 252-588). | default | none |
| `lcle` | `lcle` | `f64 = 0.0` | µm | Length dependence of cle: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `cle` (`b3temp.c` 252-588). | default | none |
| `lalpha0` | `lalpha0` | `f64 = 0.0` | (m/V) µm | Length dependence of alpha0: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `alpha0` (`b3temp.c` 252-588). | default | none |
| `lalpha1` | `lalpha1` | `f64 = 0.0` | (1/V) µm | Length dependence of alpha1: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `alpha1` (`b3temp.c` 252-588). | default | none |
| `lbeta0` | `lbeta0` | `f64 = 0.0` | (V) µm | Length dependence of beta0: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `beta0` (`b3temp.c` 252-588). | default | none |
| `lvfbcv` | `lvfbcv` | `f64 = 0.0` | (V) µm | Length dependence of vfbcv: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `vfbcv` (`b3temp.c` 252-588). | default | none |
| `lvfb` | `lvfb` | `f64 = 0.0` | (V) µm | Length dependence of vfb: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `vfb` (`b3temp.c` 252-588). | default | none |
| `lacde` | `lacde` | `f64 = 0.0` | (m/V) µm | Length dependence of acde: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `acde` (`b3temp.c` 252-588). | default | none |
| `lmoin` | `lmoin` | `f64 = 0.0` | (V^0.5) µm | Length dependence of moin: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `moin` (`b3temp.c` 252-588). | default | none |
| `lnoff` | `lnoff` | `f64 = 0.0` | µm | Length dependence of noff: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `noff` (`b3temp.c` 252-588). | default | none |
| `lvoffcv` | `lvoffcv` | `f64 = 0.0` | (V) µm | Length dependence of voffcv: adds this over `leff` (in µm when `binunit` is 1, in m when 0) to `voffcv` (`b3temp.c` 252-588). | default | none |
| `wcdsc` | `wcdsc` | `f64 = 0.0` | (F/m^2) µm | Width dependence of cdsc: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `cdsc` (`b3temp.c` 252-588). | default | none |
| `wcdscb` | `wcdscb` | `f64 = 0.0` | (F/(V m^2)) µm | Width dependence of cdscb: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `cdscb` (`b3temp.c` 252-588). | default | none |
| `wcdscd` | `wcdscd` | `f64 = 0.0` | (F/(V m^2)) µm | Width dependence of cdscd: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `cdscd` (`b3temp.c` 252-588). | default | none |
| `wcit` | `wcit` | `f64 = 0.0` | (F/m^2) µm | Width dependence of cit: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `cit` (`b3temp.c` 252-588). | default | none |
| `wnfactor` | `wnfactor` | `f64 = 0.0` | µm | Width dependence of nfactor: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `nfactor` (`b3temp.c` 252-588). | default | none |
| `wxj` | `wxj` | `f64 = 0.0` | (m) µm | Width dependence of xj: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `xj` (`b3temp.c` 252-588). | default | none |
| `wvsat` | `wvsat` | `f64 = 0.0` | (m/s) µm | Width dependence of vsat: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `vsat` (`b3temp.c` 252-588). | default | none |
| `wat` | `wat` | `f64 = 0.0` | (m/s) µm | Width dependence of at: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `at` (`b3temp.c` 252-588). | default | none |
| `wa0` | `wa0` | `f64 = 0.0` | µm | Width dependence of a0: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `a0` (`b3temp.c` 252-588). | default | none |
| `wags` | `wags` | `f64 = 0.0` | (1/V) µm | Width dependence of ags: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `ags` (`b3temp.c` 252-588). | default | none |
| `wa1` | `wa1` | `f64 = 0.0` | (1/V) µm | Width dependence of a1: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `a1` (`b3temp.c` 252-588). | default | none |
| `wa2` | `wa2` | `f64 = 0.0` | µm | Width dependence of a2: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `a2` (`b3temp.c` 252-588). | default | none |
| `wketa` | `wketa` | `f64 = 0.0` | (1/V) µm | Width dependence of keta: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `keta` (`b3temp.c` 252-588). | default | none |
| `wnsub` | `wnsub` | `f64 = 0.0` | (cm^-3) µm | Width dependence of nsub: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `nsub` (`b3temp.c` 252-588). | default | none |
| `wnch` | `wnch` | `f64 = 0.0` | (cm^-3) µm | Width dependence of nch: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `nch` (`b3temp.c` 252-588). A value above 1e20 is read in m^-3 and multiplied by 1e-6 before the binning (`b3mpar.c`). | default | none |
| `wngate` | `wngate` | `f64 = 0.0` | (cm^-3) µm | Width dependence of ngate: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `ngate` (`b3temp.c` 252-588). A value above 1e23 is read in m^-3 and multiplied by 1e-6 before the binning (`b3mpar.c`). | default | none |
| `wgamma1` | `wgamma1` | `f64 = 0.0` | (V^0.5) µm | Width dependence of gamma1: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `gamma1` (`b3temp.c` 252-588). | default (ngspice zero-allocates the model and the setup sets no value; the binning reads 0) | none |
| `wgamma2` | `wgamma2` | `f64 = 0.0` | (V^0.5) µm | Width dependence of gamma2: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `gamma2` (`b3temp.c` 252-588). | default (ngspice zero-allocates the model and the setup sets no value; the binning reads 0) | none |
| `wvbx` | `wvbx` | `f64 = 0.0` | (V) µm | Width dependence of vbx: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `vbx` (`b3temp.c` 252-588). | default (ngspice zero-allocates the model and the setup sets no value; the binning reads 0) | none |
| `wvbm` | `wvbm` | `f64 = 0.0` | (V) µm | Width dependence of vbm: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `vbm` (`b3temp.c` 252-588). | default | none |
| `wxt` | `wxt` | `f64 = 0.0` | (m) µm | Width dependence of xt: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `xt` (`b3temp.c` 252-588). | default | none |
| `wk1` | `wk1` | `f64 = 0.0` | (V^0.5) µm | Width dependence of k1: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `k1` (`b3temp.c` 252-588). | default (ngspice zero-allocates the model and the setup sets no value; the binning reads 0) | none |
| `wkt1` | `wkt1` | `f64 = 0.0` | (V) µm | Width dependence of kt1: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `kt1` (`b3temp.c` 252-588). | default | none |
| `wkt1l` | `wkt1l` | `f64 = 0.0` | (V m) µm | Width dependence of kt1l: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `kt1l` (`b3temp.c` 252-588). | default | none |
| `wkt2` | `wkt2` | `f64 = 0.0` | µm | Width dependence of kt2: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `kt2` (`b3temp.c` 252-588). | default | none |
| `wk2` | `wk2` | `f64 = 0.0` | µm | Width dependence of k2: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `k2` (`b3temp.c` 252-588). | default (ngspice zero-allocates the model and the setup sets no value; the binning reads 0) | none |
| `wk3` | `wk3` | `f64 = 0.0` | µm | Width dependence of k3: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `k3` (`b3temp.c` 252-588). | default | none |
| `wk3b` | `wk3b` | `f64 = 0.0` | (1/V) µm | Width dependence of k3b: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `k3b` (`b3temp.c` 252-588). | default | none |
| `ww0` | `ww0` | `f64 = 0.0` | (m) µm | Width dependence of w0: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `w0` (`b3temp.c` 252-588). | default | none |
| `wnlx` | `wnlx` | `f64 = 0.0` | (m) µm | Width dependence of nlx: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `nlx` (`b3temp.c` 252-588). | default | none |
| `wdvt0` | `wdvt0` | `f64 = 0.0` | µm | Width dependence of dvt0: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `dvt0` (`b3temp.c` 252-588). | default | none |
| `wdvt1` | `wdvt1` | `f64 = 0.0` | µm | Width dependence of dvt1: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `dvt1` (`b3temp.c` 252-588). | default | none |
| `wdvt2` | `wdvt2` | `f64 = 0.0` | (1/V) µm | Width dependence of dvt2: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `dvt2` (`b3temp.c` 252-588). | default | none |
| `wdvt0w` | `wdvt0w` | `f64 = 0.0` | (1/m) µm | Width dependence of dvt0w: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `dvt0w` (`b3temp.c` 252-588). | default | none |
| `wdvt1w` | `wdvt1w` | `f64 = 0.0` | (1/m) µm | Width dependence of dvt1w: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `dvt1w` (`b3temp.c` 252-588). | default | none |
| `wdvt2w` | `wdvt2w` | `f64 = 0.0` | (1/V) µm | Width dependence of dvt2w: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `dvt2w` (`b3temp.c` 252-588). | default | none |
| `wdrout` | `wdrout` | `f64 = 0.0` | µm | Width dependence of drout: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `drout` (`b3temp.c` 252-588). | default | none |
| `wdsub` | `wdsub` | `f64 = 0.0` | µm | Width dependence of dsub: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `dsub` (`b3temp.c` 252-588). | default | none |
| `wvth0` | `wvth0` | `f64 = 0.0` | (V) µm | Width dependence of vth0: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `vth0` (`b3temp.c` 252-588). | default | none |
| `wua` | `wua` | `f64 = 0.0` | (m/V) µm | Width dependence of ua: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `ua` (`b3temp.c` 252-588). | default | none |
| `wua1` | `wua1` | `f64 = 0.0` | (m/V) µm | Width dependence of ua1: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `ua1` (`b3temp.c` 252-588). | default | none |
| `wub` | `wub` | `f64 = 0.0` | ((m/V)^2) µm | Width dependence of ub: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `ub` (`b3temp.c` 252-588). | default | none |
| `wub1` | `wub1` | `f64 = 0.0` | ((m/V)^2) µm | Width dependence of ub1: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `ub1` (`b3temp.c` 252-588). | default | none |
| `wuc` | `wuc` | `f64 = 0.0` | (m/V^2 (`mobmod` 1, 2), 1/V (`mobmod` 3)) µm | Width dependence of uc: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `uc` (`b3temp.c` 252-588). | default | none |
| `wuc1` | `wuc1` | `f64 = 0.0` | (m/V^2 (`mobmod` 1, 2), 1/V (`mobmod` 3)) µm | Width dependence of uc1: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `uc1` (`b3temp.c` 252-588). | default | none |
| `wu0` | `wu0` | `f64 = 0.0` | (m^2/(V s) (a value above 1 is read in cm^2/(V s))) µm | Width dependence of u0: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `u0` (`b3temp.c` 252-588). | default | none |
| `wute` | `wute` | `f64 = 0.0` | µm | Width dependence of ute: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `ute` (`b3temp.c` 252-588). | default | none |
| `wvoff` | `wvoff` | `f64 = 0.0` | (V) µm | Width dependence of voff: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `voff` (`b3temp.c` 252-588). | default | none |
| `welm` | `welm` | `f64 = 0.0` | µm | Width dependence of elm: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `elm` (`b3temp.c` 252-588). The library divides `tconst` by `leffCV^3`, as the model defines it (`b3temp.c` 620-621, `b3v32temp.c` 689-690), where ngspice's instance copy divides by a stale `sqrt(1 + nlx/leff)` (deviations BSIM3-3 of `Bsim3`, BSIM3V32-2 of `Bsim3V32`); the closed-form tests `the_bsim3_elmore_constant_is_the_intended_tconst_of_its_sized_elm` and `the_bsim3_v32_relaxation_constant_is_the_intended_tconst` hold the formula. | default | none |
| `wdelta` | `wdelta` | `f64 = 0.0` | (V) µm | Width dependence of delta: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `delta` (`b3temp.c` 252-588). | default | none |
| `wrdsw` | `wrdsw` | `f64 = 0.0` | (Ω µm^wr) µm | Width dependence of rdsw: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `rdsw` (`b3temp.c` 252-588). | default | none |
| `wprwg` | `wprwg` | `f64 = 0.0` | (1/V) µm | Width dependence of prwg: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `prwg` (`b3temp.c` 252-588). | default | none |
| `wprwb` | `wprwb` | `f64 = 0.0` | (V^-0.5) µm | Width dependence of prwb: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `prwb` (`b3temp.c` 252-588). | default | none |
| `wprt` | `wprt` | `f64 = 0.0` | (Ω µm^wr) µm | Width dependence of prt: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `prt` (`b3temp.c` 252-588). | default | none |
| `weta0` | `weta0` | `f64 = 0.0` | µm | Width dependence of eta0: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `eta0` (`b3temp.c` 252-588). | default | none |
| `wetab` | `wetab` | `f64 = 0.0` | (1/V) µm | Width dependence of etab: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `etab` (`b3temp.c` 252-588). | default | none |
| `wpclm` | `wpclm` | `f64 = 0.0` | µm | Width dependence of pclm: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `pclm` (`b3temp.c` 252-588). | default | none |
| `wpdiblc1` | `wpdiblc1` | `f64 = 0.0` | µm | Width dependence of pdiblc1: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `pdiblc1` (`b3temp.c` 252-588). | default | none |
| `wpdiblc2` | `wpdiblc2` | `f64 = 0.0` | µm | Width dependence of pdiblc2: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `pdiblc2` (`b3temp.c` 252-588). | default | none |
| `wpdiblcb` | `wpdiblcb` | `f64 = 0.0` | (1/V) µm | Width dependence of pdiblcb: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `pdiblcb` (`b3temp.c` 252-588). | default | none |
| `wpscbe1` | `wpscbe1` | `f64 = 0.0` | (V/m) µm | Width dependence of pscbe1: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `pscbe1` (`b3temp.c` 252-588). | default | none |
| `wpscbe2` | `wpscbe2` | `f64 = 0.0` | (m/V) µm | Width dependence of pscbe2: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `pscbe2` (`b3temp.c` 252-588). | default | none |
| `wpvag` | `wpvag` | `f64 = 0.0` | µm | Width dependence of pvag: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `pvag` (`b3temp.c` 252-588). | default | none |
| `wwr` | `wwr` | `f64 = 0.0` | µm | Width dependence of wr: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `wr` (`b3temp.c` 252-588). | default | none |
| `wdwg` | `wdwg` | `f64 = 0.0` | (m/V) µm | Width dependence of dwg: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `dwg` (`b3temp.c` 252-588). | default | none |
| `wdwb` | `wdwb` | `f64 = 0.0` | (m/V^0.5) µm | Width dependence of dwb: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `dwb` (`b3temp.c` 252-588). | default | none |
| `wb0` | `wb0` | `f64 = 0.0` | (m) µm | Width dependence of b0: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `b0` (`b3temp.c` 252-588). | default | none |
| `wb1` | `wb1` | `f64 = 0.0` | (m) µm | Width dependence of b1: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `b1` (`b3temp.c` 252-588). | default | none |
| `wcgsl` | `wcgsl` | `f64 = 0.0` | (F/m) µm | Width dependence of cgsl: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `cgsl` (`b3temp.c` 252-588). | default | none |
| `wcgdl` | `wcgdl` | `f64 = 0.0` | (F/m) µm | Width dependence of cgdl: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `cgdl` (`b3temp.c` 252-588). | default | none |
| `wckappa` | `wckappa` | `f64 = 0.0` | (V) µm | Width dependence of ckappa: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `ckappa` (`b3temp.c` 252-588). | default | none |
| `wcf` | `wcf` | `f64 = 0.0` | (F/m) µm | Width dependence of cf: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `cf` (`b3temp.c` 252-588). | default | none |
| `wclc` | `wclc` | `f64 = 0.0` | (m) µm | Width dependence of clc: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `clc` (`b3temp.c` 252-588). | default | none |
| `wcle` | `wcle` | `f64 = 0.0` | µm | Width dependence of cle: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `cle` (`b3temp.c` 252-588). | default | none |
| `walpha0` | `walpha0` | `f64 = 0.0` | (m/V) µm | Width dependence of alpha0: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `alpha0` (`b3temp.c` 252-588). | default | none |
| `walpha1` | `walpha1` | `f64 = 0.0` | (1/V) µm | Width dependence of alpha1: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `alpha1` (`b3temp.c` 252-588). | default | none |
| `wbeta0` | `wbeta0` | `f64 = 0.0` | (V) µm | Width dependence of beta0: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `beta0` (`b3temp.c` 252-588). | default | none |
| `wvfbcv` | `wvfbcv` | `f64 = 0.0` | (V) µm | Width dependence of vfbcv: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `vfbcv` (`b3temp.c` 252-588). | default | none |
| `wvfb` | `wvfb` | `f64 = 0.0` | (V) µm | Width dependence of vfb: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `vfb` (`b3temp.c` 252-588). | default | none |
| `wacde` | `wacde` | `f64 = 0.0` | (m/V) µm | Width dependence of acde: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `acde` (`b3temp.c` 252-588). | default | none |
| `wmoin` | `wmoin` | `f64 = 0.0` | (V^0.5) µm | Width dependence of moin: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `moin` (`b3temp.c` 252-588). | default | none |
| `wnoff` | `wnoff` | `f64 = 0.0` | µm | Width dependence of noff: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `noff` (`b3temp.c` 252-588). | default | none |
| `wvoffcv` | `wvoffcv` | `f64 = 0.0` | (V) µm | Width dependence of voffcv: adds this over `weff` (in µm when `binunit` is 1, in m when 0) to `voffcv` (`b3temp.c` 252-588). | default | none |
| `pcdsc` | `pcdsc` | `f64 = 0.0` | (F/m^2) µm^2 | Cross-term dependence of cdsc: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `cdsc` (`b3temp.c` 252-588). | default | none |
| `pcdscb` | `pcdscb` | `f64 = 0.0` | (F/(V m^2)) µm^2 | Cross-term dependence of cdscb: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `cdscb` (`b3temp.c` 252-588). | default | none |
| `pcdscd` | `pcdscd` | `f64 = 0.0` | (F/(V m^2)) µm^2 | Cross-term dependence of cdscd: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `cdscd` (`b3temp.c` 252-588). | default | none |
| `pcit` | `pcit` | `f64 = 0.0` | (F/m^2) µm^2 | Cross-term dependence of cit: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `cit` (`b3temp.c` 252-588). | default | none |
| `pnfactor` | `pnfactor` | `f64 = 0.0` | µm^2 | Cross-term dependence of nfactor: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `nfactor` (`b3temp.c` 252-588). | default | none |
| `pxj` | `pxj` | `f64 = 0.0` | (m) µm^2 | Cross-term dependence of xj: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `xj` (`b3temp.c` 252-588). | default | binned `xj > 0` (`b3check.c` 99, fatal) |
| `pvsat` | `pvsat` | `f64 = 0.0` | (m/s) µm^2 | Cross-term dependence of vsat: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `vsat` (`b3temp.c` 252-588). | default | none |
| `pat` | `pat` | `f64 = 0.0` | (m/s) µm^2 | Cross-term dependence of at: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `at` (`b3temp.c` 252-588). | default | none: `vsattemp > 0` (`b3check.c` 142, fatal) reads the run's temperature, so it is a `fatal` of `on settle()` (decision 10) |
| `pa0` | `pa0` | `f64 = 0.0` | µm^2 | Cross-term dependence of a0: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `a0` (`b3temp.c` 252-588). | default | none |
| `pags` | `pags` | `f64 = 0.0` | (1/V) µm^2 | Cross-term dependence of ags: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `ags` (`b3temp.c` 252-588). | default | none |
| `pa1` | `pa1` | `f64 = 0.0` | (1/V) µm^2 | Cross-term dependence of a1: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `a1` (`b3temp.c` 252-588). | default | none |
| `pa2` | `pa2` | `f64 = 0.0` | µm^2 | Cross-term dependence of a2: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `a2` (`b3temp.c` 252-588). | default | none |
| `pketa` | `pketa` | `f64 = 0.0` | (1/V) µm^2 | Cross-term dependence of keta: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `keta` (`b3temp.c` 252-588). | default | none |
| `pnsub` | `pnsub` | `f64 = 0.0` | (cm^-3) µm^2 | Cross-term dependence of nsub: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `nsub` (`b3temp.c` 252-588). | default | binned `nsub > 0` (`b3check.c` 84, fatal) |
| `pnch` | `pnch` | `f64 = 0.0` | (cm^-3) µm^2 | Cross-term dependence of nch: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `nch` (`b3temp.c` 252-588). A value above 1e20 is read in m^-3 and multiplied by 1e-6 before the binning (`b3mpar.c`). | default | binned `nch > 0` (`b3check.c` 79, fatal) |
| `pngate` | `pngate` | `f64 = 0.0` | (cm^-3) µm^2 | Cross-term dependence of ngate: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `ngate` (`b3temp.c` 252-588). A value above 1e23 is read in m^-3 and multiplied by 1e-6 before the binning (`b3mpar.c`). | default | binned `ngate` in `[0, 1e25]` (`b3check.c` 89, 94, fatal) |
| `pgamma1` | `pgamma1` | `f64 = 0.0` | (V^0.5) µm^2 | Cross-term dependence of gamma1: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `gamma1` (`b3temp.c` 252-588). | default (ngspice zero-allocates the model and the setup sets no value; the binning reads 0) | none |
| `pgamma2` | `pgamma2` | `f64 = 0.0` | (V^0.5) µm^2 | Cross-term dependence of gamma2: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `gamma2` (`b3temp.c` 252-588). | default (ngspice zero-allocates the model and the setup sets no value; the binning reads 0) | none |
| `pvbx` | `pvbx` | `f64 = 0.0` | (V) µm^2 | Cross-term dependence of vbx: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `vbx` (`b3temp.c` 252-588). | default (ngspice zero-allocates the model and the setup sets no value; the binning reads 0) | none |
| `pvbm` | `pvbm` | `f64 = 0.0` | (V) µm^2 | Cross-term dependence of vbm: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `vbm` (`b3temp.c` 252-588). | default | none |
| `pxt` | `pxt` | `f64 = 0.0` | (m) µm^2 | Cross-term dependence of xt: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `xt` (`b3temp.c` 252-588). | default | none |
| `pk1` | `pk1` | `f64 = 0.0` | (V^0.5) µm^2 | Cross-term dependence of k1: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `k1` (`b3temp.c` 252-588). | default (ngspice zero-allocates the model and the setup sets no value; the binning reads 0) | none |
| `pkt1` | `pkt1` | `f64 = 0.0` | (V) µm^2 | Cross-term dependence of kt1: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `kt1` (`b3temp.c` 252-588). | default | none |
| `pkt1l` | `pkt1l` | `f64 = 0.0` | (V m) µm^2 | Cross-term dependence of kt1l: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `kt1l` (`b3temp.c` 252-588). | default | none |
| `pkt2` | `pkt2` | `f64 = 0.0` | µm^2 | Cross-term dependence of kt2: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `kt2` (`b3temp.c` 252-588). | default | none |
| `pk2` | `pk2` | `f64 = 0.0` | µm^2 | Cross-term dependence of k2: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `k2` (`b3temp.c` 252-588). | default (ngspice zero-allocates the model and the setup sets no value; the binning reads 0) | none |
| `pk3` | `pk3` | `f64 = 0.0` | µm^2 | Cross-term dependence of k3: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `k3` (`b3temp.c` 252-588). | default | none |
| `pk3b` | `pk3b` | `f64 = 0.0` | (1/V) µm^2 | Cross-term dependence of k3b: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `k3b` (`b3temp.c` 252-588). | default | none |
| `pw0` | `pw0` | `f64 = 0.0` | (m) µm^2 | Cross-term dependence of w0: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `w0` (`b3temp.c` 252-588). | default | binned `w0 != -weff` (`b3check.c` 117, fatal) |
| `pnlx` | `pnlx` | `f64 = 0.0` | (m) µm^2 | Cross-term dependence of nlx: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `nlx` (`b3temp.c` 252-588). | default | binned `nlx >= -leff` (`b3check.c` 55, fatal) |
| `pdvt0` | `pdvt0` | `f64 = 0.0` | µm^2 | Cross-term dependence of dvt0: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `dvt0` (`b3temp.c` 252-588). | default | none |
| `pdvt1` | `pdvt1` | `f64 = 0.0` | µm^2 | Cross-term dependence of dvt1: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `dvt1` (`b3temp.c` 252-588). | default | binned `dvt1 >= 0` (`b3check.c` 105, fatal) |
| `pdvt2` | `pdvt2` | `f64 = 0.0` | (1/V) µm^2 | Cross-term dependence of dvt2: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `dvt2` (`b3temp.c` 252-588). | default | none |
| `pdvt0w` | `pdvt0w` | `f64 = 0.0` | (1/m) µm^2 | Cross-term dependence of dvt0w: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `dvt0w` (`b3temp.c` 252-588). | default | none |
| `pdvt1w` | `pdvt1w` | `f64 = 0.0` | (1/m) µm^2 | Cross-term dependence of dvt1w: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `dvt1w` (`b3temp.c` 252-588). | default | binned `dvt1w >= 0` (`b3check.c` 111, fatal) |
| `pdvt2w` | `pdvt2w` | `f64 = 0.0` | (1/V) µm^2 | Cross-term dependence of dvt2w: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `dvt2w` (`b3temp.c` 252-588). | default | none |
| `pdrout` | `pdrout` | `f64 = 0.0` | µm^2 | Cross-term dependence of drout: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `drout` (`b3temp.c` 252-588). | default | binned `drout >= 0` (`b3check.c` 154, fatal) |
| `pdsub` | `pdsub` | `f64 = 0.0` | µm^2 | Cross-term dependence of dsub: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `dsub` (`b3temp.c` 252-588). | default | binned `dsub >= 0` (`b3check.c` 122, fatal) |
| `pvth0` | `pvth0` | `f64 = 0.0` | (V) µm^2 | Cross-term dependence of vth0: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `vth0` (`b3temp.c` 252-588). | default | none |
| `pua` | `pua` | `f64 = 0.0` | (m/V) µm^2 | Cross-term dependence of ua: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `ua` (`b3temp.c` 252-588). | default | none |
| `pua1` | `pua1` | `f64 = 0.0` | (m/V) µm^2 | Cross-term dependence of ua1: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `ua1` (`b3temp.c` 252-588). | default | none |
| `pub_` | `pub` | `f64 = 0.0` | ((m/V)^2) µm^2 | Cross-term dependence of ub: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `ub` (`b3temp.c` 252-588). | default | none |
| `pub1` | `pub1` | `f64 = 0.0` | ((m/V)^2) µm^2 | Cross-term dependence of ub1: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `ub1` (`b3temp.c` 252-588). | default | none |
| `puc` | `puc` | `f64 = 0.0` | (m/V^2 (`mobmod` 1, 2), 1/V (`mobmod` 3)) µm^2 | Cross-term dependence of uc: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `uc` (`b3temp.c` 252-588). | default | none |
| `puc1` | `puc1` | `f64 = 0.0` | (m/V^2 (`mobmod` 1, 2), 1/V (`mobmod` 3)) µm^2 | Cross-term dependence of uc1: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `uc1` (`b3temp.c` 252-588). | default | none |
| `pu0` | `pu0` | `f64 = 0.0` | (m^2/(V s) (a value above 1 is read in cm^2/(V s))) µm^2 | Cross-term dependence of u0: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `u0` (`b3temp.c` 252-588). | default | none |
| `pute` | `pute` | `f64 = 0.0` | µm^2 | Cross-term dependence of ute: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `ute` (`b3temp.c` 252-588). | default | none: `u0temp > 0` (`b3check.c` 130, fatal) reads the run's temperature, so it is a `fatal` of `on settle()` (decision 10) |
| `pvoff` | `pvoff` | `f64 = 0.0` | (V) µm^2 | Cross-term dependence of voff: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `voff` (`b3temp.c` 252-588). | default | none |
| `pelm` | `pelm` | `f64 = 0.0` | µm^2 | Cross-term dependence of elm: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `elm` (`b3temp.c` 252-588). The library divides `tconst` by `leffCV^3`, as the model defines it (`b3temp.c` 620-621, `b3v32temp.c` 689-690), where ngspice's instance copy divides by a stale `sqrt(1 + nlx/leff)` (deviations BSIM3-3 of `Bsim3`, BSIM3V32-2 of `Bsim3V32`); the closed-form tests `the_bsim3_elmore_constant_is_the_intended_tconst_of_its_sized_elm` and `the_bsim3_v32_relaxation_constant_is_the_intended_tconst` hold the formula. | default | none |
| `pdelta` | `pdelta` | `f64 = 0.0` | (V) µm^2 | Cross-term dependence of delta: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `delta` (`b3temp.c` 252-588). | default | binned `delta >= 0` (`b3check.c` 137, fatal) |
| `prdsw` | `prdsw` | `f64 = 0.0` | (Ω µm^wr) µm^2 | Cross-term dependence of rdsw: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `rdsw` (`b3temp.c` 252-588). | default | none |
| `pprwg` | `pprwg` | `f64 = 0.0` | (1/V) µm^2 | Cross-term dependence of prwg: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `prwg` (`b3temp.c` 252-588). | default | none |
| `pprwb` | `pprwb` | `f64 = 0.0` | (V^-0.5) µm^2 | Cross-term dependence of prwb: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `prwb` (`b3temp.c` 252-588). | default | none |
| `pprt` | `pprt` | `f64 = 0.0` | (Ω µm^wr) µm^2 | Cross-term dependence of prt: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `prt` (`b3temp.c` 252-588). | default | none |
| `peta0` | `peta0` | `f64 = 0.0` | µm^2 | Cross-term dependence of eta0: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `eta0` (`b3temp.c` 252-588). | default | none |
| `petab` | `petab` | `f64 = 0.0` | (1/V) µm^2 | Cross-term dependence of etab: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `etab` (`b3temp.c` 252-588). | default | none |
| `ppclm` | `ppclm` | `f64 = 0.0` | µm^2 | Cross-term dependence of pclm: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `pclm` (`b3temp.c` 252-588). | default | binned `pclm > 0` (`b3check.c` 149, fatal) |
| `ppdiblc1` | `ppdiblc1` | `f64 = 0.0` | µm^2 | Cross-term dependence of pdiblc1: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `pdiblc1` (`b3temp.c` 252-588). | default | none |
| `ppdiblc2` | `ppdiblc2` | `f64 = 0.0` | µm^2 | Cross-term dependence of pdiblc2: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `pdiblc2` (`b3temp.c` 252-588). | default | none |
| `ppdiblcb` | `ppdiblcb` | `f64 = 0.0` | (1/V) µm^2 | Cross-term dependence of pdiblcb: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `pdiblcb` (`b3temp.c` 252-588). | default | none |
| `ppscbe1` | `ppscbe1` | `f64 = 0.0` | (V/m) µm^2 | Cross-term dependence of pscbe1: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `pscbe1` (`b3temp.c` 252-588). | default | none |
| `ppscbe2` | `ppscbe2` | `f64 = 0.0` | (m/V) µm^2 | Cross-term dependence of pscbe2: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `pscbe2` (`b3temp.c` 252-588). | default | none |
| `ppvag` | `ppvag` | `f64 = 0.0` | µm^2 | Cross-term dependence of pvag: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `pvag` (`b3temp.c` 252-588). | default | none |
| `pwr` | `pwr` | `f64 = 0.0` | µm^2 | Cross-term dependence of wr: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `wr` (`b3temp.c` 252-588). | default | none |
| `pdwg` | `pdwg` | `f64 = 0.0` | (m/V) µm^2 | Cross-term dependence of dwg: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `dwg` (`b3temp.c` 252-588). | default | none |
| `pdwb` | `pdwb` | `f64 = 0.0` | (m/V^0.5) µm^2 | Cross-term dependence of dwb: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `dwb` (`b3temp.c` 252-588). | default | none |
| `pb0` | `pb0` | `f64 = 0.0` | (m) µm^2 | Cross-term dependence of b0: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `b0` (`b3temp.c` 252-588). | default | none |
| `pb1` | `pb1` | `f64 = 0.0` | (m) µm^2 | Cross-term dependence of b1: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `b1` (`b3temp.c` 252-588). | default | binned `b1 != -weff` (`b3check.c` 126, fatal) |
| `pcgsl` | `pcgsl` | `f64 = 0.0` | (F/m) µm^2 | Cross-term dependence of cgsl: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `cgsl` (`b3temp.c` 252-588). | default | none |
| `pcgdl` | `pcgdl` | `f64 = 0.0` | (F/m) µm^2 | Cross-term dependence of cgdl: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `cgdl` (`b3temp.c` 252-588). | default | none |
| `pckappa` | `pckappa` | `f64 = 0.0` | (V) µm^2 | Cross-term dependence of ckappa: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `ckappa` (`b3temp.c` 252-588). | default | none |
| `pcf` | `pcf` | `f64 = 0.0` | (F/m) µm^2 | Cross-term dependence of cf: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `cf` (`b3temp.c` 252-588). | default | none |
| `pclc` | `pclc` | `f64 = 0.0` | (m) µm^2 | Cross-term dependence of clc: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `clc` (`b3temp.c` 252-588). | default | binned `clc >= 0` (`b3check.c` 207, fatal) |
| `pcle` | `pcle` | `f64 = 0.0` | µm^2 | Cross-term dependence of cle: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `cle` (`b3temp.c` 252-588). | default | none |
| `palpha0` | `palpha0` | `f64 = 0.0` | (m/V) µm^2 | Cross-term dependence of alpha0: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `alpha0` (`b3temp.c` 252-588). | default | none |
| `palpha1` | `palpha1` | `f64 = 0.0` | (1/V) µm^2 | Cross-term dependence of alpha1: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `alpha1` (`b3temp.c` 252-588). | default | none |
| `pbeta0` | `pbeta0` | `f64 = 0.0` | (V) µm^2 | Cross-term dependence of beta0: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `beta0` (`b3temp.c` 252-588). | default | none |
| `pvfbcv` | `pvfbcv` | `f64 = 0.0` | (V) µm^2 | Cross-term dependence of vfbcv: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `vfbcv` (`b3temp.c` 252-588). | default | none |
| `pvfb` | `pvfb` | `f64 = 0.0` | (V) µm^2 | Cross-term dependence of vfb: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `vfb` (`b3temp.c` 252-588). | default | none |
| `pacde` | `pacde` | `f64 = 0.0` | (m/V) µm^2 | Cross-term dependence of acde: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `acde` (`b3temp.c` 252-588). | default | none |
| `pmoin` | `pmoin` | `f64 = 0.0` | (V^0.5) µm^2 | Cross-term dependence of moin: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `moin` (`b3temp.c` 252-588). | default | none |
| `pnoff` | `pnoff` | `f64 = 0.0` | µm^2 | Cross-term dependence of noff: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `noff` (`b3temp.c` 252-588). | default | none |
| `pvoffcv` | `pvoffcv` | `f64 = 0.0` | (V) µm^2 | Cross-term dependence of voffcv: adds this over `leff weff` (in µm when `binunit` is 1, in m when 0) to `voffcv` (`b3temp.c` 252-588). | default | none |
| `noia` | `noia` | `Option<f64>` | 1/(eV m^3) s^(1-ef) | Flicker noise parameter. | computed: left out 1e20 for `Nmos`, 9.9e18 for `Pmos` (`b3set.c` 871) | none |
| `noib` | `noib` | `Option<f64>` | 1/(eV m) s^(1-ef) | Flicker noise parameter. | computed: left out 5e4 for `Nmos`, 2.4e3 for `Pmos` (`b3set.c` 877) | none |
| `noic` | `noic` | `Option<f64>` | m/eV s^(1-ef) | Flicker noise parameter. | computed: left out -1.4e-12 for `Nmos`, 1.4e-12 for `Pmos` (`b3set.c` 883) | none |
| `em` | `em` | `f64 = 41000000.0` | V/m | Flicker noise parameter. | default | none |
| `ef` | `ef` | `f64 = 1.0` | — | Flicker noise frequency exponent. | default | none |
| `af` | `af` | `f64 = 1.0` | — | Flicker noise exponent. | default | none |
| `kf` | `kf` | `f64 = 0.0` | A^(2-af) s^(1-ef) F | Flicker noise coefficient. | default | none |
| `vgs_max` | `vgs_max` | `f64 = 1e99` | V | Maximum voltage G-S branch. | default | none |
| `vgd_max` | `vgd_max` | `f64 = 1e99` | V | Maximum voltage G-D branch. | default | none |
| `vgb_max` | `vgb_max` | `Option<f64>` | V | Maximum voltage G-B branch. | option: left out `vgs_max` is the bound of `vgb`, given its own (`b3soachk.c` 59) | none |
| `vds_max` | `vds_max` | `f64 = 1e99` | V | Maximum voltage D-S branch. | default | none |
| `vbs_max` | `vbs_max` | `Option<f64>` | V | Maximum voltage B-S branch. | option: left out `vbd_max` is the bound of `vbs` (`b3soachk.c` 185) | none |
| `vbd_max` | `vbd_max` | `f64 = 1e99` | V | Maximum voltage B-D branch. | default | none |
| `vgsr_max` | `vgsr_max` | `Option<f64>` | V | Maximum voltage G-S branch. | option: given, `vgs` is bounded in each direction by `vgs_max` and `vgsr_max` (`b3soachk.c` 48) | none |
| `vgdr_max` | `vgdr_max` | `Option<f64>` | V | Maximum voltage G-D branch. | option: as `vgsr_max`, for `vgd` | none |
| `vgbr_max` | `vgbr_max` | `Option<f64>` | V | Maximum voltage G-B branch. | option: as `vgsr_max`, for `vgb` | none |
| `vbsr_max` | `vbsr_max` | `Option<f64>` | V | Maximum voltage B-S branch. | option: as `vgsr_max`, for `vbs` | none |
| `vbdr_max` | `vbdr_max` | `Option<f64>` | V | Maximum voltage B-D branch. | option: as `vgsr_max`, for `vbd` | none |

## `Bsim3V32(d, g, s, b)`

ngspice: level 8 and 49 with `version` 3.2 to 3.2.4 (`bsim3v32/`). The 3.2.x equations: no AC NQS (`acnqsmod`), no `lintnoi` and no `icv*` scalars (its `ic` vector is the param `ic`, Decisions taken); `lmlt`, the channel-length shrink factor, multiplies `l` when it is given (`b3v32set.c` 1089-1092); 17 states and the safe-operating-area check as `Bsim3`. ngspice maps the string `version` to four forms, 3.2, 3.2.2, 3.2.3, 3.2.4 (`b3v32set.c` 86-95), that `b3v32ld.c` 442-922 selects between: one table serves the four, so `version` is the enum param `version: Bsim3V32Version`, default `V324` (design 3.1 rule 2; Decisions taken). Its selectors follow the ruling of 2026-12-22 on `where`s (a `where` only where ngspice refuses a value or would read an unset one): `capmod` 0-3, `noimod` 1-4 and `acm` 0, 1, 2, 3, 11, 12, 13 keep theirs (outside them `b3v32ld.c`, `b3v32noi.c` and `devsup.c` assign no value); `mobmod`, `binunit`, `paramchk` and `calcacm` take any value and run the branch ngspice runs (`mobmod` other than 1 or 2 the third form, with the `uc`/`uc1` defaults of `mobmod` 3 only for 3; `binunit`, `paramchk`, `calcacm` other than 1 as not 1), `geo` other than 0, 1, 2 shares both diffusions (`devsup.c`), `nqsmod` other than 1 is 0; the cell `mobility_model_four` runs `mobmod` 4 and `paramchk` 2. Every param and `off` is set by name by a twin of `tests/spice/bsim/bsim3_v32/`, so the coverage ceiling of `bsim/bsim3_v32` is 0, the gate's count of params no twin sets (round-2 ruling 2 of the lane-d fixes). Each moves the compared answer of some cell beyond the cell's contract (measured with ngspice-47, the cell with and without the value), but these, inert by effect, which the twins `safe_operating_area` and `safe_operating_area_pmos` set where they move nothing (measured 0.0 on `i(vd)`, `i(vb)`): `lmin`, `lmax`, `wmin`, `wmax` (ngspice reads them only to choose among binned cards by size, `inpgmod.c` 257-337, never in the device; the module carries them unread); the 11 safe-operating-area bounds `vgs_max` to `vbdr_max` (no voltage or current moves; they write records in `on settle()`, as `b3v32soachk.c` 36-341 writes warnings, and `the_bsim3_v32_writes_a_record_for_each_bound_ngspice_warns_of` holds the records of the two twins, five cards giving the bounds in each way the C reads them and reaching each of the seventeen `emit` sites of the module's reaction, to the warnings ngspice-47 prints for the same decks under `.options warn=1`); `off`, path-only (spec 22.13 rule 12: it seeds the first Newton iterate, `b3v32ld.c` 208-210, and changes the path, never the answer; the three latch cells, `off`, `off` with a `.nodeset` and `ic` outside a transient, are reasons, since ngspice-47 lands on one of three operating points by its path). `elm` moves the answer only through the intended `tconst` (deviation BSIM3V32-2), whose value the closed form `the_bsim3_v32_relaxation_constant_is_the_intended_tconst` holds to `b3v32temp.c` 689-690.

Delivered as `Bsim3V32` (`std/spice/bsim/bsim3_v32.msl`, T105): `Bsim3`'s rows with these changes (design 3.1 rule 1: a `version` selects another table, so another module; its own releases 3.2 to 3.2.4 share one table, so the enum param `version`). Every row of `Bsim3` above holds unless named here or in the notes below the table.

- **Params of `Bsim3` it does not have** (5, MSL names): `acnqsmod`, `icvbs`, `icvds`, `icvgs`, `lintnoi`.
- **Params it has and `Bsim3` does not** (3, MSL names): `ic` (`[Option<f64>; 3]`, Decisions taken), `lmlt` (its row in `models/bsim.md`), `version` (`Bsim3V32Version`, Decisions taken).
- **Shared params whose default differs** (21): the rows below, from `models/bsim.md`.

| Param | ngspice | ngspice type | Default in ngspice | Given-ness | Meaning |
| --- | --- | --- | --- | --- | --- |
| `nqsmod` | `nqsmod` | integer | `BSIM3v32nqsMod` | given-ness read | Non-quasi-static model selector |
| `version` | `version` | string; the module: the enum `Bsim3V32Version` (`V32`, `V322`, `V323`, `V324`) | `copy("3.2.4")`; the module: `Bsim3V32Version::V324` | computed default | parameter for model version |
| `toxm` | `toxm` | real | `BSIM3v32tox` | computed default | Gate oxide thickness used in extraction |
| `dsub` | `dsub` | real | `BSIM3v32drout` | computed default | DIBL coefficient in the subthreshold region |
| `vth0` | `vth0` | real | `(BSIM3v32type == NMOS) ? 0.7 : -0.7` | given-ness read | Threshold voltage |
| `uc` | `uc` | real | `(BSIM3v32mobMod == 3) ? -0.0465 : -0.0465e-9` | computed default | Body-bias dependence of mobility |
| `uc1` | `uc1` | real | `(BSIM3v32mobMod == 3) ? -0.056 : -0.056e-9` | computed default | Temperature coefficient of uc |
| `u0` | `u0` | real | `(BSIM3v32type == NMOS) ? 0.067 : 0.025` | computed default | Low-field mobility at Tnom |
| `cgbo` | `cgbo` | real | `2.0 * BSIM3v32dwc * BSIM3v32cox` | computed default | Gate-bulk overlap capacitance per length |
| `pbswg` | `pbswg` | real | `BSIM3v32sidewallJctPotential` | computed default | Source/drain (gate side) sidewall junction capacitance built in potential |
| `mjswg` | `mjswg` | real | `BSIM3v32bulkJctSideGradingCoeff` | computed default | Source/drain (gate side) sidewall junction capacitance grading coefficient |
| `cjswg` | `cjswg` | real | `BSIM3v32unitLengthSidewallJctCap` | computed default | Source/drain (gate side) sidewall junction capacitance per unit width |
| `llc` | `llc` | real | `BSIM3v32Ll` | computed default | Length reduction parameter for CV |
| `lwc` | `lwc` | real | `BSIM3v32Lw` | computed default | Length reduction parameter for CV |
| `lwlc` | `lwlc` | real | `BSIM3v32Lwl` | computed default | Length reduction parameter for CV |
| `wlc` | `wlc` | real | `BSIM3v32Wl` | computed default | Width reduction parameter for CV |
| `wwc` | `wwc` | real | `BSIM3v32Ww` | computed default | Width reduction parameter for CV |
| `wwlc` | `wwlc` | real | `BSIM3v32Wwl` | computed default | Width reduction parameter for CV |
| `cf` | `cf` | real | `2.0 * EPSOX / PI * log(1.0 + 0.4e-6 / BSIM3v32tox)` | computed default | Fringe capacitance parameter |
| `dwc` | `dwc` | real | `BSIM3v32Wint` | computed default | Delta W for C-V model |
| `dlc` | `dlc` | real | `BSIM3v32Lint` | given-ness read | Delta L for C-V model |

## `Bsim3V1(d, g, s, b)`

ngspice: level 8 and 49 with `version` 3.1 (`bsim3v1/`). The 3.1 equations, without the 62 params listed: no ACM, no `ijth` diode limiting, no `toxm`, no temperature coefficients of the junction capacitances and potentials (`tcj`, `tpb` and the like), no `voffcv`, `noff`, `acde`, `moin`, no safe-operating-area check (`bsim3v1init.c` 60); `capmod` defaults to 2; 18 states.

Delivered as `Bsim3V1` (`std/spice/bsim/bsim3_v1.msl`, T106): `Bsim3`'s rows with these changes (design 3.1 rule 1: a `version` selects another table, so another module). Every row of `Bsim3` above holds unless named here or in the notes below the table.

- **Params of `Bsim3` it does not have** (68): `acde`, `acm`, `acnqsmod`, `alpha1`, `calcacm`, `delvto`, `geo`, `icvbs`, `icvds`, `icvgs`, `ijth`, `lacde`, `lalpha1`, `ld`, `ldif`, `lintnoi`, `llc`, `lmoin`, `lnoff`, `lvfb`, `lvoffcv`, `lwc`, `lwlc`, `moin`, `mulu0`, `noff`, `pacde`, `palpha1`, `pmoin`, `pnoff`, `pvfb`, `pvoffcv`, `rd`, `rdc`, `rs`, `rsc`, `tcj`, `tcjsw`, `tcjswg`, `toxm`, `tpb`, `tpbsw`, `tpbswg`, `vbd_max`, `vbdr_max`, `vbs_max`, `vbsr_max`, `vds_max`, `vfb`, `vgb_max`, `vgbr_max`, `vgd_max`, `vgdr_max`, `vgs_max`, `vgsr_max`, `voffcv`, `wacde`, `walpha1`, `wlc`, `wmlt`, `wmoin`, `wnoff`, `wvfb`, `wvoffcv`, `wwc`, `wwlc`, `xl`, `xw`.
- **Params it has and `Bsim3` does not** (0): none (its row in `models/bsim.md`).
- **Shared params whose default differs** (24): the rows below, from `models/bsim.md`.

| Param | ngspice | ngspice type | Default in ngspice | Given-ness | Meaning |
| --- | --- | --- | --- | --- | --- |
| `l` | `l` | real | `5e-6` | default | Length |
| `w` | `w` | real | `5e-6` | given-ness read | Width |
| `ad` | `ad` | real | — | left out: `2 w hdif` when `hdif` is given, else 0 (`b3v1set.c` 788-830) | Drain area |
| `as_` | `as` | real | — | left out: `2 w hdif` when `hdif` is given, else 0 (`b3v1set.c` 788-830) | Source area |
| `pd` | `pd` | real | — | left out: `2 w + 4 hdif` when `hdif` is given, else 0 (`b3v1set.c` 788-830) | Drain perimeter |
| `ps` | `ps` | real | — | left out: `2 w + 4 hdif` when `hdif` is given, else 0 (`b3v1set.c` 788-830) | Source perimeter |
| `nrd` | `nrd` | real | `1.0` | default | Number of squares in drain |
| `nrs` | `nrs` | real | `1` | default | Number of squares in source |
| `nqsmod` | `nqsmod` | integer | `BSIM3v1nqsMod` | given-ness read | Non-quasi-static model selector |
| `capmod` | `capmod` | integer | `2` | default | Capacitance model selector |
| `version` | `version` | real | `3.1` | default | parameter for model version |
| `dsub` | `dsub` | real | `BSIM3v1drout` | computed default | DIBL coefficient in the subthreshold region |
| `vth0` | `vth0` | real | `(BSIM3v1type == NMOS) ? 0.7 : -0.7` | given-ness read | Threshold voltage |
| `uc` | `uc` | real | `(BSIM3v1mobMod == 3) ? -0.0465 : -0.0465e-9` | computed default | Body-bias dependence of mobility |
| `uc1` | `uc1` | real | `(BSIM3v1mobMod == 3) ? -0.056 : -0.056e-9` | computed default | Temperature coefficient of uc |
| `u0` | `u0` | real | `(BSIM3v1type == NMOS) ? 0.067 : 0.025` | computed default | Low-field mobility at Tnom |
| `cgbo` | `cgbo` | real | `2.0 * BSIM3v1dwc * BSIM3v1cox` | computed default | Gate-bulk overlap capacitance per length |
| `pbswg` | `pbswg` | real | `BSIM3v1sidewallJctPotential` | computed default | Source/drain (gate side) sidewall junction capacitance built in potential |
| `mjswg` | `mjswg` | real | `BSIM3v1bulkJctSideGradingCoeff` | computed default | Source/drain (gate side) sidewall junction capacitance grading coefficient |
| `cjswg` | `cjswg` | real | `BSIM3v1unitLengthSidewallJctCap` | computed default | Source/drain (gate side) sidewall junction capacitance per unit width |
| `cf` | `cf` | real | `2.0 * EPSOX / PI * log(1.0 + 0.4e-6 / BSIM3v1tox)` | computed default | Fringe capacitance parameter |
| `dwc` | `dwc` | real | `BSIM3v1Wint` | computed default | Delta W for C-V model |
| `dlc` | `dlc` | real | `BSIM3v1Lint` | given-ness read | Delta L for C-V model |
| `hdif` | `hdif` | real | — | given-ness read | S/D junction extension |

- **`ic`** is `ic: [Option<f64>; 3] = [None, None, None]` (ruling 9 of fix round 1), ngspice's vector in its order (drain-source, gate-source, bulk-source): a card with one, two or three values gives the first one, two or three elements (`b3v1par.c` 88-106); `Bsim3`'s scalars `icvds`, `icvgs`, `icvbs` are not params of `Bsim3V1`, whose table has none. Each given element holds its branch as ngspice's `.ic` line on the same nodes does, not as ngspice's instance `ic`, which under `uic` seeds only the device's terminal voltages and starting charges (ledger BSIM3V1-4, one rule with `Bsim3V0`'s BSIM3V0-3).
- **`m`** of 0 is read as 1 (`b3v1set.c` 783-784).
- **Selectors** (ruling 8): `nqsmod` is on for any value but 0 (`b3v1set.c` 893, `b3v1ld.c` 1811), `mobmod` takes any value but 1 and 2 as the third field with the `uc`, `uc1` defaults of 3 only for 3 (`b3v1ld.c` 694-718, `b3v1set.c` 145-148), `paramchk` applies only at 1 (`b3v1check.c` 176), `binunit` is metres for any value but 1 (`b3v1temp.c` 181): no `where`. `capmod` keeps `where` 0, 1, 2 and `noimod` `where` 1 to 4, whose other values ngspice reads uninitialised (`b3v1ld.c` 1490, 1649; `b3v1noi.c` 165-186).
- **Fatal checks**: those of `b3v1check.c` that read no temperature are `where`s on the last param they read, `u0temp <= 0` among them as the `where` of `pu0` (the binned `u0` must be positive; the factor `(T / tnom)^ute` is); `vsattemp <= 0`, which reads the run's temperature, is a `fatal` in the module's `on settle()` reaction, as in `Bsim3V32`.
- **ngspice's own values kept**: the substrate current is the one ngspice converges to, `Isub + Gbb (Vbs - Vbseff)` (`b3v1ld.c` 1131 and the stamps); `gmin` is added twice across each junction (`cbs` and the stamp); the substrate current leaves the source side in the normal mode and the drain side in the reverse mode; the junction capacitance at zero bias is the sum of the three zero-bias capacitances (`b3v1ld.c` 1913-1916). The deviations of ngspice's AC (`b3v1acld.c`) are ledger rows BSIM3V1-1 and BSIM3V1-2 of `deviations.md`.
- **`ldvt0w` is its own param** and bins `dvt0w` as `b3v1temp.c` 329-332 read it; ngspice-47's setter stores the value but sets the given-flag of `ldvt0` (`b3v1mpar.c` 525-528), so the setup zeroes it (`b3v1set.c` 270-271) and no card gives it a value (ledger BSIM3V1-3, one rule with `Bsim3V0`'s BSIM3V0-1). The cell `narrow_width_length_dependence` holds it: at one geometry its length term is a constant, which the card adds to its `dvt0w`.
- **Params with no effect on any output** (4): `lmin`, `lmax`, `wmin`, `wmax`. The device stores them and never reads them (`b3v1mpar.c`, `b3v1set.c` 670-689 and `b3v1mask.c` only); ngspice's parser reads them to choose among the cards `name.1`, `name.2`, ... of one binned model (`inpgmod.c` 257-337). A library card is one `alias`, so the author chooses the bin by choosing the alias, and no output of a module can depend on the four. They are params (ngspice accepts them) and the matrix's only params inert by effect: `transfer_long_wide` sets the four by name, bracketing the device (0.0 of the contract with and without them), so every param of `Bsim3V1` is set by some twin and the ceiling of `bsim/bsim3_v1` in `coverage.tsv` (the count of params no twin sets by name) is 0. Every other param moves the answer of some cell of `tests/spice/bsim/bsim3_v1/` above its contract (fix rounds 1 and 2, measured with ngspice-47).
- **`off` is path-only** (spec §22.13 rule 12, ruling 4 of the lane-d fix round 2): it seeds the first Newton iterate with the device's terminal voltages at 0 V and never changes the answer. ngspice holds an `off` device at zero bias through `MODEINITJCT` and `MODEINITFIX` (`b3v1ld.c` 164-167), which in a circuit with several operating points selects one: the latch cell of the matrix is a `reason` for that. `series_resistance_multiplier` sets `off` where the answer is unique (0.12 of the contract with and without it).

## `Bsim3V0(d, g, s, b)`

ngspice: level 8 and 49 with `version` 3.0 (`bsim3v0/`). The 3.0 equations, without the params listed: as `Bsim3V1`, and also no gate-side junction (`cjswg`, `pbswg`, `mjswg`), no `jsw`, `nj`, `xti`, no `paramchk`, no check file; `capmod` defaults to 1, `vbm` to -5; 18 states. What the module `Bsim3V0` decides against the rows of `Bsim3`: (a) **no `where` on a selector** (ruling 8 of the sm-d fix round, 2026-12-22): ngspice maps every value of `capmod` (`== 1`, else the smooth model), `mobmod` (1, 2, else the model of 3), `noimod` (`== 2`, else the SPICE2 noise), `binunit` (`== 1`, else per metre) and `nqsmod` (0, else the charge node) to a branch and reads no unset value (`b3v0ld.c` 623-635, 1053, 1362, 1552, `b3v0noi.c` 142, 164, `b3v0temp.c` 143), so the module maps each value the same way; its one `where` is the four effective-size errors of `b3v0temp.c`. (b) **no `temp` and no `dtemp`** (decision 12): `b3v0.c` has neither. (c) **`ic: [Option<f64>; 3] = [None, None, None]`** (decision 13), where `Bsim3` has the scalars `icvds`, `icvgs`, `icvbs`: so `icvbs`, `icvds`, `icvgs` are in the list below, and `ic` is a param here; it holds its branches as ngspice's `.ic` line does, not as ngspice's instance `ic`, which under `uic` seeds only the device's terminal voltages and starting charges (ledger BSIM3V0-3). (d) **The setter's unit conversions** of `b3v0mpar.c` are body `let`s, each on its own param: `nch` and its `l`, `w`, `p` dependences above 1e20 and `ngate` and its dependences above 1e23 are per cubic metre (times 1e-6); `u0`, `lu0`, `wu0`, `pu0` above 1 are cm²/(V s) (times 1e-4), with `b3v0set.c`'s second division by 1e4 when `u0` is still above 1. (e) **`ldvt0w`, `ldvt1w`, `ldvt2w` are their own params**, binning `dvt0w`, `dvt1w`, `dvt2w`; ngspice's setter stores `ldvt0w` but sets the given-flag of `ldvt0`, so the setup zeroes it, and writes `ldvt1w` into `ldvt1` and `ldvt2w` into `ldvt2`, which the setup zeroes unless the card gives `ldvt1` (`ldvt2`) too: the value is dropped, or overwrites a `ldvt1` (`ldvt2`) given before it (`b3v0mpar.c` 509-520, `b3v0set.c` 252-263, ledger BSIM3V0-1), so no ngspice card gives them a value by name; the twin `narrow_length_terms` compares them through an ngspice card whose `dvt0w`, `dvt1w`, `dvt2w` carry each term times `Inv_L` (`b3v0temp.c` 291-302), the value one geometry gives it. (f) **Inert params by effect** (no twin moves a compared answer with them; each is still set by name in some twin, so the coverage ceiling of `bsim/bsim3_v0`, the gate's count of params no twin names, is 0): `lmin`, `lmax`, `wmin`, `wmax`, which ngspice reads only to choose among the binned cards `name.1`, `name.2` of one model (`inpgmod.c` 254-340) while a library card is one `alias`. Every other param moves the answer of some cell of the matrix above its contract (measured with ngspice-47, the cell with and without the value). (g) **`off` is path-only** (spec 22.13 rule 12, ruling 4 of the sm-d fix round 2): it starts the first Newton iterate with the device at 0 V and changes the path, never the answer; `multiplier_off` sets it where the circuit has one operating point, and the latch, whose state among three valid operating points is the solver's path, is a reason cell. (h) **The substrate current is the one ngspice converges to**, `Isub + Gbb (Vbs - Vbseff)` (`b3v0ld.c` 1008 and the stamps of 1811-1844), where in this release `Gbb` is the slope of `Isub` against `Vbseff` (991-999: the factor `dVbseff_dVb` goes on `Gbg`); `substrate_body_clamp` holds the second term near the clamp `vbsc`.

Delivered as `Bsim3V0` (`std/spice/bsim/bsim3_v0.msl`, T106): `Bsim3`'s rows with these changes (design 3.1 rule 1: a `version` selects another table, so another module). Every row of `Bsim3` above holds unless named here or in the notes below the table.

- **Params of `Bsim3` it does not have** (81): `acde`, `acm`, `acnqsmod`, `alpha1`, `calcacm`, `cjswg`, `delvto`, `geo`, `hdif`, `icvbs`, `icvds`, `icvgs`, `ijth`, `jsw`, `lacde`, `lalpha1`, `ld`, `ldif`, `lintnoi`, `llc`, `lmoin`, `lnoff`, `lvfb`, `lvfbcv`, `lvoffcv`, `lwc`, `lwlc`, `mjswg`, `moin`, `mulu0`, `nj`, `noff`, `pacde`, `palpha1`, `paramchk`, `pbswg`, `pmoin`, `pnoff`, `pvfb`, `pvfbcv`, `pvoffcv`, `rd`, `rdc`, `rs`, `rsc`, `tcj`, `tcjsw`, `tcjswg`, `toxm`, `tpb`, `tpbsw`, `tpbswg`, `vbd_max`, `vbdr_max`, `vbs_max`, `vbsr_max`, `vds_max`, `version`, `vfb`, `vfbcv`, `vgb_max`, `vgbr_max`, `vgd_max`, `vgdr_max`, `vgs_max`, `vgsr_max`, `voffcv`, `wacde`, `walpha1`, `wlc`, `wmlt`, `wmoin`, `wnoff`, `wvfb`, `wvfbcv`, `wvoffcv`, `wwc`, `wwlc`, `xl`, `xti`, `xw`.
- **Params it has and `Bsim3` does not** (0): none (its row in `models/bsim.md`).
- **Shared params whose default differs** (22): the rows below, from `models/bsim.md`.

| Param | ngspice | ngspice type | Default in ngspice | Given-ness | Meaning |
| --- | --- | --- | --- | --- | --- |
| `l` | `l` | real | `5e-6` | default | Length |
| `w` | `w` | real | `5e-6` | default | Width |
| `as_` | `as` | real | `0` | default | Source area |
| `ps` | `ps` | real | `0` | default | Source perimeter |
| `nrd` | `nrd` | real | `1.0` | default | Number of squares in drain |
| `nrs` | `nrs` | real | `1` | default | Number of squares in source |
| `nqsmod` | `nqsmod` | integer | `BSIM3v0nqsMod` | given-ness read | Non-quasi-static model selector |
| `capmod` | `capmod` | integer | `1` | default | Capacitance model selector |
| `ngate` | `ngate` | real | — | unresolved | Poly-gate doping concentration |
| `vbm` | `vbm` | real | `-5.0` | given-ness read | Maximum body voltage |
| `dsub` | `dsub` | real | `BSIM3v0drout` | computed default | DIBL coefficient in the subthreshold region |
| `vth0` | `vth0` | real | `(BSIM3v0type == NMOS) ? 0.7 : -0.7` | given-ness read | Threshold voltage |
| `uc` | `uc` | real | `(BSIM3v0mobMod == 3) ? -0.0465 : -0.0465e-9` | computed default | Body-bias dependence of mobility |
| `uc1` | `uc1` | real | `(BSIM3v0mobMod == 3) ? -0.056 : -0.056e-9` | computed default | Temperature coefficient of uc |
| `u0` | `u0` | real | `(BSIM3v0type == NMOS) ? 0.067 : 0.025` | computed default | Low-field mobility at Tnom |
| `cgbo` | `cgbo` | real | `0.0` | default | Gate-bulk overlap capacitance per length |
| `cf` | `cf` | real | `2.0 * EPSOX / PI * log(1.0 + 0.4e-6 / BSIM3v0tox)` | computed default | Fringe capacitance parameter |
| `dwc` | `dwc` | real | `BSIM3v0Wint` | computed default | Delta W for C-V model |
| `dlc` | `dlc` | real | `BSIM3v0Lint` | given-ness read | Delta L for C-V model |
| `lngate` | `lngate` | real | — | unresolved | Length dependence of ngate |
| `wngate` | `wngate` | real | — | unresolved | Width dependence of ngate |
| `pngate` | `pngate` | real | — | unresolved | Cross-term dependence of ngate |

## Ngspice parameters with no param

| ngspice | Device | Row of design section 3.9 |
| --- | --- | --- |
| `ic` (the vector of initial conditions) | bsim3 | `ic-vector`: the scalar params `icvds`, `icvgs`, `icvbs` |
| `version`, `level` | bsim3 | `level-version`: the module |
| `nmos`, `pmos` | bsim3 | `type-keyword`: the param `polarity` |
| `level` | bsim3v32 | `level-version`: the module |
| `nmos`, `pmos` | bsim3v32 | `type-keyword`: the param `polarity` |
| `version`, `level` | bsim3v1 | `level-version`: the module |
| `nmos`, `pmos` | bsim3v1 | `type-keyword`: the param `polarity` |
| `version`, `level` | bsim3v0 | `level-version`: the module |
| `nmos`, `pmos` | bsim3v0 | `type-keyword`: the param `polarity` |
| `vtho`, `lvtho`, `wvtho`, `pvtho` | bsim3 | aliases of `vth0`, `lvth0`, `wvth0`, `pvth0` (design 3.2 rule 1): the Book's translation table |

## Decisions taken

1. **A real whose default is a constant and whose given-ness the setup does not read is `f64 = default`** (design 3.4 rule 1). **A real whose "given" flag the setup reads, whose default ngspice computes, or that has no default is `Option<f64>`** (rules 2 to 4): ngspice's `vth0` is computed from `vfb`, `phi`, `k1` when it is not given, so its setup default of ±0.7 is not a default; the model task narrows an `Option` to `f64` where the read changes no value, and writes that in its notes.
2. **Selectors and counts are `i32`**, with the range the model accepts written by the model task as a `where` (design 3.3); flags are `bool`.
3. **`polarity`** is the enum of ngspice's type keywords, default the first (the n-type); ngspice has no default, the model card always names one (spec 22.13 rule 9).
4. **`tnom`** is `f64 = 27.0` degrees Celsius, ngspice's built-in nominal temperature (design 3.4 rule 6); `temp` and `dtemp` are as in the passive page (design 3.7 rule 1); `m` is `Option<f64>`, left out `multiplicity()`, else 1 (rule 4).
5. **`ic` and its vectors** are the scalar params `icvds`, `icvgs`, `icvbs` (of `Bsim3`; the three variants take the vector as `ic`, decision 13) of the table: given, the branch is held at the value in the operating point of a transient (section 16 H7).
6. **The `where` column is `none` where ngspice's setup and temperature functions return no error for the parameter**; the model task adds the `where`s of the errors it finds when it reads the setup (design 3.5 rule 1) and lists them in its notes.
7. **Units** come from ngspice's manual and the load function: where ngspice's parameter table gives no description, the row says so and the unit is the one the quantity has in the equation that reads it.
8. **Selectors are `i32`; a selector has a `where` only where ngspice refuses the other values or would read an uninitialised value** (ruling 8 of the lane-d fix round, design 3.5 rule 1; the same rule in all four modules). Where ngspice maps a value to a branch, the module maps it the same way: `mobmod` other than 1 and 2 runs the third form (`b3ld.c` 804-822), `binunit` other than 1 reads metres (`b3temp.c` 240), `paramchk` and `calcacm` other than 1 are off (`b3check.c` 234, `devsup.c` 281), `geo` other than 0 to 2 shares both diffusions (`devsup.c` 309-333), `nqsmod` and `acnqsmod` (decision 2). `capmod` (0-3), `noimod` (1-6) and `acm` (0, 1, 2, 3, 11, 12, 13) keep their `where`: outside the set ngspice reads unset charges (`b3ld.c` 1265-1955 has no final `else`), adds an unset local as the channel noise (`b3noi.c` 181-218) or leaves the resistances and saturation currents unset (`devsup.c` 227, 345).
9. **`nqsmod` and `acnqsmod` are one param each** for the instance and model rows (design 3.2 rule 1), default 0; a value other than 0 or 1 is replaced by 0, as `b3set.c` does with a warning (design 3.5 rule 2: a body `let`, no `where`). `calcacm` above 0 with `acm` other than 12 is replaced by 0 (`b3check.c` 178), likewise.
10. **The fatal checks are `where`s on the last param they read** (design 3.5 rules 1, 3, 4): `b3temp.c`'s four effective-size errors and the 21 `Fatal_Flag` checks of `b3check.c` (the `where` column lists each). A check on a binned value reads the binned value at the instance's `l` and `w` through the module's own functions, so it is written on the `p` row of its set, the last row the value reads. A check that reads the device temperature (`u0temp`, `vsattemp` of `b3check.c` 130-145, in each of the four modules) is not a `where`: a param's `where` is stage `param` (Appendix B.2.1 row 9) and `temperature()` is stage `analysis`, so the check is a `fatal(...)` in the module's `digital for ... { on settle() { ... } }` reaction, the one form of the family; a check whose truth does not read the temperature stays a `where`. The warnings of `b3check.c` are not `where`s; the replacements it makes when `paramchk` is 1 (`a2` to 0.01 or 1 with `a1` 0, `rdsw` and `rds0` to 0, `cgdo`, `cgso`, `cgbo` to 0) are body `let`s gated on `paramchk == 1`, as are `b3temp.c`'s clamps of `pb`, `pbsw`, `pbswg` to 0.1.
11. **The binned sets are plain `f64 = 0.0` params** (`l*`, `w*`, `p*`, 249 rows): ngspice zero-allocates the model and the setup sets each to 0, so 0 is the default and no given-ness is read; their unit is the base's times µm (µm^2 for `p*`) when `binunit` is 1, the manual's convention, and times m (m^2) when 0. `pub` is `pub_` (a keyword, design 3.2 rule 3).
12. **No `temp` and no `dtemp`** (ruling 2026-12-22, spec 22.13 rule 10 as amended: a device has the temperature params its ngspice model has): the tables of `bsim3`, `bsim3v32`, `bsim3v1` and `bsim3v0` (`b3.c`, `b3v32.c`, `b3v1.c`, `b3v0.c`) have neither, so the four modules have neither and read the device temperature as `device_kelvin(None, 0.0)`, the run's temperature, as ngspice does; `tnom`, which each table has, stays.
13. **`Bsim3` keeps `icvds`, `icvgs`, `icvbs`; `Bsim3V32`, `Bsim3V1`, `Bsim3V0` take `ic: [Option<f64>; 3] = [None, None, None]`** (ruling 2026-12-22: ngspice's names win; ruling 9 of the sm-d fix round: a card giving k values writes the first k). `b3.c` has the vector `ic` and the scalars `icvgs`, `icvds`, `icvbs`, so `Bsim3`'s `ic` is the row `ic-vector` of design 3.9 and its scalars are params. `b3v32.c`, `b3v1.c`, `b3v0.c` have only the vector ("Vector of DS,GS,BS initial voltages"), so the scalar names would be no ngspice name: the param is `ic`, the drain-source, gate-source and bulk-source node differences in that order, and its row in `models/parameters.tsv` is no exclusion (`tools/render.py`, `IC_VECTOR_PARAMS`). The elements seed the first iterate times the polarity (`*ld.c`, `MODEINITJCT`) and hold their branches in the operating point of a transient (§16 H7). ngspice also accepts a vector of one or two elements (`b3v32par.c` 99-117, `b3v1par.c` 88-106, `b3v0par.c` 82-100): those elements are `Some`, the rest `None`, and an element left out seeds 0 and holds nothing.
14. **`Bsim3V32` has the param `version`** (ruling 2026-12-22), the one exception to the row `level-version` of design 3.9 in this family: ngspice's `bsim3v32` serves the releases 3.2, 3.2.2, 3.2.3 and 3.2.4 from one parameter table (`b3v32.c`) and reads the string `version` as `BSIM3v32intVersion` (`b3v32set.c` 86-95), so by design 3.1 rule 2 (levels or versions that share one table keep the selector as an enum param) it is `version: Bsim3V32Version = Bsim3V32Version::V324`; its row in `models/parameters.tsv` has the MSL name `version`, the type `Bsim3V32Version` and no exclusion (`tools/render.py`, `VERSION_PARAMS`). `level` stays `level-version`, as do the `version` of `bsim3` and `bsim3v1`, whose release is the module.
15. **`u0` above 1 is read in cm^2/(V s)** and divided by 1e4 (`b3temp.c` 596), on the binned value; the row's unit says so.
16. **Defaults that depend on the polarity or on `mobmod`** (`vth0`, `u0`, `uc`, `uc1`, `noia`, `noib`, `noic`) are `Option<f64>` and the body computes them in `b3set.c`'s order (design 3.4 rule 2).
17. **`nch`, `gamma1`, `gamma2`, `vbx`, `k1`, `k2`, `vfb`, `vth0` keep their given-ness**: `b3temp.c` 617-705 chooses its equations by which of them the card gives, so each is `Option<f64>`; `nsub` and `xt` are `f64` because only warnings read their given-ness.
18. **The safe-operating-area bounds** are the 11 `*_max` params: the four that `b3soachk.c` reads only as values (`vgs_max`, `vgd_max`, `vds_max`, `vbd_max`) are `f64 = 1e99`; the seven whose given-ness selects which bound applies (`vgb_max`, `vbs_max` and the five `*r_max`) are `Option<f64>`. The module writes one record per exceeded bound in `on settle()`, named as ngspice's message names it.
19. **`acnqsmod` 1 is written for the small-signal sweeps** (`Ac`, and `Noise`, whose transfer ngspice loads from `b3acld.c`): `b3acld.c` 40-125 multiply `gm`, `gds`, `gmbs` and the intrinsic drain and source capacitances by `T2 = 1 / (1 + (omega taunet)^2)` and add their quadrature parts `-x T3`, `T3 = omega taunet T2`, which is the quasi-static flow through `1 / (1 + j omega taunet)`. `Bsim3` relaxes each of the drain and source flows of the channel through a node of its own (`taunet ddt(y) + y = x`, under `analysis(Analysis::Ac) || analysis(Analysis::Noise)`, constant during the analysis, §11.1.1), adds the difference to the quasi-static flows so the operating point is unchanged, and gives the gate what the drain and source do not; the bulk charge, the junctions, the overlaps and the substrate current are not relaxed (`Cggr = -(Cdgr + Csgr + cbgb)`). ngspice's body column of the drain and source rows carries the imaginary `gmbs` part with the opposite sign (`b3acld.c` 383, 386): the module relaxes `gmbs` as `gm` and `gds` are, deviation BSIM3-2 of `deviations.md`, held by a closed-form test.
20. **The matrix of `Bsim3` sets every param by name and covers it by effect** (ruling 10 of the lane-d fix round; ruling 2 of round 2): every param is written by some twin of `tests/spice/bsim/bsim3/` (`tools/bsim3_twins.py`), so the ceiling of `bsim/bsim3` in `coverage.tsv`, the gate's by-name count, is 0; and every param but the 16 below moves the compared answer of some cell at least twice the cell's contract when taken off the card (measured with ngspice-47 over the whole matrix in fix round 2; the weakest, `ldwb` and `pdwb`, 2.08x). Inert by effect, each still set by a twin: `lmin`, `lmax`, `wmin`, `wmax` (ngspice reads them only to pick one card among binned `.model name.N` cards, `inpgmod.c` 257-340; one module has no such choice; set by `process_terms` and `safe_operating_area`, moving nothing); the 11 safe-operating-area bounds `vgs_max` to `vbdr_max` (they write records of `on settle()`, as `b3soachk.c` writes warnings, and move no compared quantity: the record test `the_bsim3_writes_a_record_for_each_bound_ngspice_warns_of` holds the records of the twins `safe_operating_area`, `safe_operating_area_pmos`, five cards reaching each of the twenty-eight `emit` sites of the module's reaction, to ngspice-47's warnings). `off` is path-only: it seeds the first Newton iterate (`b3ld.c` 203-215) and changes the path to the operating point, never the answer (spec 22.13 rule 12); on the latch of two cross-coupled inverters ngspice-47 lands on q = 1.8 V with `off` on MN1 and on the metastable 0.913 V with `off` on the mirror device, so the latch is a reason row of the matrix, and `off` is set on m2 of the twins `safe_operating_area`, `safe_operating_area_pmos`, where the circuit has one operating point. `elm` and its terms `lelm`, `welm`, `pelm` move the answer only through the intended `tconst` (deviation BSIM3-3: `b3temp.c` 802-803 divide by the stale `sqrt(1 + nlx/leff)` where `leffCV^2` is meant, so the nqsmod and acnqsmod cards write every elm term times that ratio), and the closed-form test `the_bsim3_elmore_constant_is_the_intended_tconst_of_its_sized_elm` holds the library's `elmore_constant` to the formula of 620-621. `polarity` is held by the `Pmos` cells.

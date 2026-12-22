# Interface page: bsim (`std::spice::bsim`)

The page of the family `bsim`: one section per module, one row per param. The BSIM4 sections are written by T118 from design 3, `interface-review.md` 10.3, `models/bsim.md` and the ngspice-47 setup, temperature, check and parameter files of `bsim4/`, `bsim4v7/`, `bsim4v6/`, `bsim4v5/`; units from the BSIM4.8 manual (Appendix A). Columns as in `passive.md`: *Param* is the MSL name, *ngspice* the ngspice name, *Unit* is `—` for a pure number.

<!-- bsim4 sections: begin (T118) -->

## `Bsim4(d, g, s, b)`

ngspice: element `M`, `.model ... nmos|pmos level=14` or `level=54` with no `version`, or `version=4.8`, `4.8.1`, `4.8.2`, `4.8.3` (`bsim4/`, BSIM4.8.3 of 2025-05-19). The Berkeley short-channel model of version 4.8: the threshold with short-channel, narrow-width, DIBL and pocket-implant terms; the mobility of `mobmod` 0 to 6; velocity saturation and the source-end velocity limit; the output resistance (CLM, DIBL, DITS, SCBE); the bias-dependent source and drain resistances of `rdsmod`; impact ionization; GIDL and GISL; the gate tunnelling currents of `igcmod` and `igbmod`; the gate resistance network of `rgatemod` and the body network of `rbodymod`; the charges of `capmod` 0, 1, 2 with the charge-deficit NQS of `trnqsmod` and `acnqsmod`; the junction diodes of `diomod` with trap-assisted tunnelling; the layout-dependent stress and well-proximity terms; thermal noise of `tnoimod` 0, 1, 2 and flicker noise of `fnoimod` 0, 1. Internal nodes (signals): `drain` and `source` behind the series resistances, `gate` and `midgate` of the gate network, `dbody`, `body`, `sbody` of the body network, and `charge`, the NQS node; each exists in ngspice under the condition of the usage rules below, and here is a short when it does not (design 5.1).

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `polarity` | `nmos`, `pmos` | `MosfetPolarity = MosfetPolarity::Nmos` | — | The type keyword of the model card: `nmos`, `pmos`. | default (ngspice: `nmos` when the card names neither, `b4set.c` 74) | none |
| `l` | `l` | `f64 = 5e-6` | m | Length. | default | none |
| `w` | `w` | `f64 = 5e-6` | m | Width. | default | none |
| `m` | `m` | `Option<f64>` | — | Separate Parallel multiplier. | option: left out, `multiplicity()`, else 1 (design 3.7 rule 4) | `m > 0` when given (`b4check.c` 255: fatal) |
| `nf` | `nf` | `f64 = 1.0` | — | Number of fingers. | default | `nf >= 1` (`b4check.c` 261: fatal) |
| `sa` | `sa` | `f64 = 0.0` | m | Distance between OD edge to poly of one side. | default | none |
| `sb` | `sb` | `f64 = 0.0` | m | Distance between OD edge to poly of the other side. | default | none |
| `sd` | `sd` | `Option<f64>` | m | Distance between neighbour fingers. | computed: left out, `2 * BSIM4dmcg` (`b4set.c`, `b4temp.c`) | none |
| `sca` | `sca` | `Option<f64>` | — | Integral of the first distribution function for scattered well dopant. | option: the setup or the temperature update reads whether it is given; left out, `0.0` | none |
| `scb` | `scb` | `Option<f64>` | — | Integral of the second distribution function for scattered well dopant. | option: the setup or the temperature update reads whether it is given; left out, `0.0` | none |
| `scc` | `scc` | `Option<f64>` | — | Integral of the third distribution function for scattered well dopant. | option: the setup or the temperature update reads whether it is given; left out, `0.0` | none |
| `sc` | `sc` | `Option<f64>` | m | Distance to a single well edge. | option: the setup or the temperature update reads whether it is given; left out, `0.0` | none |
| `min` | `min` | `i32 = 0` | — | Minimize either D or S. | default | none |
| `ad` | `ad` | `Option<f64>` | m^2 | Drain area. | option: the setup or the temperature update reads whether it is given; left out, `0.0` | none |
| `as_` | `as` | `Option<f64>` | m^2 | Source area. | option: the setup or the temperature update reads whether it is given; left out, `0.0` | none |
| `pd` | `pd` | `Option<f64>` | m | Drain perimeter. | option: the setup or the temperature update reads whether it is given; left out, `0.0` | none |
| `ps` | `ps` | `Option<f64>` | m | Source perimeter. | option: the setup or the temperature update reads whether it is given; left out, `0.0` | none |
| `nrd` | `nrd` | `Option<f64>` | — | Number of squares in drain. | option: the setup or the temperature update reads whether it is given; left out, `1.0` | none |
| `nrs` | `nrs` | `Option<f64>` | — | Number of squares in source. | option: the setup or the temperature update reads whether it is given; left out, `1.0` | none |
| `off` | `off` | `bool = false` | — | Device is initially off. | flag | none |
| `rbdb` | `rbdb` | `f64 = 50.0` | Ω | Body resistance. | default (one param for the instance and the model value, design 3.2 rule 3) | none |
| `rbsb` | `rbsb` | `f64 = 50.0` | Ω | Body resistance. | default (one param for the instance and the model value, design 3.2 rule 3) | none |
| `rbpb` | `rbpb` | `f64 = 50.0` | Ω | Body resistance. | default (one param for the instance and the model value, design 3.2 rule 3) | none |
| `rbps` | `rbps` | `f64 = 50.0` | Ω | Body resistance. | default (one param for the instance and the model value, design 3.2 rule 3) | none |
| `rbpd` | `rbpd` | `f64 = 50.0` | Ω | Body resistance. | default (one param for the instance and the model value, design 3.2 rule 3) | none |
| `delvto` | `delvto` | `f64 = 0.0` | V | Zero bias threshold voltage variation. | default | none |
| `mulu0` | `mulu0` | `f64 = 1.0` | — | Low field mobility multiplier. | default | none |
| `xgw` | `xgw` | `f64 = 0.0` | m | Distance from gate contact center to device edge. | default (one param for the instance and the model value, design 3.2 rule 3) | none |
| `ngcon` | `ngcon` | `f64 = 1.0` | — | Number of gate contacts. | default (one param for the instance and the model value, design 3.2 rule 3) | `ngcon >= 1` (`b4check.c` 286: fatal) |
| `wnflag` | `wnflag` | `i32 = 0` | — | W/NF device flag for bin selection. | default (one param for the instance and the model value, design 3.2 rule 3) | none |
| `dtemp` | `dtemp` | `f64 = 0.0` | K | Instance temperature difference. | default | none |
| `trnqsmod` | `trnqsmod` | `i32 = 0` | — | Transient NQS model selector. | default (one param for the instance and the model value, design 3.2 rule 3) | none |
| `acnqsmod` | `acnqsmod` | `i32 = 0` | — | AC NQS model selector. | default (one param for the instance and the model value, design 3.2 rule 3) | none |
| `rbodymod` | `rbodymod` | `i32 = 0` | — | Distributed body R model selector. | default (one param for the instance and the model value, design 3.2 rule 3) | none |
| `rgatemod` | `rgatemod` | `i32 = 0` | — | Gate resistance model selector. | default (one param for the instance and the model value, design 3.2 rule 3) | none |
| `geomod` | `geomod` | `i32 = 0` | — | Geometry dependent parasitics model selector. | default (one param for the instance and the model value, design 3.2 rule 3) | none |
| `rgeomod` | `rgeomod` | `i32 = 0` | — | S/D resistance and contact model selector. | default (one param for the instance and the model value, design 3.2 rule 3) | none |
| `mult_i` | `mult_i` | `f64 = 1.0` | — | Variability in current. | default | none |
| `mult_q` | `mult_q` | `f64 = 1.0` | — | Variability in charge. | default | none |
| `mult_fn` | `mult_fn` | `Option<f64>` | — | Variability in flicker noise. | computed: left out, `BSIM4mult_i` (`b4set.c`, `b4temp.c`) | none |
| `icvgs` | `icvgs` | `Option<f64>` | V | GS initial voltage. | option: the setup or the temperature update reads whether it is given; left out, `*(ckt->CKTrhs + BSIM4gNodeExt) - *(ckt->CKTrhs + BSIM4sNode)` | none |
| `icvds` | `icvds` | `Option<f64>` | V | DS initial voltage. | option: the setup or the temperature update reads whether it is given; left out, `*(ckt->CKTrhs + BSIM4dNode) - *(ckt->CKTrhs + BSIM4sNode)` | none |
| `icvbs` | `icvbs` | `Option<f64>` | V | BS initial voltage. | option: the setup or the temperature update reads whether it is given; left out, `*(ckt->CKTrhs + BSIM4bNode) - *(ckt->CKTrhs + BSIM4sNode)` | none |
| `cvchargemod` | `cvchargemod` | `i32 = 0` | — | Capacitance Charge model selector. | default | none |
| `capmod` | `capmod` | `i32 = 2` | — | Capacitance model selector. | default | none |
| `diomod` | `diomod` | `i32 = 1` | — | Diode IV model selector. | default | none |
| `rdsmod` | `rdsmod` | `i32 = 0` | — | Bias-dependent S/D resistance model selector. | default | none |
| `mobmod` | `mobmod` | `i32 = 0` | — | Mobility model selector. | default | none |
| `permod` | `permod` | `i32 = 1` | — | Pd and Ps model selector. | default | none |
| `fnoimod` | `fnoimod` | `i32 = 1` | — | Flicker noise model selector. | default | none |
| `tnoimod` | `tnoimod` | `i32 = 0` | — | Thermal noise model selector. | default | none |
| `mtrlmod` | `mtrlmod` | `i32 = 0` | — | Parameter for non-silicon substrate or metal gate selector. | default | none |
| `mtrlcompatmod` | `mtrlcompatmod` | `i32 = 0` | — | New Material Mod backward compatibility selector. | default | none |
| `igcmod` | `igcmod` | `i32 = 0` | — | Gate-to-channel Ig model selector. | default | none |
| `igbmod` | `igbmod` | `i32 = 0` | — | Gate-to-body Ig model selector. | default | none |
| `tempmod` | `tempmod` | `i32 = 0` | — | Temperature model selector. | default | none |
| `gidlmod` | `gidlmod` | `i32 = 0` | — | Parameter for GIDL selector. | default | none |
| `paramchk` | `paramchk` | `i32 = 1` | — | Model parameter checking selector. | default | none |
| `binunit` | `binunit` | `i32 = 1` | — | Bin unit selector. | default | none |
| `eot` | `eot` | `Option<f64>` | m | Equivalent gate oxide thickness in meters. | option: the setup or the temperature update reads whether it is given; left out, `15.0e-10` | `eot > 0` (`b4check.c` 95: fatal) |
| `vddeot` | `vddeot` | `Option<f64>` | V | Voltage for extraction of Equivalent gate oxide thickness. | computed: left out, `(BSIM4type == NMOS) ? 1.5 : -1.5` (`b4set.c`, `b4temp.c`) | none |
| `tempeot` | `tempeot` | `f64 = 300.15` | K | Temperature for extraction of EOT. | default | `tempeot > 0` (`b4check.c` 100: fatal) |
| `leffeot` | `leffeot` | `f64 = 1.0` | m | Effective length for extraction of EOT. | default | none |
| `weffeot` | `weffeot` | `f64 = 10.0` | m | Effective width for extraction of EOT. | default | none |
| `ados` | `ados` | `f64 = 1.0` | — | Charge centroid parameter. | default | none |
| `bdos` | `bdos` | `f64 = 1.0` | — | Charge centroid parameter. | default | none |
| `toxe` | `toxe` | `Option<f64>` | m | Electrical gate oxide thickness in meters. | option: the setup or the temperature update reads whether it is given; left out, `30.0e-10` | none |
| `toxp` | `toxp` | `Option<f64>` | m | Physical gate oxide thickness in meters. | option: the setup or the temperature update reads whether it is given; left out, `BSIM4toxe` | none |
| `toxm` | `toxm` | `Option<f64>` | m | Gate oxide thickness at which parameters are extracted. | option: the setup or the temperature update reads whether it is given; left out, `BSIM4toxe` | none |
| `toxref` | `toxref` | `f64 = 3e-9` | m | Target tox value. | default | `toxref > 0` (`b4check.c` 132: fatal) |
| `dtox` | `dtox` | `Option<f64>` | m | Defined as (toxe - toxp). | option: the setup or the temperature update reads whether it is given; left out, `0.0` | none |
| `epsrox` | `epsrox` | `f64 = 3.9` | — | Dielectric constant of the gate oxide relative to vacuum. | default | none |
| `cdsc` | `cdsc` | `f64 = 0.00024` | F/m^2 | Drain/Source and channel coupling capacitance. | default | none |
| `cdscb` | `cdscb` | `f64 = 0.0` | F/(V m^2) | Body-bias dependence of cdsc. | default | none |
| `cdscd` | `cdscd` | `f64 = 0.0` | F/(V m^2) | Drain-bias dependence of cdsc. | default | none |
| `cit` | `cit` | `f64 = 0.0` | F/m^2 | Interface state capacitance. | default | none |
| `nfactor` | `nfactor` | `f64 = 1.0` | — | Subthreshold swing Coefficient. | default | none |
| `xj` | `xj` | `f64 = 1.5e-7` | m | Junction depth in meters. | default | none |
| `vsat` | `vsat` | `f64 = 80000.0` | m/s | Saturation velocity at tnom. | default | none |
| `at` | `at` | `f64 = 33000.0` | m/s | Temperature coefficient of vsat. | default | none |
| `a0` | `a0` | `f64 = 1.0` | — | Non-uniform depletion width effect coefficient. | default | none |
| `ags` | `ags` | `f64 = 0.0` | 1/V | Gate bias coefficient of Abulk. | default | none |
| `a1` | `a1` | `f64 = 0.0` | 1/V | Non-saturation effect coefficient. | default | none |
| `a2` | `a2` | `f64 = 1.0` | — | Non-saturation effect coefficient. | default | none |
| `keta` | `keta` | `f64 = -0.047` | 1/V | Body-bias coefficient of non-uniform depletion width effect. | default | none |
| `ketac` | `ketac` | `Option<f64>` | 1/V | Body-bias coefficient of non-uniform depletion width effect in dynamic evaluation. | computed: left out, `BSIM4keta` (`b4set.c`, `b4temp.c`) | none |
| `phig` | `phig` | `Option<f64>` | eV | Work function of gate. | option: the setup or the temperature update reads whether it is given; left out, `4.05` | none |
| `epsrgate` | `epsrgate` | `f64 = 11.7` | — | Dielectric constant of gate relative to vacuum. | default | `epsrgate >= 0` (`b4check.c` 105: fatal) |
| `easub` | `easub` | `f64 = 4.05` | eV | Electron affinity of substrate. | default | `easub >= 0` (`b4check.c` 115: fatal) |
| `epsrsub` | `epsrsub` | `f64 = 11.7` | — | Dielectric constant of substrate relative to vacuum. | default | `epsrsub >= 0` (`b4check.c` 110: fatal) |
| `ni0sub` | `ni0sub` | `f64 = 14500000000.0` | 1/cm^3 | Intrinsic carrier concentration of substrate at 300.15K. | default | `ni0sub > 0` (`b4check.c` 120: fatal) |
| `bg0sub` | `bg0sub` | `f64 = 1.16` | eV | Band-gap of substrate at T=0K. | default | none |
| `tbgasub` | `tbgasub` | `f64 = 0.000702` | eV/K | First parameter of band-gap change due to temperature. | default | none |
| `tbgbsub` | `tbgbsub` | `f64 = 1108.0` | K | Second parameter of band-gap change due to temperature. | default | none |
| `nsub` | `nsub` | `Option<f64>` | 1/cm^3 | Substrate doping concentration. | option: the setup or the temperature update reads whether it is given; left out, `6.0e16` | none |
| `ndep` | `ndep` | `Option<f64>` | 1/cm^3 | Channel doping concentration at the depletion edge. | option: the setup or the temperature update reads whether it is given; left out, `1.7e17` | none |
| `nsd` | `nsd` | `f64 = 1e20` | 1/cm^3 | S/D doping concentration. | default | none |
| `phin` | `phin` | `f64 = 0.0` | V | Adjusting parameter for surface potential due to non-uniform vertical doping. | default | none |
| `ngate` | `ngate` | `f64 = 0.0` | 1/cm^3 | Poly-gate doping concentration. | default | none |
| `gamma1` | `gamma1` | `Option<f64>` | V^0.5 | Vth body coefficient. | option: the setup or the temperature update reads whether it is given; left out, `0.0` | none |
| `gamma2` | `gamma2` | `Option<f64>` | V^0.5 | Vth body coefficient. | option: the setup or the temperature update reads whether it is given; left out, `0.0` | none |
| `vbx` | `vbx` | `Option<f64>` | V | Vth transition body Voltage. | option: the setup or the temperature update reads whether it is given; left out, `0.0` | none |
| `vbm` | `vbm` | `f64 = -3.0` | V | Maximum body voltage. | default | none |
| `xt` | `xt` | `Option<f64>` | m | Doping depth. | option: the setup or the temperature update reads whether it is given; left out, `1.55e-7` | none |
| `k1` | `k1` | `Option<f64>` | V^0.5 | Bulk effect coefficient 1. | option: the setup or the temperature update reads whether it is given | none |
| `kt1` | `kt1` | `f64 = -0.11` | V | Temperature coefficient of Vth. | default | none |
| `kt1l` | `kt1l` | `f64 = 0.0` | V m | Temperature coefficient of Vth. | default | none |
| `kt2` | `kt2` | `f64 = 0.022` | — | Body-coefficient of kt1. | default | none |
| `k2` | `k2` | `Option<f64>` | — | Bulk effect coefficient 2. | option: the setup or the temperature update reads whether it is given | none |
| `k3` | `k3` | `f64 = 80.0` | — | Narrow width effect coefficient. | default | none |
| `k3b` | `k3b` | `f64 = 0.0` | 1/V | Body effect coefficient of k3. | default | none |
| `w0` | `w0` | `f64 = 2.5e-6` | m | Narrow width effect parameter. | default | none |
| `dvtp0` | `dvtp0` | `f64 = 0.0` | m | First parameter for Vth shift due to pocket. | default | none |
| `dvtp1` | `dvtp1` | `f64 = 0.0` | 1/V | Second parameter for Vth shift due to pocket. | default | none |
| `dvtp2` | `dvtp2` | `f64 = 0.0` | V m^dvtp3 | 3rd parameter for Vth shift due to pocket. | default | none |
| `dvtp3` | `dvtp3` | `f64 = 0.0` | — | 4th parameter for Vth shift due to pocket. | default | none |
| `dvtp4` | `dvtp4` | `f64 = 0.0` | 1/V | 5th parameter for Vth shift due to pocket. | default | none |
| `dvtp5` | `dvtp5` | `f64 = 0.0` | V | 6th parameter for Vth shift due to pocket. | default | none |
| `lpe0` | `lpe0` | `f64 = 1.74e-7` | m | Equivalent length of pocket region at zero bias. | default | none |
| `lpeb` | `lpeb` | `f64 = 0.0` | m | Equivalent length of pocket region accounting for body bias. | default | none |
| `dvt0` | `dvt0` | `f64 = 2.2` | — | Short channel effect coeff. 0. | default | none |
| `dvt1` | `dvt1` | `f64 = 0.53` | — | Short channel effect coeff. 1. | default | none |
| `dvt2` | `dvt2` | `f64 = -0.032` | 1/V | Short channel effect coeff. 2. | default | none |
| `dvt0w` | `dvt0w` | `f64 = 0.0` | 1/m | Narrow Width coeff. 0. | default | none |
| `dvt1w` | `dvt1w` | `f64 = 5300000.0` | 1/m | Narrow Width effect coeff. 1. | default | none |
| `dvt2w` | `dvt2w` | `f64 = -0.032` | 1/V | Narrow Width effect coeff. 2. | default | none |
| `drout` | `drout` | `f64 = 0.56` | — | DIBL coefficient of output resistance. | default | none |
| `dsub` | `dsub` | `Option<f64>` | — | DIBL coefficient in the subthreshold region. | computed: left out, `BSIM4drout` (`b4set.c`, `b4temp.c`) | none |
| `vth0` | `vth0` | `Option<f64>` | V | Threshold voltage. | option: the setup or the temperature update reads whether it is given; left out, `(BSIM4type == NMOS) ? 0.7 : -0.7` | none |
| `ua` | `ua` | `Option<f64>` | m/V | Linear gate dependence of mobility. | option: the setup or the temperature update reads whether it is given; left out, `((BSIM4mobMod == 2)) ? 1.0e-15 : 1.0e-9` | none |
| `ua1` | `ua1` | `f64 = 1e-9` | m/V | Temperature coefficient of ua. | default | none |
| `ub` | `ub` | `f64 = 1e-19` | (m/V)^2 | Quadratic gate dependence of mobility. | default | none |
| `ub1` | `ub1` | `f64 = -1e-18` | (m/V)^2 | Temperature coefficient of ub. | default | none |
| `uc` | `uc` | `Option<f64>` | m/V^2 | Body-bias dependence of mobility. | option: the setup or the temperature update reads whether it is given; left out, `(BSIM4mobMod == 1) ? -0.0465 : -0.0465e-9` | none |
| `uc1` | `uc1` | `Option<f64>` | m/(V^2 K) | Temperature coefficient of uc. | option: the setup or the temperature update reads whether it is given; left out, `(BSIM4mobMod == 1) ? -0.056 : -0.056e-9` | none |
| `ud` | `ud` | `f64 = 0.0` | 1/m^2 | Coulomb scattering factor of mobility. | default | none |
| `ud1` | `ud1` | `f64 = 0.0` | 1/m^2 | Temperature coefficient of ud. | default | none |
| `up` | `up` | `f64 = 0.0` | 1/m^2 | Channel length linear factor of mobility. | default | none |
| `lp` | `lp` | `f64 = 1e-8` | m | Channel length exponential factor of mobility. | default | none |
| `u0` | `u0` | `Option<f64>` | m^2/(V s) | Low-field mobility at Tnom. | computed: left out, `(BSIM4type == NMOS) ? 0.067 : 0.025` (`b4set.c`, `b4temp.c`) | none |
| `eu` | `eu` | `Option<f64>` | — | Mobility exponent. | computed: left out, `(BSIM4type == NMOS) ? 1.67 : 1.0` (`b4set.c`, `b4temp.c`) | none |
| `ucs` | `ucs` | `Option<f64>` | — | Colombic scattering exponent. | computed: left out, `(BSIM4type == NMOS) ? 1.67 : 1.0` (`b4set.c`, `b4temp.c`) | none |
| `ute` | `ute` | `f64 = -1.5` | — | Temperature coefficient of mobility. | default | none |
| `ucste` | `ucste` | `f64 = -0.004775` | 1/K | Temperature coefficient of colombic mobility. | default | none |
| `voff` | `voff` | `f64 = -0.08` | V | Threshold voltage offset. | default | none |
| `minv` | `minv` | `f64 = 0.0` | — | Fitting parameter for moderate inversion in Vgsteff. | default | none |
| `minvcv` | `minvcv` | `f64 = 0.0` | — | Fitting parameter for moderate inversion in Vgsteffcv. | default | none |
| `voffl` | `voffl` | `f64 = 0.0` | V m | Length dependence parameter for Vth offset. | default | none |
| `voffcvl` | `voffcvl` | `f64 = 0.0` | V m | Length dependence parameter for Vth offset in CV. | default | none |
| `tnom` | `tnom` | `f64 = 27.0` | °C | Parameter measurement temperature. | computed (ngspice: the run's nominal temperature, design 3.4 rule 6) | none |
| `cgso` | `cgso` | `Option<f64>` | F/m | Gate-source overlap capacitance per width. | option (resolved by hand: see Decisions taken) | none |
| `cgdo` | `cgdo` | `Option<f64>` | F/m | Gate-drain overlap capacitance per width. | option (resolved by hand: see Decisions taken) | none |
| `cgbo` | `cgbo` | `Option<f64>` | F/m | Gate-bulk overlap capacitance per length. | computed: left out, `2.0 * BSIM4dwc * BSIM4coxe` (`b4set.c`, `b4temp.c`) | none |
| `xpart` | `xpart` | `f64 = 0.0` | — | Channel charge partitioning. | default | none |
| `delta` | `delta` | `f64 = 0.01` | V | Effective Vds parameter. | default | none |
| `rsh` | `rsh` | `f64 = 0.0` | Ω/□ | Source-drain sheet resistance. | default | none |
| `rdsw` | `rdsw` | `f64 = 200.0` | Ω µm^wr | Source-drain resistance per width. | default | none |
| `rdswmin` | `rdswmin` | `f64 = 0.0` | Ω µm^wr | Source-drain resistance per width at high Vg. | default | none |
| `rsw` | `rsw` | `f64 = 100.0` | Ω µm^wr | Source resistance per width. | default | none |
| `rdw` | `rdw` | `f64 = 100.0` | Ω µm^wr | Drain resistance per width. | default | none |
| `rdwmin` | `rdwmin` | `f64 = 0.0` | Ω µm^wr | Drain resistance per width at high Vg. | default | none |
| `rswmin` | `rswmin` | `f64 = 0.0` | Ω µm^wr | Source resistance per width at high Vg. | default | none |
| `prwg` | `prwg` | `f64 = 1.0` | 1/V | Gate-bias effect on parasitic resistance. | default | none |
| `prwb` | `prwb` | `f64 = 0.0` | 1/V^0.5 | Body-effect on parasitic resistance. | default | none |
| `prt` | `prt` | `f64 = 0.0` | Ω µm | Temperature coefficient of parasitic resistance. | default | none |
| `eta0` | `eta0` | `f64 = 0.08` | — | Subthreshold region DIBL coefficient. | default | none |
| `etab` | `etab` | `f64 = -0.07` | 1/V | Subthreshold region DIBL coefficient. | default | none |
| `pclm` | `pclm` | `f64 = 1.3` | — | Channel length modulation Coefficient. | default | none |
| `pdiblc1` | `pdiblc1` | `f64 = 0.39` | — | Drain-induced barrier lowering coefficient. | default | none |
| `pdiblc2` | `pdiblc2` | `f64 = 0.0086` | — | Drain-induced barrier lowering coefficient. | default | none |
| `pdiblcb` | `pdiblcb` | `f64 = 0.0` | 1/V | Body-effect on drain-induced barrier lowering. | default | none |
| `fprout` | `fprout` | `f64 = 0.0` | V/m^0.5 | Rout degradation coefficient for pocket devices. | default | none |
| `pdits` | `pdits` | `f64 = 0.0` | 1/V | Coefficient for drain-induced Vth shifts. | default | none |
| `pditsl` | `pditsl` | `f64 = 0.0` | 1/m | Length dependence of drain-induced Vth shifts. | default | `pditsl >= 0` (`b4check.c` 313: fatal) |
| `pditsd` | `pditsd` | `f64 = 0.0` | 1/V | Vds dependence of drain-induced Vth shifts. | default | none |
| `pscbe1` | `pscbe1` | `f64 = 424000000.0` | V/m | Substrate current body-effect coefficient. | default | none |
| `pscbe2` | `pscbe2` | `f64 = 1e-5` | m/V | Substrate current body-effect coefficient. | default | none |
| `pvag` | `pvag` | `f64 = 0.0` | — | Gate dependence of output resistance parameter. | default | none |
| `jss` | `jss` | `f64 = 0.0001` | A/m^2 | Bottom source junction reverse saturation current density. | default | none |
| `jsws` | `jsws` | `f64 = 0.0` | A/m | Isolation edge sidewall source junction reverse saturation current density. | default | none |
| `jswgs` | `jswgs` | `f64 = 0.0` | A/m | Gate edge source junction reverse saturation current density. | default | none |
| `pbs` | `pbs` | `f64 = 1.0` | V | Source junction built-in potential. | default | none |
| `njs` | `njs` | `f64 = 1.0` | — | Source junction emission coefficient. | default | none |
| `xtis` | `xtis` | `f64 = 3.0` | — | Source junction current temperature exponent. | default | none |
| `mjs` | `mjs` | `f64 = 0.5` | — | Source bottom junction capacitance grading coefficient. | default | none |
| `pbsws` | `pbsws` | `f64 = 1.0` | V | Source sidewall junction capacitance built in potential. | default | none |
| `mjsws` | `mjsws` | `f64 = 0.33` | — | Source sidewall junction capacitance grading coefficient. | default | none |
| `pbswgs` | `pbswgs` | `Option<f64>` | V | Source (gate side) sidewall junction capacitance built in potential. | computed: left out, `BSIM4SsidewallJctPotential` (`b4set.c`, `b4temp.c`) | none |
| `mjswgs` | `mjswgs` | `Option<f64>` | — | Source (gate side) sidewall junction capacitance grading coefficient. | computed: left out, `BSIM4SbulkJctSideGradingCoeff` (`b4set.c`, `b4temp.c`) | none |
| `cjs` | `cjs` | `f64 = 0.0005` | F/m^2 | Source bottom junction capacitance per unit area. | default | none |
| `cjsws` | `cjsws` | `f64 = 5e-10` | F/m | Source sidewall junction capacitance per unit periphery. | default | none |
| `cjswgs` | `cjswgs` | `Option<f64>` | F/m | Source (gate side) sidewall junction capacitance per unit width. | computed: left out, `BSIM4SunitLengthSidewallJctCap` (`b4set.c`, `b4temp.c`) | none |
| `jsd` | `jsd` | `Option<f64>` | A/m^2 | Bottom drain junction reverse saturation current density. | computed: left out, `BSIM4SjctSatCurDensity` (`b4set.c`, `b4temp.c`) | none |
| `jswd` | `jswd` | `Option<f64>` | A/m | Isolation edge sidewall drain junction reverse saturation current density. | computed: left out, `BSIM4SjctSidewallSatCurDensity` (`b4set.c`, `b4temp.c`) | none |
| `jswgd` | `jswgd` | `Option<f64>` | A/m | Gate edge drain junction reverse saturation current density. | computed: left out, `BSIM4SjctGateSidewallSatCurDensity` (`b4set.c`, `b4temp.c`) | none |
| `pbd` | `pbd` | `Option<f64>` | V | Drain junction built-in potential. | computed: left out, `BSIM4SbulkJctPotential` (`b4set.c`, `b4temp.c`) | none |
| `njd` | `njd` | `Option<f64>` | — | Drain junction emission coefficient. | computed: left out, `BSIM4SjctEmissionCoeff` (`b4set.c`, `b4temp.c`) | none |
| `xtid` | `xtid` | `Option<f64>` | — | Drainjunction current temperature exponent. | computed: left out, `BSIM4SjctTempExponent` (`b4set.c`, `b4temp.c`) | none |
| `mjd` | `mjd` | `Option<f64>` | — | Drain bottom junction capacitance grading coefficient. | computed: left out, `BSIM4SbulkJctBotGradingCoeff` (`b4set.c`, `b4temp.c`) | none |
| `pbswd` | `pbswd` | `Option<f64>` | V | Drain sidewall junction capacitance built in potential. | computed: left out, `BSIM4SsidewallJctPotential` (`b4set.c`, `b4temp.c`) | none |
| `mjswd` | `mjswd` | `Option<f64>` | — | Drain sidewall junction capacitance grading coefficient. | computed: left out, `BSIM4SbulkJctSideGradingCoeff` (`b4set.c`, `b4temp.c`) | none |
| `pbswgd` | `pbswgd` | `Option<f64>` | V | Drain (gate side) sidewall junction capacitance built in potential. | computed: left out, `BSIM4SGatesidewallJctPotential` (`b4set.c`, `b4temp.c`) | none |
| `mjswgd` | `mjswgd` | `Option<f64>` | — | Drain (gate side) sidewall junction capacitance grading coefficient. | computed: left out, `BSIM4SbulkJctGateSideGradingCoeff` (`b4set.c`, `b4temp.c`) | none |
| `cjd` | `cjd` | `Option<f64>` | F/m^2 | Drain bottom junction capacitance per unit area. | computed: left out, `BSIM4SunitAreaJctCap` (`b4set.c`, `b4temp.c`) | none |
| `cjswd` | `cjswd` | `Option<f64>` | F/m | Drain sidewall junction capacitance per unit periphery. | computed: left out, `BSIM4SunitLengthSidewallJctCap` (`b4set.c`, `b4temp.c`) | none |
| `cjswgd` | `cjswgd` | `Option<f64>` | F/m | Drain (gate side) sidewall junction capacitance per unit width. | computed: left out, `BSIM4SunitLengthGateSidewallJctCap` (`b4set.c`, `b4temp.c`) | none |
| `vfbcv` | `vfbcv` | `f64 = -1.0` | V | Flat Band Voltage parameter for capmod=0 only. | default | none |
| `vfb` | `vfb` | `Option<f64>` | V | Flat Band Voltage. | option: the setup or the temperature update reads whether it is given; left out, `-1.0` | none |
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
| `dmcg` | `dmcg` | `f64 = 0.0` | m | Distance of Mid-Contact to Gate edge. | default | none |
| `dmci` | `dmci` | `Option<f64>` | m | Distance of Mid-Contact to Isolation. | computed: left out, `BSIM4dmcg` (`b4set.c`, `b4temp.c`) | none |
| `dmdg` | `dmdg` | `f64 = 0.0` | m | Distance of Mid-Diffusion to Gate edge. | default | none |
| `dmcgt` | `dmcgt` | `f64 = 0.0` | m | Distance of Mid-Contact to Gate edge in Test structures. | default | none |
| `xgl` | `xgl` | `f64 = 0.0` | m | Variation in Ldrawn. | default | none |
| `rshg` | `rshg` | `f64 = 0.1` | Ω/□ | Gate sheet resistance. | default | none |
| `xrcrg1` | `xrcrg1` | `f64 = 12.0` | — | First fitting parameter the bias-dependent Rg. | default | none |
| `xrcrg2` | `xrcrg2` | `f64 = 1.0` | — | Second fitting parameter the bias-dependent Rg. | default | none |
| `lambda` | `lambda` | `Option<f64>` | — | Velocity overshoot parameter. | option: the setup or the temperature update reads whether it is given; left out, `0.0` | none |
| `vtl` | `vtl` | `Option<f64>` | m/s | Thermal velocity. | option: the setup or the temperature update reads whether it is given; left out, `2.0e5` | none |
| `lc` | `lc` | `f64 = 5e-9` | m | Back scattering parameter. | default | none |
| `xn` | `xn` | `f64 = 3.0` | — | Back scattering parameter. | default | none |
| `vfbsdoff` | `vfbsdoff` | `f64 = 0.0` | V | S/D flatband voltage offset. | default | none |
| `tvfbsdoff` | `tvfbsdoff` | `f64 = 0.0` | 1/K | Temperature parameter for vfbsdoff. | default | none |
| `tvoff` | `tvoff` | `f64 = 0.0` | 1/K | Temperature parameter for voff. | default | none |
| `tnfactor` | `tnfactor` | `f64 = 0.0` | — | Temperature parameter for nfactor. | default | none |
| `teta0` | `teta0` | `f64 = 0.0` | — | Temperature parameter for eta0. | default | none |
| `tvoffcv` | `tvoffcv` | `f64 = 0.0` | 1/K | Temperature parameter for tvoffcv. | default | none |
| `lintnoi` | `lintnoi` | `f64 = 0.0` | m | Lint offset for noise calculation. | default | none |
| `lint` | `lint` | `f64 = 0.0` | m | Length reduction parameter. | default | none |
| `ll` | `ll` | `f64 = 0.0` | m^(lln+1) | Length reduction parameter. | default | none |
| `llc` | `llc` | `Option<f64>` | m^(lln+1) | Length reduction parameter for CV. | computed: left out, `BSIM4Ll` (`b4set.c`, `b4temp.c`) | none |
| `lln` | `lln` | `f64 = 1.0` | — | Length reduction parameter. | default | none |
| `lw` | `lw` | `f64 = 0.0` | m^(lwn+1) | Length reduction parameter. | default | none |
| `lwc` | `lwc` | `Option<f64>` | m^(lwn+1) | Length reduction parameter for CV. | computed: left out, `BSIM4Lw` (`b4set.c`, `b4temp.c`) | none |
| `lwn` | `lwn` | `f64 = 1.0` | — | Length reduction parameter. | default | none |
| `lwl` | `lwl` | `f64 = 0.0` | m^(lwn+lln+1) | Length reduction parameter. | default | none |
| `lwlc` | `lwlc` | `Option<f64>` | m^(lwn+lln+1) | Length reduction parameter for CV. | computed: left out, `BSIM4Lwl` (`b4set.c`, `b4temp.c`) | none |
| `lmin` | `lmin` | `f64 = 0.0` | m | Minimum length for the model. | default | none |
| `lmax` | `lmax` | `f64 = 1.0` | m | Maximum length for the model. | default | none |
| `wr` | `wr` | `f64 = 1.0` | — | Width dependence of rds. | default | none |
| `wint` | `wint` | `f64 = 0.0` | m | Width reduction parameter. | default | none |
| `dwg` | `dwg` | `f64 = 0.0` | m/V | Width reduction parameter. | default | none |
| `dwb` | `dwb` | `f64 = 0.0` | m/V^0.5 | Width reduction parameter. | default | none |
| `wl` | `wl` | `f64 = 0.0` | m^(wln+1) | Width reduction parameter. | default | none |
| `wlc` | `wlc` | `Option<f64>` | m^(wln+1) | Width reduction parameter for CV. | computed: left out, `BSIM4Wl` (`b4set.c`, `b4temp.c`) | none |
| `wln` | `wln` | `f64 = 1.0` | — | Width reduction parameter. | default | none |
| `ww` | `ww` | `f64 = 0.0` | m^(wwn+1) | Width reduction parameter. | default | none |
| `wwc` | `wwc` | `Option<f64>` | m^(wwn+1) | Width reduction parameter for CV. | computed: left out, `BSIM4Ww` (`b4set.c`, `b4temp.c`) | none |
| `wwn` | `wwn` | `f64 = 1.0` | — | Width reduction parameter. | default | none |
| `wwl` | `wwl` | `f64 = 0.0` | m^(wwn+wln+1) | Width reduction parameter. | default | none |
| `wwlc` | `wwlc` | `Option<f64>` | m^(wwn+wln+1) | Width reduction parameter for CV. | computed: left out, `BSIM4Wwl` (`b4set.c`, `b4temp.c`) | none |
| `wmin` | `wmin` | `f64 = 0.0` | m | Minimum width for the model. | default | none |
| `wmax` | `wmax` | `f64 = 1.0` | m | Maximum width for the model. | default | none |
| `b0` | `b0` | `f64 = 0.0` | m | Abulk narrow width parameter. | default | none |
| `b1` | `b1` | `f64 = 0.0` | m | Abulk narrow width parameter. | default | none |
| `cgsl` | `cgsl` | `f64 = 0.0` | F/m | New C-V model parameter. | default | none |
| `cgdl` | `cgdl` | `f64 = 0.0` | F/m | New C-V model parameter. | default | none |
| `ckappas` | `ckappas` | `f64 = 0.6` | V | S/G overlap C-V parameter. | default | none |
| `ckappad` | `ckappad` | `Option<f64>` | V | D/G overlap C-V parameter. | computed: left out, `BSIM4ckappas` (`b4set.c`, `b4temp.c`) | none |
| `cf` | `cf` | `Option<f64>` | F/m | Fringe capacitance parameter. | computed: left out, `2.0 * epsrox * EPS0 / PI * log(1.0 + 0.4e-6 /toxe)` (`b4set.c`, `b4temp.c`) | none |
| `clc` | `clc` | `f64 = 1e-7` | m | Vdsat parameter for C-V model. | default | none |
| `cle` | `cle` | `f64 = 0.6` | — | Vdsat parameter for C-V model. | default | none |
| `dwc` | `dwc` | `Option<f64>` | m | Delta W for C-V model. | computed: left out, `BSIM4Wint` (`b4set.c`, `b4temp.c`) | none |
| `dlc` | `dlc` | `Option<f64>` | m | Delta L for C-V model. | option: the setup or the temperature update reads whether it is given; left out, `BSIM4Lint` | none |
| `xw` | `xw` | `f64 = 0.0` | m | W offset for channel width due to mask/etch effect. | default | none |
| `xl` | `xl` | `f64 = 0.0` | m | L offset for channel length due to mask/etch effect. | default | none |
| `dlcig` | `dlcig` | `Option<f64>` | m | Delta L for Ig model. | option: the setup or the temperature update reads whether it is given; left out, `BSIM4Lint` | none |
| `dlcigd` | `dlcigd` | `Option<f64>` | m | Delta L for Ig model drain side. | option (resolved by hand: see Decisions taken) | none |
| `dwj` | `dwj` | `Option<f64>` | m | Delta W for S/D junctions. | computed: left out, `BSIM4dwc` (`b4set.c`, `b4temp.c`) | none |
| `alpha0` | `alpha0` | `f64 = 0.0` | A m/V | Substrate current model parameter. | default | none |
| `alpha1` | `alpha1` | `f64 = 0.0` | A/V | Substrate current model parameter. | default | none |
| `beta0` | `beta0` | `f64 = 0.0` | V | Substrate current model parameter. | default | none |
| `agidl` | `agidl` | `f64 = 0.0` | 1/Ω | Pre-exponential constant for GIDL. | default | none |
| `bgidl` | `bgidl` | `f64 = 2300000000.0` | V/m | Exponential constant for GIDL. | default | none |
| `cgidl` | `cgidl` | `f64 = 0.5` | V^3 | Parameter for body-bias dependence of GIDL. | default | none |
| `rgidl` | `rgidl` | `f64 = 1.0` | — | GIDL vg parameter. | default | none |
| `kgidl` | `kgidl` | `f64 = 0.0` | V | GIDL vb parameter. | default | none |
| `fgidl` | `fgidl` | `f64 = 1.0` | V | GIDL vb parameter. | default | none |
| `egidl` | `egidl` | `f64 = 0.8` | V | Fitting parameter for Bandbending. | default | none |
| `agisl` | `agisl` | `Option<f64>` | 1/Ω | Pre-exponential constant for GISL. | computed: left out, `BSIM4agidl` (`b4set.c`, `b4temp.c`) | none |
| `bgisl` | `bgisl` | `Option<f64>` | V/m | Exponential constant for GISL. | computed: left out, `BSIM4bgidl` (`b4set.c`, `b4temp.c`) | none |
| `cgisl` | `cgisl` | `Option<f64>` | V^3 | Parameter for body-bias dependence of GISL. | computed: left out, `BSIM4cgidl` (`b4set.c`, `b4temp.c`) | none |
| `rgisl` | `rgisl` | `Option<f64>` | — | GISL vg parameter. | computed: left out, `BSIM4rgidl` (`b4set.c`, `b4temp.c`) | none |
| `kgisl` | `kgisl` | `Option<f64>` | V | GISL vb parameter. | computed: left out, `BSIM4kgidl` (`b4set.c`, `b4temp.c`) | none |
| `fgisl` | `fgisl` | `Option<f64>` | V | GISL vb parameter. | computed: left out, `BSIM4fgidl` (`b4set.c`, `b4temp.c`) | none |
| `egisl` | `egisl` | `Option<f64>` | V | Fitting parameter for Bandbending. | computed: left out, `BSIM4egidl` (`b4set.c`, `b4temp.c`) | none |
| `aigc` | `aigc` | `Option<f64>` | (F s^2/g)^0.5/m | Parameter for Igc. | computed: left out, `(BSIM4type == NMOS) ? 1.36e-2 : 9.80e-3` (`b4set.c`, `b4temp.c`) | none |
| `bigc` | `bigc` | `Option<f64>` | (F s^2/g)^0.5/(m V) | Parameter for Igc. | computed: left out, `(BSIM4type == NMOS) ? 1.71e-3 : 7.59e-4` (`b4set.c`, `b4temp.c`) | none |
| `cigc` | `cigc` | `Option<f64>` | 1/V | Parameter for Igc. | computed: left out, `(BSIM4type == NMOS) ? 0.075 : 0.03` (`b4set.c`, `b4temp.c`) | none |
| `aigsd` | `aigsd` | `Option<f64>` | (F s^2/g)^0.5/m | Parameter for Igs,d. | option: the setup or the temperature update reads whether it is given | none |
| `bigsd` | `bigsd` | `Option<f64>` | (F s^2/g)^0.5/(m V) | Parameter for Igs,d. | option: the setup or the temperature update reads whether it is given | none |
| `cigsd` | `cigsd` | `Option<f64>` | 1/V | Parameter for Igs,d. | option: the setup or the temperature update reads whether it is given | none |
| `aigs` | `aigs` | `Option<f64>` | (F s^2/g)^0.5/m | Parameter for Igs. | option: the setup or the temperature update reads whether it is given; left out, `(BSIM4type == NMOS) ? 1.36e-2 : 9.80e-3` | none |
| `bigs` | `bigs` | `Option<f64>` | (F s^2/g)^0.5/(m V) | Parameter for Igs. | option: the setup or the temperature update reads whether it is given; left out, `(BSIM4type == NMOS) ? 1.71e-3 : 7.59e-4` | none |
| `cigs` | `cigs` | `Option<f64>` | 1/V | Parameter for Igs. | option: the setup or the temperature update reads whether it is given; left out, `(BSIM4type == NMOS) ? 0.075 : 0.03` | none |
| `aigd` | `aigd` | `Option<f64>` | (F s^2/g)^0.5/m | Parameter for Igd. | option: the setup or the temperature update reads whether it is given; left out, `(BSIM4type == NMOS) ? 1.36e-2 : 9.80e-3` | none |
| `bigd` | `bigd` | `Option<f64>` | (F s^2/g)^0.5/(m V) | Parameter for Igd. | option: the setup or the temperature update reads whether it is given; left out, `(BSIM4type == NMOS) ? 1.71e-3 : 7.59e-4` | none |
| `cigd` | `cigd` | `Option<f64>` | 1/V | Parameter for Igd. | option: the setup or the temperature update reads whether it is given; left out, `(BSIM4type == NMOS) ? 0.075 : 0.03` | none |
| `aigbacc` | `aigbacc` | `f64 = 0.0136` | (F s^2/g)^0.5/m | Parameter for Igb. | default | none |
| `bigbacc` | `bigbacc` | `f64 = 0.00171` | (F s^2/g)^0.5/(m V) | Parameter for Igb. | default | none |
| `cigbacc` | `cigbacc` | `f64 = 0.075` | 1/V | Parameter for Igb. | default | none |
| `aigbinv` | `aigbinv` | `f64 = 0.0111` | (F s^2/g)^0.5/m | Parameter for Igb. | default | none |
| `bigbinv` | `bigbinv` | `f64 = 0.000949` | (F s^2/g)^0.5/(m V) | Parameter for Igb. | default | none |
| `cigbinv` | `cigbinv` | `f64 = 0.006` | 1/V | Parameter for Igb. | default | none |
| `nigc` | `nigc` | `f64 = 1.0` | — | Parameter for Igc slope. | default | none |
| `nigbinv` | `nigbinv` | `f64 = 3.0` | — | Parameter for Igbinv slope. | default | none |
| `nigbacc` | `nigbacc` | `f64 = 1.0` | — | Parameter for Igbacc slope. | default | none |
| `ntox` | `ntox` | `f64 = 1.0` | — | Exponent for Tox ratio. | default | none |
| `eigbinv` | `eigbinv` | `f64 = 1.1` | V | Parameter for the Si bandgap for Igbinv. | default | none |
| `pigcd` | `pigcd` | `Option<f64>` | — | Parameter for Igc partition. | option: the setup or the temperature update reads whether it is given; left out, `1.0` | none |
| `poxedge` | `poxedge` | `f64 = 1.0` | — | Factor for the gate edge Tox. | default | none |
| `ijthdfwd` | `ijthdfwd` | `Option<f64>` | A | Forward drain diode forward limiting current. | computed: left out, `BSIM4ijthsfwd` (`b4set.c`, `b4temp.c`) | none |
| `ijthsfwd` | `ijthsfwd` | `f64 = 0.1` | A | Forward source diode forward limiting current. | default | none |
| `ijthdrev` | `ijthdrev` | `Option<f64>` | A | Reverse drain diode forward limiting current. | computed: left out, `BSIM4ijthsrev` (`b4set.c`, `b4temp.c`) | none |
| `ijthsrev` | `ijthsrev` | `f64 = 0.1` | A | Reverse source diode forward limiting current. | default | none |
| `xjbvd` | `xjbvd` | `Option<f64>` | — | Fitting parameter for drain diode breakdown current. | computed: left out, `BSIM4xjbvs` (`b4set.c`, `b4temp.c`) | none |
| `xjbvs` | `xjbvs` | `f64 = 1.0` | — | Fitting parameter for source diode breakdown current. | default | none |
| `bvd` | `bvd` | `Option<f64>` | V | Drain diode breakdown voltage. | computed: left out, `BSIM4bvs` (`b4set.c`, `b4temp.c`) | none |
| `bvs` | `bvs` | `f64 = 10.0` | V | Source diode breakdown voltage. | default | none |
| `jtss` | `jtss` | `f64 = 0.0` | A/m^2 | Source bottom trap-assisted saturation current density. | default | none |
| `jtsd` | `jtsd` | `Option<f64>` | A/m^2 | Drain bottom trap-assisted saturation current density. | computed: left out, `BSIM4jtss` (`b4set.c`, `b4temp.c`) | none |
| `jtssws` | `jtssws` | `f64 = 0.0` | A/m | Source STI sidewall trap-assisted saturation current density. | default | none |
| `jtsswd` | `jtsswd` | `Option<f64>` | A/m | Drain STI sidewall trap-assisted saturation current density. | computed: left out, `BSIM4jtssws` (`b4set.c`, `b4temp.c`) | none |
| `jtsswgs` | `jtsswgs` | `f64 = 0.0` | A/m | Source gate-edge sidewall trap-assisted saturation current density. | default | none |
| `jtsswgd` | `jtsswgd` | `Option<f64>` | A/m | Drain gate-edge sidewall trap-assisted saturation current density. | computed: left out, `BSIM4jtsswgs` (`b4set.c`, `b4temp.c`) | none |
| `jtweff` | `jtweff` | `f64 = 0.0` | m | TAT current width dependance. | default | none |
| `njts` | `njts` | `Option<f64>` | — | Non-ideality factor for bottom junction. | option: the setup or the temperature update reads whether it is given; left out, `20.0` | none |
| `njtssw` | `njtssw` | `Option<f64>` | — | Non-ideality factor for STI sidewall junction. | option: the setup or the temperature update reads whether it is given; left out, `20.0` | none |
| `njtsswg` | `njtsswg` | `Option<f64>` | — | Non-ideality factor for gate-edge sidewall junction. | option: the setup or the temperature update reads whether it is given; left out, `20.0` | none |
| `njtsd` | `njtsd` | `Option<f64>` | — | Non-ideality factor for bottom junction drain side. | option: the setup or the temperature update reads whether it is given | none |
| `njtsswd` | `njtsswd` | `Option<f64>` | — | Non-ideality factor for STI sidewall junction drain side. | option: the setup or the temperature update reads whether it is given | none |
| `njtsswgd` | `njtsswgd` | `Option<f64>` | — | Non-ideality factor for gate-edge sidewall junction drain side. | option: the setup or the temperature update reads whether it is given | none |
| `xtss` | `xtss` | `f64 = 0.02` | — | Power dependence of JTSS on temperature. | default | none |
| `xtsd` | `xtsd` | `Option<f64>` | — | Power dependence of JTSD on temperature. | computed: left out, `BSIM4xtss` (`b4set.c`, `b4temp.c`) | none |
| `xtssws` | `xtssws` | `f64 = 0.02` | — | Power dependence of JTSSWS on temperature. | default | none |
| `xtsswd` | `xtsswd` | `Option<f64>` | — | Power dependence of JTSSWD on temperature. | computed: left out, `BSIM4xtssws` (`b4set.c`, `b4temp.c`) | none |
| `xtsswgs` | `xtsswgs` | `f64 = 0.02` | — | Power dependence of JTSSWGS on temperature. | default | none |
| `xtsswgd` | `xtsswgd` | `Option<f64>` | — | Power dependence of JTSSWGD on temperature. | computed: left out, `BSIM4xtsswgs` (`b4set.c`, `b4temp.c`) | none |
| `tnjts` | `tnjts` | `Option<f64>` | — | Temperature coefficient for NJTS. | option: the setup or the temperature update reads whether it is given; left out, `0.0` | none |
| `tnjtssw` | `tnjtssw` | `Option<f64>` | — | Temperature coefficient for NJTSSW. | option: the setup or the temperature update reads whether it is given; left out, `0.0` | none |
| `tnjtsswg` | `tnjtsswg` | `Option<f64>` | — | Temperature coefficient for NJTSSWG. | option: the setup or the temperature update reads whether it is given; left out, `0.0` | none |
| `tnjtsd` | `tnjtsd` | `Option<f64>` | — | Temperature coefficient for NJTSD. | option (resolved by hand: see Decisions taken) | none |
| `tnjtsswd` | `tnjtsswd` | `Option<f64>` | — | Temperature coefficient for NJTSSWD. | option (resolved by hand: see Decisions taken) | none |
| `tnjtsswgd` | `tnjtsswgd` | `Option<f64>` | — | Temperature coefficient for NJTSSWGD. | option (resolved by hand: see Decisions taken) | none |
| `vtss` | `vtss` | `f64 = 10.0` | V | Source bottom trap-assisted voltage dependent parameter. | default | `vtss >= 0` (`b4check.c` 369: fatal) |
| `vtsd` | `vtsd` | `Option<f64>` | V | Drain bottom trap-assisted voltage dependent parameter. | computed: left out, `BSIM4vtss` (`b4set.c`, `b4temp.c`) | `vtsd >= 0`, left out `vtss` (`b4check.c` 375: fatal) |
| `vtssws` | `vtssws` | `f64 = 10.0` | V | Source STI sidewall trap-assisted voltage dependent parameter. | default | `vtssws >= 0` (`b4check.c` 381: fatal) |
| `vtsswd` | `vtsswd` | `Option<f64>` | V | Drain STI sidewall trap-assisted voltage dependent parameter. | computed: left out, `BSIM4vtssws` (`b4set.c`, `b4temp.c`) | `vtsswd >= 0`, left out `vtssws` (`b4check.c` 387: fatal) |
| `vtsswgs` | `vtsswgs` | `f64 = 10.0` | V | Source gate-edge sidewall trap-assisted voltage dependent parameter. | default | `vtsswgs >= 0` (`b4check.c` 393: fatal) |
| `vtsswgd` | `vtsswgd` | `Option<f64>` | V | Drain gate-edge sidewall trap-assisted voltage dependent parameter. | computed: left out, `BSIM4vtsswgs` (`b4set.c`, `b4temp.c`) | `vtsswgd >= 0`, left out `vtsswgs` (`b4check.c` 399: fatal) |
| `gbmin` | `gbmin` | `f64 = 1e-12` | S | Minimum body conductance. | default | none |
| `rbps0` | `rbps0` | `Option<f64>` | Ω | Body resistance RBPS scaling. | option: the setup or the temperature update reads whether it is given; left out, `50.0` | none |
| `rbpsl` | `rbpsl` | `f64 = 0.0` | — | Body resistance RBPS L scaling. | default | none |
| `rbpsw` | `rbpsw` | `f64 = 0.0` | — | Body resistance RBPS W scaling. | default | none |
| `rbpsnf` | `rbpsnf` | `f64 = 0.0` | — | Body resistance RBPS NF scaling. | default | none |
| `rbpd0` | `rbpd0` | `Option<f64>` | Ω | Body resistance RBPD scaling. | option: the setup or the temperature update reads whether it is given; left out, `50.0` | none |
| `rbpdl` | `rbpdl` | `f64 = 0.0` | — | Body resistance RBPD L scaling. | default | none |
| `rbpdw` | `rbpdw` | `f64 = 0.0` | — | Body resistance RBPD W scaling. | default | none |
| `rbpdnf` | `rbpdnf` | `f64 = 0.0` | — | Body resistance RBPD NF scaling. | default | none |
| `rbpbx0` | `rbpbx0` | `f64 = 100.0` | Ω | Body resistance RBPBX scaling. | default | none |
| `rbpbxl` | `rbpbxl` | `f64 = 0.0` | — | Body resistance RBPBX L scaling. | default | none |
| `rbpbxw` | `rbpbxw` | `f64 = 0.0` | — | Body resistance RBPBX W scaling. | default | none |
| `rbpbxnf` | `rbpbxnf` | `f64 = 0.0` | — | Body resistance RBPBX NF scaling. | default | none |
| `rbpby0` | `rbpby0` | `f64 = 100.0` | Ω | Body resistance RBPBY scaling. | default | none |
| `rbpbyl` | `rbpbyl` | `f64 = 0.0` | — | Body resistance RBPBY L scaling. | default | none |
| `rbpbyw` | `rbpbyw` | `f64 = 0.0` | — | Body resistance RBPBY W scaling. | default | none |
| `rbpbynf` | `rbpbynf` | `f64 = 0.0` | — | Body resistance RBPBY NF scaling. | default | none |
| `rbsbx0` | `rbsbx0` | `Option<f64>` | Ω | Body resistance RBSBX scaling. | option: the setup or the temperature update reads whether it is given; left out, `100.0` | none |
| `rbsby0` | `rbsby0` | `Option<f64>` | Ω | Body resistance RBSBY scaling. | option: the setup or the temperature update reads whether it is given; left out, `100.0` | with `paramchk` 1, `rbps0`, `rbpd0`, `rbpbx0`, `rbpby0`, `rbdbx0`, `rbdby0`, `rbsbx0`, `rbsby0` are positive (`b4check.c` 640-679: fatal); written on `rbsby0`, the last of them |
| `rbdbx0` | `rbdbx0` | `Option<f64>` | Ω | Body resistance RBDBX scaling. | option: the setup or the temperature update reads whether it is given; left out, `100.0` | none |
| `rbdby0` | `rbdby0` | `Option<f64>` | Ω | Body resistance RBDBY scaling. | option: the setup or the temperature update reads whether it is given; left out, `100.0` | none |
| `rbsdbxl` | `rbsdbxl` | `f64 = 0.0` | — | Body resistance RBSDBX L scaling. | default | none |
| `rbsdbxw` | `rbsdbxw` | `f64 = 0.0` | — | Body resistance RBSDBX W scaling. | default | none |
| `rbsdbxnf` | `rbsdbxnf` | `f64 = 0.0` | — | Body resistance RBSDBX NF scaling. | default | none |
| `rbsdbyl` | `rbsdbyl` | `f64 = 0.0` | — | Body resistance RBSDBY L scaling. | default | none |
| `rbsdbyw` | `rbsdbyw` | `f64 = 0.0` | — | Body resistance RBSDBY W scaling. | default | none |
| `rbsdbynf` | `rbsdbynf` | `f64 = 0.0` | — | Body resistance RBSDBY NF scaling. | default | none |
| `lcdsc` | `lcdsc` | `f64 = 0.0` | F/m^2 µm | Length dependence of cdsc. | default | none |
| `lcdscb` | `lcdscb` | `f64 = 0.0` | F/(V m^2) µm | Length dependence of cdscb. | default | none |
| `lcdscd` | `lcdscd` | `f64 = 0.0` | F/(V m^2) µm | Length dependence of cdscd. | default | none |
| `lcit` | `lcit` | `f64 = 0.0` | F/m^2 µm | Length dependence of cit. | default | none |
| `lnfactor` | `lnfactor` | `f64 = 0.0` | µm | Length dependence of nfactor. | default | none |
| `lxj` | `lxj` | `f64 = 0.0` | m µm | Length dependence of xj. | default | none |
| `lvsat` | `lvsat` | `f64 = 0.0` | m/s µm | Length dependence of vsat. | default | none |
| `lat` | `lat` | `f64 = 0.0` | m/s µm | Length dependence of at. | default | none |
| `la0` | `la0` | `f64 = 0.0` | µm | Length dependence of a0. | default | none |
| `lags` | `lags` | `f64 = 0.0` | 1/V µm | Length dependence of ags. | default | none |
| `la1` | `la1` | `f64 = 0.0` | 1/V µm | Length dependence of a1. | default | none |
| `la2` | `la2` | `f64 = 0.0` | µm | Length dependence of a2. | default | none |
| `lketa` | `lketa` | `f64 = 0.0` | 1/V µm | Length dependence of keta. | default | none |
| `lketac` | `lketac` | `Option<f64>` | 1/V µm | Length dependence of ketac. | computed: left out, `BSIM4lketa` (`b4set.c`, `b4temp.c`) | none |
| `lnsub` | `lnsub` | `f64 = 0.0` | 1/cm^3 µm | Length dependence of nsub. | default | none |
| `lndep` | `lndep` | `f64 = 0.0` | 1/cm^3 µm | Length dependence of ndep. | default | none |
| `lnsd` | `lnsd` | `f64 = 0.0` | 1/cm^3 µm | Length dependence of nsd. | default | none |
| `lphin` | `lphin` | `f64 = 0.0` | V µm | Length dependence of phin. | default | none |
| `lngate` | `lngate` | `f64 = 0.0` | 1/cm^3 µm | Length dependence of ngate. | default | none |
| `lgamma1` | `lgamma1` | `f64 = 0.0` | V^0.5 µm | Length dependence of gamma1. | default | none |
| `lgamma2` | `lgamma2` | `f64 = 0.0` | V^0.5 µm | Length dependence of gamma2. | default | none |
| `lvbx` | `lvbx` | `f64 = 0.0` | V µm | Length dependence of vbx. | default | none |
| `lvbm` | `lvbm` | `f64 = 0.0` | V µm | Length dependence of vbm. | default | none |
| `lxt` | `lxt` | `f64 = 0.0` | m µm | Length dependence of xt. | default | none |
| `lk1` | `lk1` | `f64 = 0.0` | V^0.5 µm | Length dependence of k1. | default | none |
| `lkt1` | `lkt1` | `f64 = 0.0` | V µm | Length dependence of kt1. | default | none |
| `lkt1l` | `lkt1l` | `f64 = 0.0` | V m µm | Length dependence of kt1l. | default | none |
| `lkt2` | `lkt2` | `f64 = 0.0` | µm | Length dependence of kt2. | default | none |
| `lk2` | `lk2` | `f64 = 0.0` | µm | Length dependence of k2. | default | none |
| `lk3` | `lk3` | `f64 = 0.0` | µm | Length dependence of k3. | default | none |
| `lk3b` | `lk3b` | `f64 = 0.0` | 1/V µm | Length dependence of k3b. | default | none |
| `lw0` | `lw0` | `f64 = 0.0` | m µm | Length dependence of w0. | default | none |
| `ldvtp0` | `ldvtp0` | `f64 = 0.0` | m µm | Length dependence of dvtp0. | default | none |
| `ldvtp1` | `ldvtp1` | `f64 = 0.0` | 1/V µm | Length dependence of dvtp1. | default | none |
| `ldvtp2` | `ldvtp2` | `f64 = 0.0` | V m^dvtp3 µm | Length dependence of dvtp2. | default | none |
| `ldvtp3` | `ldvtp3` | `f64 = 0.0` | µm | Length dependence of dvtp3. | default | none |
| `ldvtp4` | `ldvtp4` | `f64 = 0.0` | 1/V µm | Length dependence of dvtp4. | default | none |
| `ldvtp5` | `ldvtp5` | `f64 = 0.0` | V µm | Length dependence of dvtp5. | default | none |
| `llpe0` | `llpe0` | `f64 = 0.0` | m µm | Length dependence of lpe0. | default | none |
| `llpeb` | `llpeb` | `f64 = 0.0` | m µm | Length dependence of lpeb. | default | none |
| `ldvt0` | `ldvt0` | `f64 = 0.0` | µm | Length dependence of dvt0. | default | none |
| `ldvt1` | `ldvt1` | `f64 = 0.0` | µm | Length dependence of dvt1. | default | none |
| `ldvt2` | `ldvt2` | `f64 = 0.0` | 1/V µm | Length dependence of dvt2. | default | none |
| `ldvt0w` | `ldvt0w` | `f64 = 0.0` | 1/m µm | Length dependence of dvt0w. | default | none |
| `ldvt1w` | `ldvt1w` | `f64 = 0.0` | 1/m µm | Length dependence of dvt1w. | default | none |
| `ldvt2w` | `ldvt2w` | `f64 = 0.0` | 1/V µm | Length dependence of dvt2w. | default | none |
| `ldrout` | `ldrout` | `f64 = 0.0` | µm | Length dependence of drout. | default | none |
| `ldsub` | `ldsub` | `f64 = 0.0` | µm | Length dependence of dsub. | default | none |
| `lvth0` | `lvth0` | `f64 = 0.0` | V µm | Length dependence of vto. | default | none |
| `lua` | `lua` | `f64 = 0.0` | m/V µm | Length dependence of ua. | default | none |
| `lua1` | `lua1` | `f64 = 0.0` | m/V µm | Length dependence of ua1. | default | none |
| `lub` | `lub` | `f64 = 0.0` | (m/V)^2 µm | Length dependence of ub. | default | none |
| `lub1` | `lub1` | `f64 = 0.0` | (m/V)^2 µm | Length dependence of ub1. | default | none |
| `luc` | `luc` | `f64 = 0.0` | m/V^2 µm | Length dependence of uc. | default | none |
| `luc1` | `luc1` | `f64 = 0.0` | m/(V^2 K) µm | Length dependence of uc1. | default | none |
| `lud` | `lud` | `f64 = 0.0` | 1/m^2 µm | Length dependence of ud. | default | none |
| `lud1` | `lud1` | `f64 = 0.0` | 1/m^2 µm | Length dependence of ud1. | default | none |
| `lup` | `lup` | `f64 = 0.0` | 1/m^2 µm | Length dependence of up. | default | none |
| `llp` | `llp` | `f64 = 0.0` | m µm | Length dependence of lp. | default | none |
| `lu0` | `lu0` | `f64 = 0.0` | m^2/(V s) µm | Length dependence of u0. | default | none |
| `lute` | `lute` | `f64 = 0.0` | µm | Length dependence of ute. | default | none |
| `lucste` | `lucste` | `f64 = 0.0` | 1/K µm | Length dependence of ucste. | default | none |
| `lvoff` | `lvoff` | `f64 = 0.0` | V µm | Length dependence of voff. | default | none |
| `lminv` | `lminv` | `f64 = 0.0` | µm | Length dependence of minv. | default | none |
| `lminvcv` | `lminvcv` | `f64 = 0.0` | µm | Length dependence of minvcv. | default | none |
| `ldelta` | `ldelta` | `f64 = 0.0` | V µm | Length dependence of delta. | default | none |
| `lrdsw` | `lrdsw` | `f64 = 0.0` | Ω µm^wr µm | Length dependence of rdsw. | default | none |
| `lrsw` | `lrsw` | `f64 = 0.0` | Ω µm^wr µm | Length dependence of rsw. | default | none |
| `lrdw` | `lrdw` | `f64 = 0.0` | Ω µm^wr µm | Length dependence of rdw. | default | none |
| `lprwg` | `lprwg` | `f64 = 0.0` | 1/V µm | Length dependence of prwg. | default | none |
| `lprwb` | `lprwb` | `f64 = 0.0` | 1/V^0.5 µm | Length dependence of prwb. | default | none |
| `lprt` | `lprt` | `f64 = 0.0` | Ω µm µm | Length dependence of prt. | default | none |
| `leta0` | `leta0` | `f64 = 0.0` | µm | Length dependence of eta0. | default | none |
| `letab` | `letab` | `f64 = -0.0` | 1/V µm | Length dependence of etab. | default | none |
| `lpclm` | `lpclm` | `f64 = 0.0` | µm | Length dependence of pclm. | default | none |
| `lpdiblc1` | `lpdiblc1` | `f64 = 0.0` | µm | Length dependence of pdiblc1. | default | none |
| `lpdiblc2` | `lpdiblc2` | `f64 = 0.0` | µm | Length dependence of pdiblc2. | default | none |
| `lpdiblcb` | `lpdiblcb` | `f64 = 0.0` | 1/V µm | Length dependence of pdiblcb. | default | none |
| `lfprout` | `lfprout` | `f64 = 0.0` | V/m^0.5 µm | Length dependence of pdiblcb. | default | none |
| `lpdits` | `lpdits` | `f64 = 0.0` | 1/V µm | Length dependence of pdits. | default | none |
| `lpditsd` | `lpditsd` | `f64 = 0.0` | 1/V µm | Length dependence of pditsd. | default | none |
| `lpscbe1` | `lpscbe1` | `f64 = 0.0` | V/m µm | Length dependence of pscbe1. | default | none |
| `lpscbe2` | `lpscbe2` | `f64 = 0.0` | m/V µm | Length dependence of pscbe2. | default | none |
| `lpvag` | `lpvag` | `f64 = 0.0` | µm | Length dependence of pvag. | default | none |
| `lwr` | `lwr` | `f64 = 0.0` | µm | Length dependence of wr. | default | none |
| `ldwg` | `ldwg` | `f64 = 0.0` | m/V µm | Length dependence of dwg. | default | none |
| `ldwb` | `ldwb` | `f64 = 0.0` | m/V^0.5 µm | Length dependence of dwb. | default | none |
| `lb0` | `lb0` | `f64 = 0.0` | m µm | Length dependence of b0. | default | none |
| `lb1` | `lb1` | `f64 = 0.0` | m µm | Length dependence of b1. | default | none |
| `lcgsl` | `lcgsl` | `f64 = 0.0` | F/m µm | Length dependence of cgsl. | default | none |
| `lcgdl` | `lcgdl` | `f64 = 0.0` | F/m µm | Length dependence of cgdl. | default | none |
| `lckappas` | `lckappas` | `f64 = 0.0` | V µm | Length dependence of ckappas. | default | none |
| `lckappad` | `lckappad` | `f64 = 0.0` | V µm | Length dependence of ckappad. | default | none |
| `lcf` | `lcf` | `f64 = 0.0` | F/m µm | Length dependence of cf. | default | none |
| `lclc` | `lclc` | `f64 = 0.0` | m µm | Length dependence of clc. | default | none |
| `lcle` | `lcle` | `f64 = 0.0` | µm | Length dependence of cle. | default | none |
| `lalpha0` | `lalpha0` | `f64 = 0.0` | A m/V µm | Length dependence of alpha0. | default | none |
| `lalpha1` | `lalpha1` | `f64 = 0.0` | A/V µm | Length dependence of alpha1. | default | none |
| `lbeta0` | `lbeta0` | `f64 = 0.0` | V µm | Length dependence of beta0. | default | none |
| `lagidl` | `lagidl` | `f64 = 0.0` | 1/Ω µm | Length dependence of agidl. | default | none |
| `lbgidl` | `lbgidl` | `f64 = 0.0` | V/m µm | Length dependence of bgidl. | default | none |
| `lcgidl` | `lcgidl` | `f64 = 0.0` | V^3 µm | Length dependence of cgidl. | default | none |
| `lrgidl` | `lrgidl` | `f64 = 0.0` | µm | Length dependence of rgidl. | default | none |
| `lkgidl` | `lkgidl` | `f64 = 0.0` | V µm | Length dependence of kgidl. | default | none |
| `lfgidl` | `lfgidl` | `f64 = 0.0` | V µm | Length dependence of fgidl. | default | none |
| `legidl` | `legidl` | `f64 = 0.0` | V µm | Length dependence of egidl. | default | none |
| `lagisl` | `lagisl` | `Option<f64>` | 1/Ω µm | Length dependence of agisl. | computed: left out, `BSIM4lagidl` (`b4set.c`, `b4temp.c`) | none |
| `lbgisl` | `lbgisl` | `Option<f64>` | V/m µm | Length dependence of bgisl. | computed: left out, `BSIM4lbgidl` (`b4set.c`, `b4temp.c`) | none |
| `lcgisl` | `lcgisl` | `Option<f64>` | V^3 µm | Length dependence of cgisl. | computed: left out, `BSIM4lcgidl` (`b4set.c`, `b4temp.c`) | none |
| `lrgisl` | `lrgisl` | `Option<f64>` | µm | Length dependence of rgisl. | computed: left out, `BSIM4lrgidl` (`b4set.c`, `b4temp.c`) | none |
| `lkgisl` | `lkgisl` | `Option<f64>` | V µm | Length dependence of kgisl. | computed: left out, `BSIM4lkgidl` (`b4set.c`, `b4temp.c`) | none |
| `lfgisl` | `lfgisl` | `Option<f64>` | V µm | Length dependence of fgisl. | computed: left out, `BSIM4lfgidl` (`b4set.c`, `b4temp.c`) | none |
| `legisl` | `legisl` | `Option<f64>` | V µm | Length dependence of egisl. | computed: left out, `BSIM4legidl` (`b4set.c`, `b4temp.c`) | none |
| `laigc` | `laigc` | `f64 = 0.0` | (F s^2/g)^0.5/m µm | Length dependence of aigc. | default | none |
| `lbigc` | `lbigc` | `f64 = 0.0` | (F s^2/g)^0.5/(m V) µm | Length dependence of bigc. | default | none |
| `lcigc` | `lcigc` | `f64 = 0.0` | 1/V µm | Length dependence of cigc. | default | none |
| `laigsd` | `laigsd` | `f64 = 0.0` | (F s^2/g)^0.5/m µm | Length dependence of aigsd. | default | none |
| `lbigsd` | `lbigsd` | `f64 = 0.0` | (F s^2/g)^0.5/(m V) µm | Length dependence of bigsd. | default | none |
| `lcigsd` | `lcigsd` | `f64 = 0.0` | 1/V µm | Length dependence of cigsd. | default | none |
| `laigs` | `laigs` | `f64 = 0.0` | (F s^2/g)^0.5/m µm | Length dependence of aigs. | default | none |
| `lbigs` | `lbigs` | `f64 = 0.0` | (F s^2/g)^0.5/(m V) µm | Length dependence of bigs. | default | none |
| `lcigs` | `lcigs` | `f64 = 0.0` | 1/V µm | Length dependence of cigs. | default | none |
| `laigd` | `laigd` | `f64 = 0.0` | (F s^2/g)^0.5/m µm | Length dependence of aigd. | default | none |
| `lbigd` | `lbigd` | `f64 = 0.0` | (F s^2/g)^0.5/(m V) µm | Length dependence of bigd. | default | none |
| `lcigd` | `lcigd` | `f64 = 0.0` | 1/V µm | Length dependence of cigd. | default | none |
| `laigbacc` | `laigbacc` | `f64 = 0.0` | (F s^2/g)^0.5/m µm | Length dependence of aigbacc. | default | none |
| `lbigbacc` | `lbigbacc` | `f64 = 0.0` | (F s^2/g)^0.5/(m V) µm | Length dependence of bigbacc. | default | none |
| `lcigbacc` | `lcigbacc` | `f64 = 0.0` | 1/V µm | Length dependence of cigbacc. | default | none |
| `laigbinv` | `laigbinv` | `f64 = 0.0` | (F s^2/g)^0.5/m µm | Length dependence of aigbinv. | default | none |
| `lbigbinv` | `lbigbinv` | `f64 = 0.0` | (F s^2/g)^0.5/(m V) µm | Length dependence of bigbinv. | default | none |
| `lcigbinv` | `lcigbinv` | `f64 = 0.0` | 1/V µm | Length dependence of cigbinv. | default | none |
| `lnigc` | `lnigc` | `f64 = 0.0` | µm | Length dependence of nigc. | default | none |
| `lnigbinv` | `lnigbinv` | `f64 = 0.0` | µm | Length dependence of nigbinv. | default | none |
| `lnigbacc` | `lnigbacc` | `f64 = 0.0` | µm | Length dependence of nigbacc. | default | none |
| `lntox` | `lntox` | `f64 = 0.0` | µm | Length dependence of ntox. | default | none |
| `leigbinv` | `leigbinv` | `f64 = 0.0` | V µm | Length dependence for eigbinv. | default | none |
| `lpigcd` | `lpigcd` | `f64 = 0.0` | µm | Length dependence for pigcd. | default | none |
| `lpoxedge` | `lpoxedge` | `f64 = 0.0` | µm | Length dependence for poxedge. | default | none |
| `lvfbcv` | `lvfbcv` | `f64 = 0.0` | V µm | Length dependence of vfbcv. | default | none |
| `lvfb` | `lvfb` | `f64 = 0.0` | V µm | Length dependence of vfb. | default | none |
| `lacde` | `lacde` | `f64 = 0.0` | m/V µm | Length dependence of acde. | default | none |
| `lmoin` | `lmoin` | `f64 = 0.0` | V^0.5 µm | Length dependence of moin. | default | none |
| `lnoff` | `lnoff` | `f64 = 0.0` | µm | Length dependence of noff. | default | none |
| `lvoffcv` | `lvoffcv` | `f64 = 0.0` | V µm | Length dependence of voffcv. | default | none |
| `lxrcrg1` | `lxrcrg1` | `f64 = 0.0` | µm | Length dependence of xrcrg1. | default | none |
| `lxrcrg2` | `lxrcrg2` | `f64 = 0.0` | µm | Length dependence of xrcrg2. | default | none |
| `llambda` | `llambda` | `f64 = 0.0` | µm | Length dependence of lambda. | default | none |
| `lvtl` | `lvtl` | `f64 = 0.0` | m/s µm | Length dependence of vtl. | default | none |
| `lxn` | `lxn` | `f64 = 0.0` | µm | Length dependence of xn. | default | none |
| `leu` | `leu` | `f64 = 0.0` | µm | Length dependence of eu. | default | none |
| `lucs` | `lucs` | `f64 = 0.0` | µm | Length dependence of lucs. | default | none |
| `lvfbsdoff` | `lvfbsdoff` | `f64 = 0.0` | V µm | Length dependence of vfbsdoff. | default | none |
| `ltvfbsdoff` | `ltvfbsdoff` | `f64 = 0.0` | 1/K µm | Length dependence of tvfbsdoff. | default | none |
| `ltvoff` | `ltvoff` | `f64 = 0.0` | 1/K µm | Length dependence of tvoff. | default | none |
| `ltnfactor` | `ltnfactor` | `f64 = 0.0` | µm | Length dependence of tnfactor. | default | none |
| `lteta0` | `lteta0` | `f64 = 0.0` | µm | Length dependence of teta0. | default | none |
| `ltvoffcv` | `ltvoffcv` | `f64 = 0.0` | 1/K µm | Length dependence of tvoffcv. | default | none |
| `wcdsc` | `wcdsc` | `f64 = 0.0` | F/m^2 µm | Width dependence of cdsc. | default | none |
| `wcdscb` | `wcdscb` | `f64 = 0.0` | F/(V m^2) µm | Width dependence of cdscb. | default | none |
| `wcdscd` | `wcdscd` | `f64 = 0.0` | F/(V m^2) µm | Width dependence of cdscd. | default | none |
| `wcit` | `wcit` | `f64 = 0.0` | F/m^2 µm | Width dependence of cit. | default | none |
| `wnfactor` | `wnfactor` | `f64 = 0.0` | µm | Width dependence of nfactor. | default | none |
| `wxj` | `wxj` | `f64 = 0.0` | m µm | Width dependence of xj. | default | none |
| `wvsat` | `wvsat` | `f64 = 0.0` | m/s µm | Width dependence of vsat. | default | none |
| `wat` | `wat` | `f64 = 0.0` | m/s µm | Width dependence of at. | default | none |
| `wa0` | `wa0` | `f64 = 0.0` | µm | Width dependence of a0. | default | none |
| `wags` | `wags` | `f64 = 0.0` | 1/V µm | Width dependence of ags. | default | none |
| `wa1` | `wa1` | `f64 = 0.0` | 1/V µm | Width dependence of a1. | default | none |
| `wa2` | `wa2` | `f64 = 0.0` | µm | Width dependence of a2. | default | none |
| `wketa` | `wketa` | `f64 = 0.0` | 1/V µm | Width dependence of keta. | default | none |
| `wketac` | `wketac` | `Option<f64>` | 1/V µm | Width dependence of ketac. | computed: left out, `BSIM4wketa` (`b4set.c`, `b4temp.c`) | none |
| `wnsub` | `wnsub` | `f64 = 0.0` | 1/cm^3 µm | Width dependence of nsub. | default | none |
| `wndep` | `wndep` | `f64 = 0.0` | 1/cm^3 µm | Width dependence of ndep. | default | none |
| `wnsd` | `wnsd` | `f64 = 0.0` | 1/cm^3 µm | Width dependence of nsd. | default | none |
| `wphin` | `wphin` | `f64 = 0.0` | V µm | Width dependence of phin. | default | none |
| `wngate` | `wngate` | `f64 = 0.0` | 1/cm^3 µm | Width dependence of ngate. | default | none |
| `wgamma1` | `wgamma1` | `f64 = 0.0` | V^0.5 µm | Width dependence of gamma1. | default | none |
| `wgamma2` | `wgamma2` | `f64 = 0.0` | V^0.5 µm | Width dependence of gamma2. | default | none |
| `wvbx` | `wvbx` | `f64 = 0.0` | V µm | Width dependence of vbx. | default | none |
| `wvbm` | `wvbm` | `f64 = 0.0` | V µm | Width dependence of vbm. | default | none |
| `wxt` | `wxt` | `f64 = 0.0` | m µm | Width dependence of xt. | default | none |
| `wk1` | `wk1` | `f64 = 0.0` | V^0.5 µm | Width dependence of k1. | default | none |
| `wkt1` | `wkt1` | `f64 = 0.0` | V µm | Width dependence of kt1. | default | none |
| `wkt1l` | `wkt1l` | `f64 = 0.0` | V m µm | Width dependence of kt1l. | default | none |
| `wkt2` | `wkt2` | `f64 = 0.0` | µm | Width dependence of kt2. | default | none |
| `wk2` | `wk2` | `f64 = 0.0` | µm | Width dependence of k2. | default | none |
| `wk3` | `wk3` | `f64 = 0.0` | µm | Width dependence of k3. | default | none |
| `wk3b` | `wk3b` | `f64 = 0.0` | 1/V µm | Width dependence of k3b. | default | none |
| `ww0` | `ww0` | `f64 = 0.0` | m µm | Width dependence of w0. | default | none |
| `wdvtp0` | `wdvtp0` | `f64 = 0.0` | m µm | Width dependence of dvtp0. | default | none |
| `wdvtp1` | `wdvtp1` | `f64 = 0.0` | 1/V µm | Width dependence of dvtp1. | default | none |
| `wdvtp2` | `wdvtp2` | `f64 = 0.0` | V m^dvtp3 µm | Width dependence of dvtp2. | default | none |
| `wdvtp3` | `wdvtp3` | `f64 = 0.0` | µm | Width dependence of dvtp3. | default | none |
| `wdvtp4` | `wdvtp4` | `f64 = 0.0` | 1/V µm | Width dependence of dvtp4. | default | none |
| `wdvtp5` | `wdvtp5` | `f64 = 0.0` | V µm | Width dependence of dvtp5. | default | none |
| `wlpe0` | `wlpe0` | `f64 = 0.0` | m µm | Width dependence of lpe0. | default | none |
| `wlpeb` | `wlpeb` | `f64 = 0.0` | m µm | Width dependence of lpeb. | default | none |
| `wdvt0` | `wdvt0` | `f64 = 0.0` | µm | Width dependence of dvt0. | default | none |
| `wdvt1` | `wdvt1` | `f64 = 0.0` | µm | Width dependence of dvt1. | default | none |
| `wdvt2` | `wdvt2` | `f64 = 0.0` | 1/V µm | Width dependence of dvt2. | default | none |
| `wdvt0w` | `wdvt0w` | `f64 = 0.0` | 1/m µm | Width dependence of dvt0w. | default | none |
| `wdvt1w` | `wdvt1w` | `f64 = 0.0` | 1/m µm | Width dependence of dvt1w. | default | none |
| `wdvt2w` | `wdvt2w` | `f64 = 0.0` | 1/V µm | Width dependence of dvt2w. | default | none |
| `wdrout` | `wdrout` | `f64 = 0.0` | µm | Width dependence of drout. | default | none |
| `wdsub` | `wdsub` | `f64 = 0.0` | µm | Width dependence of dsub. | default | none |
| `wvth0` | `wvth0` | `f64 = 0.0` | V µm | Width dependence of vto. | default | none |
| `wua` | `wua` | `f64 = 0.0` | m/V µm | Width dependence of ua. | default | none |
| `wua1` | `wua1` | `f64 = 0.0` | m/V µm | Width dependence of ua1. | default | none |
| `wub` | `wub` | `f64 = 0.0` | (m/V)^2 µm | Width dependence of ub. | default | none |
| `wub1` | `wub1` | `f64 = 0.0` | (m/V)^2 µm | Width dependence of ub1. | default | none |
| `wuc` | `wuc` | `f64 = 0.0` | m/V^2 µm | Width dependence of uc. | default | none |
| `wuc1` | `wuc1` | `f64 = 0.0` | m/(V^2 K) µm | Width dependence of uc1. | default | none |
| `wud` | `wud` | `f64 = 0.0` | 1/m^2 µm | Width dependence of ud. | default | none |
| `wud1` | `wud1` | `f64 = 0.0` | 1/m^2 µm | Width dependence of ud1. | default | none |
| `wup` | `wup` | `f64 = 0.0` | 1/m^2 µm | Width dependence of up. | default | none |
| `wlp` | `wlp` | `f64 = 0.0` | m µm | Width dependence of lp. | default | none |
| `wu0` | `wu0` | `f64 = 0.0` | m^2/(V s) µm | Width dependence of u0. | default | none |
| `wute` | `wute` | `f64 = 0.0` | µm | Width dependence of ute. | default | none |
| `wucste` | `wucste` | `f64 = 0.0` | 1/K µm | Width dependence of ucste. | default | none |
| `wvoff` | `wvoff` | `f64 = 0.0` | V µm | Width dependence of voff. | default | none |
| `wminv` | `wminv` | `f64 = 0.0` | µm | Width dependence of minv. | default | none |
| `wminvcv` | `wminvcv` | `f64 = 0.0` | µm | Width dependence of minvcv. | default | none |
| `wdelta` | `wdelta` | `f64 = 0.0` | V µm | Width dependence of delta. | default | none |
| `wrdsw` | `wrdsw` | `f64 = 0.0` | Ω µm^wr µm | Width dependence of rdsw. | default | none |
| `wrsw` | `wrsw` | `f64 = 0.0` | Ω µm^wr µm | Width dependence of rsw. | default | none |
| `wrdw` | `wrdw` | `f64 = 0.0` | Ω µm^wr µm | Width dependence of rdw. | default | none |
| `wprwg` | `wprwg` | `f64 = 0.0` | 1/V µm | Width dependence of prwg. | default | none |
| `wprwb` | `wprwb` | `f64 = 0.0` | 1/V^0.5 µm | Width dependence of prwb. | default | none |
| `wprt` | `wprt` | `f64 = 0.0` | Ω µm µm | Width dependence of prt. | default | none |
| `weta0` | `weta0` | `f64 = 0.0` | µm | Width dependence of eta0. | default | none |
| `wetab` | `wetab` | `f64 = 0.0` | 1/V µm | Width dependence of etab. | default | none |
| `wpclm` | `wpclm` | `f64 = 0.0` | µm | Width dependence of pclm. | default | none |
| `wpdiblc1` | `wpdiblc1` | `f64 = 0.0` | µm | Width dependence of pdiblc1. | default | none |
| `wpdiblc2` | `wpdiblc2` | `f64 = 0.0` | µm | Width dependence of pdiblc2. | default | none |
| `wpdiblcb` | `wpdiblcb` | `f64 = 0.0` | 1/V µm | Width dependence of pdiblcb. | default | none |
| `wfprout` | `wfprout` | `f64 = 0.0` | V/m^0.5 µm | Width dependence of pdiblcb. | default | none |
| `wpdits` | `wpdits` | `f64 = 0.0` | 1/V µm | Width dependence of pdits. | default | none |
| `wpditsd` | `wpditsd` | `f64 = 0.0` | 1/V µm | Width dependence of pditsd. | default | none |
| `wpscbe1` | `wpscbe1` | `f64 = 0.0` | V/m µm | Width dependence of pscbe1. | default | none |
| `wpscbe2` | `wpscbe2` | `f64 = 0.0` | m/V µm | Width dependence of pscbe2. | default | none |
| `wpvag` | `wpvag` | `f64 = 0.0` | µm | Width dependence of pvag. | default | none |
| `wwr` | `wwr` | `f64 = 0.0` | µm | Width dependence of wr. | default | none |
| `wdwg` | `wdwg` | `f64 = 0.0` | m/V µm | Width dependence of dwg. | default | none |
| `wdwb` | `wdwb` | `f64 = 0.0` | m/V^0.5 µm | Width dependence of dwb. | default | none |
| `wb0` | `wb0` | `f64 = 0.0` | m µm | Width dependence of b0. | default | none |
| `wb1` | `wb1` | `f64 = 0.0` | m µm | Width dependence of b1. | default | none |
| `wcgsl` | `wcgsl` | `f64 = 0.0` | F/m µm | Width dependence of cgsl. | default | none |
| `wcgdl` | `wcgdl` | `f64 = 0.0` | F/m µm | Width dependence of cgdl. | default | none |
| `wckappas` | `wckappas` | `f64 = 0.0` | V µm | Width dependence of ckappas. | default | none |
| `wckappad` | `wckappad` | `f64 = 0.0` | V µm | Width dependence of ckappad. | default | none |
| `wcf` | `wcf` | `f64 = 0.0` | F/m µm | Width dependence of cf. | default | none |
| `wclc` | `wclc` | `f64 = 0.0` | m µm | Width dependence of clc. | default | none |
| `wcle` | `wcle` | `f64 = 0.0` | µm | Width dependence of cle. | default | none |
| `walpha0` | `walpha0` | `f64 = 0.0` | A m/V µm | Width dependence of alpha0. | default | none |
| `walpha1` | `walpha1` | `f64 = 0.0` | A/V µm | Width dependence of alpha1. | default | none |
| `wbeta0` | `wbeta0` | `f64 = 0.0` | V µm | Width dependence of beta0. | default | none |
| `wagidl` | `wagidl` | `f64 = 0.0` | 1/Ω µm | Width dependence of agidl. | default | none |
| `wbgidl` | `wbgidl` | `f64 = 0.0` | V/m µm | Width dependence of bgidl. | default | none |
| `wcgidl` | `wcgidl` | `f64 = 0.0` | V^3 µm | Width dependence of cgidl. | default | none |
| `wrgidl` | `wrgidl` | `f64 = 0.0` | µm | Width dependence of rgidl. | default | none |
| `wkgidl` | `wkgidl` | `f64 = 0.0` | V µm | Width dependence of kgidl. | default | none |
| `wfgidl` | `wfgidl` | `f64 = 0.0` | V µm | Width dependence of fgidl. | default | none |
| `wegidl` | `wegidl` | `f64 = 0.0` | V µm | Width dependence of egidl. | default | none |
| `wagisl` | `wagisl` | `Option<f64>` | 1/Ω µm | Width dependence of agisl. | computed: left out, `BSIM4wagidl` (`b4set.c`, `b4temp.c`) | none |
| `wbgisl` | `wbgisl` | `Option<f64>` | V/m µm | Width dependence of bgisl. | computed: left out, `BSIM4wbgidl` (`b4set.c`, `b4temp.c`) | none |
| `wcgisl` | `wcgisl` | `Option<f64>` | V^3 µm | Width dependence of cgisl. | computed: left out, `BSIM4wcgidl` (`b4set.c`, `b4temp.c`) | none |
| `wrgisl` | `wrgisl` | `Option<f64>` | µm | Width dependence of rgisl. | computed: left out, `BSIM4wrgidl` (`b4set.c`, `b4temp.c`) | none |
| `wkgisl` | `wkgisl` | `Option<f64>` | V µm | Width dependence of kgisl. | computed: left out, `BSIM4wkgidl` (`b4set.c`, `b4temp.c`) | none |
| `wfgisl` | `wfgisl` | `Option<f64>` | V µm | Width dependence of fgisl. | computed: left out, `BSIM4wfgidl` (`b4set.c`, `b4temp.c`) | none |
| `wegisl` | `wegisl` | `Option<f64>` | V µm | Width dependence of egisl. | computed: left out, `BSIM4wegidl` (`b4set.c`, `b4temp.c`) | none |
| `waigc` | `waigc` | `f64 = 0.0` | (F s^2/g)^0.5/m µm | Width dependence of aigc. | default | none |
| `wbigc` | `wbigc` | `f64 = 0.0` | (F s^2/g)^0.5/(m V) µm | Width dependence of bigc. | default | none |
| `wcigc` | `wcigc` | `f64 = 0.0` | 1/V µm | Width dependence of cigc. | default | none |
| `waigsd` | `waigsd` | `f64 = 0.0` | (F s^2/g)^0.5/m µm | Width dependence of aigsd. | default | none |
| `wbigsd` | `wbigsd` | `f64 = 0.0` | (F s^2/g)^0.5/(m V) µm | Width dependence of bigsd. | default | none |
| `wcigsd` | `wcigsd` | `f64 = 0.0` | 1/V µm | Width dependence of cigsd. | default | none |
| `waigs` | `waigs` | `f64 = 0.0` | (F s^2/g)^0.5/m µm | Width dependence of aigs. | default | none |
| `wbigs` | `wbigs` | `f64 = 0.0` | (F s^2/g)^0.5/(m V) µm | Width dependence of bigs. | default | none |
| `wcigs` | `wcigs` | `f64 = 0.0` | 1/V µm | Width dependence of cigs. | default | none |
| `waigd` | `waigd` | `f64 = 0.0` | (F s^2/g)^0.5/m µm | Width dependence of aigd. | default | none |
| `wbigd` | `wbigd` | `f64 = 0.0` | (F s^2/g)^0.5/(m V) µm | Width dependence of bigd. | default | none |
| `wcigd` | `wcigd` | `f64 = 0.0` | 1/V µm | Width dependence of cigd. | default | none |
| `waigbacc` | `waigbacc` | `f64 = 0.0` | (F s^2/g)^0.5/m µm | Width dependence of aigbacc. | default | none |
| `wbigbacc` | `wbigbacc` | `f64 = 0.0` | (F s^2/g)^0.5/(m V) µm | Width dependence of bigbacc. | default | none |
| `wcigbacc` | `wcigbacc` | `f64 = 0.0` | 1/V µm | Width dependence of cigbacc. | default | none |
| `waigbinv` | `waigbinv` | `f64 = 0.0` | (F s^2/g)^0.5/m µm | Width dependence of aigbinv. | default | none |
| `wbigbinv` | `wbigbinv` | `f64 = 0.0` | (F s^2/g)^0.5/(m V) µm | Width dependence of bigbinv. | default | none |
| `wcigbinv` | `wcigbinv` | `f64 = 0.0` | 1/V µm | Width dependence of cigbinv. | default | none |
| `wnigc` | `wnigc` | `f64 = 0.0` | µm | Width dependence of nigc. | default | none |
| `wnigbinv` | `wnigbinv` | `f64 = 0.0` | µm | Width dependence of nigbinv. | default | none |
| `wnigbacc` | `wnigbacc` | `f64 = 0.0` | µm | Width dependence of nigbacc. | default | none |
| `wntox` | `wntox` | `f64 = 0.0` | µm | Width dependence of ntox. | default | none |
| `weigbinv` | `weigbinv` | `f64 = 0.0` | V µm | Width dependence for eigbinv. | default | none |
| `wpigcd` | `wpigcd` | `f64 = 0.0` | µm | Width dependence for pigcd. | default | none |
| `wpoxedge` | `wpoxedge` | `f64 = 0.0` | µm | Width dependence for poxedge. | default | none |
| `wvfbcv` | `wvfbcv` | `f64 = 0.0` | V µm | Width dependence of vfbcv. | default | none |
| `wvfb` | `wvfb` | `f64 = 0.0` | V µm | Width dependence of vfb. | default | none |
| `wacde` | `wacde` | `f64 = 0.0` | m/V µm | Width dependence of acde. | default | none |
| `wmoin` | `wmoin` | `f64 = 0.0` | V^0.5 µm | Width dependence of moin. | default | none |
| `wnoff` | `wnoff` | `f64 = 0.0` | µm | Width dependence of noff. | default | none |
| `wvoffcv` | `wvoffcv` | `f64 = 0.0` | V µm | Width dependence of voffcv. | default | none |
| `wxrcrg1` | `wxrcrg1` | `f64 = 0.0` | µm | Width dependence of xrcrg1. | default | none |
| `wxrcrg2` | `wxrcrg2` | `f64 = 0.0` | µm | Width dependence of xrcrg2. | default | none |
| `wlambda` | `wlambda` | `f64 = 0.0` | µm | Width dependence of lambda. | default | none |
| `wvtl` | `wvtl` | `f64 = 0.0` | m/s µm | Width dependence of vtl. | default | none |
| `wxn` | `wxn` | `f64 = 0.0` | µm | Width dependence of xn. | default | none |
| `weu` | `weu` | `f64 = 0.0` | µm | Width dependence of eu. | default | none |
| `wucs` | `wucs` | `f64 = 0.0` | µm | Width dependence of ucs. | default | none |
| `wvfbsdoff` | `wvfbsdoff` | `f64 = 0.0` | V µm | Width dependence of vfbsdoff. | default | none |
| `wtvfbsdoff` | `wtvfbsdoff` | `f64 = 0.0` | 1/K µm | Width dependence of tvfbsdoff. | default | none |
| `wtvoff` | `wtvoff` | `f64 = 0.0` | 1/K µm | Width dependence of tvoff. | default | none |
| `wtnfactor` | `wtnfactor` | `f64 = 0.0` | µm | Width dependence of tnfactor. | default | none |
| `wteta0` | `wteta0` | `f64 = 0.0` | µm | Width dependence of teta0. | default | none |
| `wtvoffcv` | `wtvoffcv` | `f64 = 0.0` | 1/K µm | Width dependence of tvoffcv. | default | none |
| `pcdsc` | `pcdsc` | `f64 = 0.0` | F/m^2 µm^2 | Cross-term dependence of cdsc. | default | none |
| `pcdscb` | `pcdscb` | `f64 = 0.0` | F/(V m^2) µm^2 | Cross-term dependence of cdscb. | default | none |
| `pcdscd` | `pcdscd` | `f64 = 0.0` | F/(V m^2) µm^2 | Cross-term dependence of cdscd. | default | none |
| `pcit` | `pcit` | `f64 = 0.0` | F/m^2 µm^2 | Cross-term dependence of cit. | default | none |
| `pnfactor` | `pnfactor` | `f64 = 0.0` | µm^2 | Cross-term dependence of nfactor. | default | none |
| `pxj` | `pxj` | `f64 = 0.0` | m µm^2 | Cross-term dependence of xj. | default | none |
| `pvsat` | `pvsat` | `f64 = 0.0` | m/s µm^2 | Cross-term dependence of vsat. | default | none |
| `pat` | `pat` | `f64 = 0.0` | m/s µm^2 | Cross-term dependence of at. | default | none |
| `pa0` | `pa0` | `f64 = 0.0` | µm^2 | Cross-term dependence of a0. | default | none |
| `pags` | `pags` | `f64 = 0.0` | 1/V µm^2 | Cross-term dependence of ags. | default | none |
| `pa1` | `pa1` | `f64 = 0.0` | 1/V µm^2 | Cross-term dependence of a1. | default | none |
| `pa2` | `pa2` | `f64 = 0.0` | µm^2 | Cross-term dependence of a2. | default | none |
| `pketa` | `pketa` | `f64 = 0.0` | 1/V µm^2 | Cross-term dependence of keta. | default | none |
| `pketac` | `pketac` | `Option<f64>` | 1/V µm^2 | Cross-term dependence of ketac. | computed: left out, `BSIM4pketa` (`b4set.c`, `b4temp.c`) | none |
| `pnsub` | `pnsub` | `f64 = 0.0` | 1/cm^3 µm^2 | Cross-term dependence of nsub. | default | none |
| `pndep` | `pndep` | `f64 = 0.0` | 1/cm^3 µm^2 | Cross-term dependence of ndep. | default | none |
| `pnsd` | `pnsd` | `f64 = 0.0` | 1/cm^3 µm^2 | Cross-term dependence of nsd. | default | none |
| `pphin` | `pphin` | `f64 = 0.0` | V µm^2 | Cross-term dependence of phin. | default | none |
| `pngate` | `pngate` | `f64 = 0.0` | 1/cm^3 µm^2 | Cross-term dependence of ngate. | default | none |
| `pgamma1` | `pgamma1` | `f64 = 0.0` | V^0.5 µm^2 | Cross-term dependence of gamma1. | default | none |
| `pgamma2` | `pgamma2` | `f64 = 0.0` | V^0.5 µm^2 | Cross-term dependence of gamma2. | default | none |
| `pvbx` | `pvbx` | `f64 = 0.0` | V µm^2 | Cross-term dependence of vbx. | default | none |
| `pvbm` | `pvbm` | `f64 = 0.0` | V µm^2 | Cross-term dependence of vbm. | default | none |
| `pxt` | `pxt` | `f64 = 0.0` | m µm^2 | Cross-term dependence of xt. | default | none |
| `pk1` | `pk1` | `f64 = 0.0` | V^0.5 µm^2 | Cross-term dependence of k1. | default | none |
| `pkt1` | `pkt1` | `f64 = 0.0` | V µm^2 | Cross-term dependence of kt1. | default | none |
| `pkt1l` | `pkt1l` | `f64 = 0.0` | V m µm^2 | Cross-term dependence of kt1l. | default | none |
| `pkt2` | `pkt2` | `f64 = 0.0` | µm^2 | Cross-term dependence of kt2. | default | none |
| `pk2` | `pk2` | `f64 = 0.0` | µm^2 | Cross-term dependence of k2. | default | none |
| `pk3` | `pk3` | `f64 = 0.0` | µm^2 | Cross-term dependence of k3. | default | none |
| `pk3b` | `pk3b` | `f64 = 0.0` | 1/V µm^2 | Cross-term dependence of k3b. | default | none |
| `pw0` | `pw0` | `f64 = 0.0` | m µm^2 | Cross-term dependence of w0. | default | none |
| `pdvtp0` | `pdvtp0` | `f64 = 0.0` | m µm^2 | Cross-term dependence of dvtp0. | default | none |
| `pdvtp1` | `pdvtp1` | `f64 = 0.0` | 1/V µm^2 | Cross-term dependence of dvtp1. | default | none |
| `pdvtp2` | `pdvtp2` | `f64 = 0.0` | V m^dvtp3 µm^2 | Cross-term dependence of dvtp2. | default | none |
| `pdvtp3` | `pdvtp3` | `f64 = 0.0` | µm^2 | Cross-term dependence of dvtp3. | default | none |
| `pdvtp4` | `pdvtp4` | `f64 = 0.0` | 1/V µm^2 | Cross-term dependence of dvtp4. | default | none |
| `pdvtp5` | `pdvtp5` | `f64 = 0.0` | V µm^2 | Cross-term dependence of dvtp5. | default | none |
| `plpe0` | `plpe0` | `f64 = 0.0` | m µm^2 | Cross-term dependence of lpe0. | default | none |
| `plpeb` | `plpeb` | `f64 = 0.0` | m µm^2 | Cross-term dependence of lpeb. | default | none |
| `pdvt0` | `pdvt0` | `f64 = 0.0` | µm^2 | Cross-term dependence of dvt0. | default | none |
| `pdvt1` | `pdvt1` | `f64 = 0.0` | µm^2 | Cross-term dependence of dvt1. | default | none |
| `pdvt2` | `pdvt2` | `f64 = 0.0` | 1/V µm^2 | Cross-term dependence of dvt2. | default | none |
| `pdvt0w` | `pdvt0w` | `f64 = 0.0` | 1/m µm^2 | Cross-term dependence of dvt0w. | default | none |
| `pdvt1w` | `pdvt1w` | `f64 = 0.0` | 1/m µm^2 | Cross-term dependence of dvt1w. | default | none |
| `pdvt2w` | `pdvt2w` | `f64 = 0.0` | 1/V µm^2 | Cross-term dependence of dvt2w. | default | none |
| `pdrout` | `pdrout` | `f64 = 0.0` | µm^2 | Cross-term dependence of drout. | default | none |
| `pdsub` | `pdsub` | `f64 = 0.0` | µm^2 | Cross-term dependence of dsub. | default | none |
| `pvth0` | `pvth0` | `f64 = 0.0` | V µm^2 | Cross-term dependence of vto. | default | none |
| `pua` | `pua` | `f64 = 0.0` | m/V µm^2 | Cross-term dependence of ua. | default | none |
| `pua1` | `pua1` | `f64 = 0.0` | m/V µm^2 | Cross-term dependence of ua1. | default | none |
| `pub_` | `pub` | `f64 = 0.0` | (m/V)^2 µm^2 | Cross-term dependence of ub. | default | none |
| `pub1` | `pub1` | `f64 = 0.0` | (m/V)^2 µm^2 | Cross-term dependence of ub1. | default | none |
| `puc` | `puc` | `f64 = 0.0` | m/V^2 µm^2 | Cross-term dependence of uc. | default | none |
| `puc1` | `puc1` | `f64 = 0.0` | m/(V^2 K) µm^2 | Cross-term dependence of uc1. | default | none |
| `pud` | `pud` | `f64 = 0.0` | 1/m^2 µm^2 | Cross-term dependence of ud. | default | none |
| `pud1` | `pud1` | `f64 = 0.0` | 1/m^2 µm^2 | Cross-term dependence of ud1. | default | none |
| `pup` | `pup` | `f64 = 0.0` | 1/m^2 µm^2 | Cross-term dependence of up. | default | none |
| `plp` | `plp` | `f64 = 0.0` | m µm^2 | Cross-term dependence of lp. | default | none |
| `pu0` | `pu0` | `f64 = 0.0` | m^2/(V s) µm^2 | Cross-term dependence of u0. | default | none |
| `pute` | `pute` | `f64 = 0.0` | µm^2 | Cross-term dependence of ute. | default | none |
| `pucste` | `pucste` | `f64 = 0.0` | 1/K µm^2 | Cross-term dependence of ucste. | default | none |
| `pvoff` | `pvoff` | `f64 = 0.0` | V µm^2 | Cross-term dependence of voff. | default | none |
| `pminv` | `pminv` | `f64 = 0.0` | µm^2 | Cross-term dependence of minv. | default | none |
| `pminvcv` | `pminvcv` | `f64 = 0.0` | µm^2 | Cross-term dependence of minvcv. | default | none |
| `pdelta` | `pdelta` | `f64 = 0.0` | V µm^2 | Cross-term dependence of delta. | default | none |
| `prdsw` | `prdsw` | `f64 = 0.0` | Ω µm^wr µm^2 | Cross-term dependence of rdsw. | default | none |
| `prsw` | `prsw` | `f64 = 0.0` | Ω µm^wr µm^2 | Cross-term dependence of rsw. | default | none |
| `prdw` | `prdw` | `f64 = 0.0` | Ω µm^wr µm^2 | Cross-term dependence of rdw. | default | none |
| `pprwg` | `pprwg` | `f64 = 0.0` | 1/V µm^2 | Cross-term dependence of prwg. | default | none |
| `pprwb` | `pprwb` | `f64 = 0.0` | 1/V^0.5 µm^2 | Cross-term dependence of prwb. | default | none |
| `pprt` | `pprt` | `f64 = 0.0` | Ω µm µm^2 | Cross-term dependence of prt. | default | none |
| `peta0` | `peta0` | `f64 = 0.0` | µm^2 | Cross-term dependence of eta0. | default | none |
| `petab` | `petab` | `f64 = 0.0` | 1/V µm^2 | Cross-term dependence of etab. | default | none |
| `ppclm` | `ppclm` | `f64 = 0.0` | µm^2 | Cross-term dependence of pclm. | default | none |
| `ppdiblc1` | `ppdiblc1` | `f64 = 0.0` | µm^2 | Cross-term dependence of pdiblc1. | default | none |
| `ppdiblc2` | `ppdiblc2` | `f64 = 0.0` | µm^2 | Cross-term dependence of pdiblc2. | default | none |
| `ppdiblcb` | `ppdiblcb` | `f64 = 0.0` | 1/V µm^2 | Cross-term dependence of pdiblcb. | default | none |
| `pfprout` | `pfprout` | `f64 = 0.0` | V/m^0.5 µm^2 | Cross-term dependence of pdiblcb. | default | none |
| `ppdits` | `ppdits` | `f64 = 0.0` | 1/V µm^2 | Cross-term dependence of pdits. | default | none |
| `ppditsd` | `ppditsd` | `f64 = 0.0` | 1/V µm^2 | Cross-term dependence of pditsd. | default | none |
| `ppscbe1` | `ppscbe1` | `f64 = 0.0` | V/m µm^2 | Cross-term dependence of pscbe1. | default | none |
| `ppscbe2` | `ppscbe2` | `f64 = 0.0` | m/V µm^2 | Cross-term dependence of pscbe2. | default | none |
| `ppvag` | `ppvag` | `f64 = 0.0` | µm^2 | Cross-term dependence of pvag. | default | none |
| `pwr` | `pwr` | `f64 = 0.0` | µm^2 | Cross-term dependence of wr. | default | none |
| `pdwg` | `pdwg` | `f64 = 0.0` | m/V µm^2 | Cross-term dependence of dwg. | default | none |
| `pdwb` | `pdwb` | `f64 = 0.0` | m/V^0.5 µm^2 | Cross-term dependence of dwb. | default | none |
| `pb0` | `pb0` | `f64 = 0.0` | m µm^2 | Cross-term dependence of b0. | default | none |
| `pb1` | `pb1` | `f64 = 0.0` | m µm^2 | Cross-term dependence of b1. | default | none |
| `pcgsl` | `pcgsl` | `f64 = 0.0` | F/m µm^2 | Cross-term dependence of cgsl. | default | none |
| `pcgdl` | `pcgdl` | `f64 = 0.0` | F/m µm^2 | Cross-term dependence of cgdl. | default | none |
| `pckappas` | `pckappas` | `f64 = 0.0` | V µm^2 | Cross-term dependence of ckappas. | default | none |
| `pckappad` | `pckappad` | `f64 = 0.0` | V µm^2 | Cross-term dependence of ckappad. | default | none |
| `pcf` | `pcf` | `f64 = 0.0` | F/m µm^2 | Cross-term dependence of cf. | default | none |
| `pclc` | `pclc` | `f64 = 0.0` | m µm^2 | Cross-term dependence of clc. | default | none |
| `pcle` | `pcle` | `f64 = 0.0` | µm^2 | Cross-term dependence of cle. | default | none |
| `palpha0` | `palpha0` | `f64 = 0.0` | A m/V µm^2 | Cross-term dependence of alpha0. | default | none |
| `palpha1` | `palpha1` | `f64 = 0.0` | A/V µm^2 | Cross-term dependence of alpha1. | default | none |
| `pbeta0` | `pbeta0` | `f64 = 0.0` | V µm^2 | Cross-term dependence of beta0. | default | none |
| `pagidl` | `pagidl` | `f64 = 0.0` | 1/Ω µm^2 | Cross-term dependence of agidl. | default | none |
| `pbgidl` | `pbgidl` | `f64 = 0.0` | V/m µm^2 | Cross-term dependence of bgidl. | default | none |
| `pcgidl` | `pcgidl` | `f64 = 0.0` | V^3 µm^2 | Cross-term dependence of cgidl. | default | none |
| `prgidl` | `prgidl` | `f64 = 0.0` | µm^2 | Cross-term dependence of rgidl. | default | none |
| `pkgidl` | `pkgidl` | `f64 = 0.0` | V µm^2 | Cross-term dependence of kgidl. | default | none |
| `pfgidl` | `pfgidl` | `f64 = 0.0` | V µm^2 | Cross-term dependence of fgidl. | default | none |
| `pegidl` | `pegidl` | `f64 = 0.0` | V µm^2 | Cross-term dependence of egidl. | default | none |
| `pagisl` | `pagisl` | `Option<f64>` | 1/Ω µm^2 | Cross-term dependence of agisl. | computed: left out, `BSIM4pagidl` (`b4set.c`, `b4temp.c`) | none |
| `pbgisl` | `pbgisl` | `Option<f64>` | V/m µm^2 | Cross-term dependence of bgisl. | computed: left out, `BSIM4pbgidl` (`b4set.c`, `b4temp.c`) | none |
| `pcgisl` | `pcgisl` | `Option<f64>` | V^3 µm^2 | Cross-term dependence of cgisl. | computed: left out, `BSIM4pcgidl` (`b4set.c`, `b4temp.c`) | none |
| `pegisl` | `pegisl` | `Option<f64>` | V µm^2 | Cross-term dependence of egisl. | computed: left out, `BSIM4pegidl` (`b4set.c`, `b4temp.c`) | none |
| `prgisl` | `prgisl` | `Option<f64>` | µm^2 | Cross-term dependence of rgisl. | computed: left out, `BSIM4prgidl` (`b4set.c`, `b4temp.c`) | none |
| `pkgisl` | `pkgisl` | `Option<f64>` | V µm^2 | Cross-term dependence of kgisl. | computed: left out, `BSIM4pkgidl` (`b4set.c`, `b4temp.c`) | none |
| `pfgisl` | `pfgisl` | `Option<f64>` | V µm^2 | Cross-term dependence of fgisl. | computed: left out, `BSIM4pfgidl` (`b4set.c`, `b4temp.c`) | none |
| `paigc` | `paigc` | `f64 = 0.0` | (F s^2/g)^0.5/m µm^2 | Cross-term dependence of aigc. | default | none |
| `pbigc` | `pbigc` | `f64 = 0.0` | (F s^2/g)^0.5/(m V) µm^2 | Cross-term dependence of bigc. | default | none |
| `pcigc` | `pcigc` | `f64 = 0.0` | 1/V µm^2 | Cross-term dependence of cigc. | default | none |
| `paigsd` | `paigsd` | `f64 = 0.0` | (F s^2/g)^0.5/m µm^2 | Cross-term dependence of aigsd. | default | none |
| `pbigsd` | `pbigsd` | `f64 = 0.0` | (F s^2/g)^0.5/(m V) µm^2 | Cross-term dependence of bigsd. | default | none |
| `pcigsd` | `pcigsd` | `f64 = 0.0` | 1/V µm^2 | Cross-term dependence of cigsd. | default | none |
| `paigs` | `paigs` | `f64 = 0.0` | (F s^2/g)^0.5/m µm^2 | Cross-term dependence of aigs. | default | none |
| `pbigs` | `pbigs` | `f64 = 0.0` | (F s^2/g)^0.5/(m V) µm^2 | Cross-term dependence of bigs. | default | none |
| `pcigs` | `pcigs` | `f64 = 0.0` | 1/V µm^2 | Cross-term dependence of cigs. | default | none |
| `paigd` | `paigd` | `f64 = 0.0` | (F s^2/g)^0.5/m µm^2 | Cross-term dependence of aigd. | default | none |
| `pbigd` | `pbigd` | `f64 = 0.0` | (F s^2/g)^0.5/(m V) µm^2 | Cross-term dependence of bigd. | default | none |
| `pcigd` | `pcigd` | `f64 = 0.0` | 1/V µm^2 | Cross-term dependence of cigd. | default | none |
| `paigbacc` | `paigbacc` | `f64 = 0.0` | (F s^2/g)^0.5/m µm^2 | Cross-term dependence of aigbacc. | default | none |
| `pbigbacc` | `pbigbacc` | `f64 = 0.0` | (F s^2/g)^0.5/(m V) µm^2 | Cross-term dependence of bigbacc. | default | none |
| `pcigbacc` | `pcigbacc` | `f64 = 0.0` | 1/V µm^2 | Cross-term dependence of cigbacc. | default | none |
| `paigbinv` | `paigbinv` | `f64 = 0.0` | (F s^2/g)^0.5/m µm^2 | Cross-term dependence of aigbinv. | default | none |
| `pbigbinv` | `pbigbinv` | `f64 = 0.0` | (F s^2/g)^0.5/(m V) µm^2 | Cross-term dependence of bigbinv. | default | none |
| `pcigbinv` | `pcigbinv` | `f64 = 0.0` | 1/V µm^2 | Cross-term dependence of cigbinv. | default | none |
| `pnigc` | `pnigc` | `f64 = 0.0` | µm^2 | Cross-term dependence of nigc. | default | none |
| `pnigbinv` | `pnigbinv` | `f64 = 0.0` | µm^2 | Cross-term dependence of nigbinv. | default | none |
| `pnigbacc` | `pnigbacc` | `f64 = 0.0` | µm^2 | Cross-term dependence of nigbacc. | default | none |
| `pntox` | `pntox` | `f64 = 0.0` | µm^2 | Cross-term dependence of ntox. | default | none |
| `peigbinv` | `peigbinv` | `f64 = 0.0` | V µm^2 | Cross-term dependence for eigbinv. | default | none |
| `ppigcd` | `ppigcd` | `f64 = 0.0` | µm^2 | Cross-term dependence for pigcd. | default | none |
| `ppoxedge` | `ppoxedge` | `f64 = 0.0` | µm^2 | Cross-term dependence for poxedge. | default | none |
| `pvfbcv` | `pvfbcv` | `f64 = 0.0` | V µm^2 | Cross-term dependence of vfbcv. | default | none |
| `pvfb` | `pvfb` | `f64 = 0.0` | V µm^2 | Cross-term dependence of vfb. | default | none |
| `pacde` | `pacde` | `f64 = 0.0` | m/V µm^2 | Cross-term dependence of acde. | default | none |
| `pmoin` | `pmoin` | `f64 = 0.0` | V^0.5 µm^2 | Cross-term dependence of moin. | default | none |
| `pnoff` | `pnoff` | `f64 = 0.0` | µm^2 | Cross-term dependence of noff. | default | none |
| `pvoffcv` | `pvoffcv` | `f64 = 0.0` | V µm^2 | Cross-term dependence of voffcv. | default | none |
| `pxrcrg1` | `pxrcrg1` | `f64 = 0.0` | µm^2 | Cross-term dependence of xrcrg1. | default | none |
| `pxrcrg2` | `pxrcrg2` | `f64 = 0.0` | µm^2 | Cross-term dependence of xrcrg2. | default | none |
| `plambda` | `plambda` | `f64 = 0.0` | µm^2 | Cross-term dependence of lambda. | default | none |
| `pvtl` | `pvtl` | `f64 = 0.0` | m/s µm^2 | Cross-term dependence of vtl. | default | none |
| `pxn` | `pxn` | `f64 = 0.0` | µm^2 | Cross-term dependence of xn. | default | none |
| `peu` | `peu` | `f64 = 0.0` | µm^2 | Cross-term dependence of eu. | default | none |
| `pucs` | `pucs` | `f64 = 0.0` | µm^2 | Cross-term dependence of ucs. | default | none |
| `pvfbsdoff` | `pvfbsdoff` | `f64 = 0.0` | V µm^2 | Cross-term dependence of vfbsdoff. | default | none |
| `ptvfbsdoff` | `ptvfbsdoff` | `f64 = 0.0` | 1/K µm^2 | Cross-term dependence of tvfbsdoff. | default | none |
| `ptvoff` | `ptvoff` | `f64 = 0.0` | 1/K µm^2 | Cross-term dependence of tvoff. | default | none |
| `ptnfactor` | `ptnfactor` | `f64 = 0.0` | µm^2 | Cross-term dependence of tnfactor. | default | none |
| `pteta0` | `pteta0` | `f64 = 0.0` | µm^2 | Cross-term dependence of teta0. | default | none |
| `ptvoffcv` | `ptvoffcv` | `f64 = 0.0` | 1/K µm^2 | Cross-term dependence of tvoffcv. | default | none |
| `saref` | `saref` | `f64 = 1e-6` | m | Reference distance between OD edge to poly of one side. | default | none |
| `sbref` | `sbref` | `f64 = 1e-6` | m | Reference distance between OD edge to poly of the other side. | default | none |
| `wlod` | `wlod` | `f64 = 0.0` | m | Width parameter for stress effect. | default | none |
| `ku0` | `ku0` | `f64 = 0.0` | m | Mobility degradation/enhancement coefficient for LOD. | default | none |
| `kvsat` | `kvsat` | `f64 = 0.0` | m | Saturation velocity degradation/enhancement parameter for LOD. | default | none |
| `kvth0` | `kvth0` | `f64 = 0.0` | V m | Threshold degradation/enhancement parameter for LOD. | default | none |
| `tku0` | `tku0` | `f64 = 0.0` | — | Temperature coefficient of KU0. | default | none |
| `llodku0` | `llodku0` | `f64 = 0.0` | — | Length parameter for u0 LOD effect. | default | none |
| `wlodku0` | `wlodku0` | `f64 = 0.0` | — | Width parameter for u0 LOD effect. | default | none |
| `llodvth` | `llodvth` | `f64 = 0.0` | — | Length parameter for vth LOD effect. | default | none |
| `wlodvth` | `wlodvth` | `f64 = 0.0` | — | Width parameter for vth LOD effect. | default | none |
| `lku0` | `lku0` | `f64 = 0.0` | m^llodku0 | Length dependence of ku0. | default | none |
| `wku0` | `wku0` | `f64 = 0.0` | m^wlodku0 | Width dependence of ku0. | default | none |
| `pku0` | `pku0` | `f64 = 0.0` | m^(llodku0+wlodku0) | Cross-term dependence of ku0. | default | none |
| `lkvth0` | `lkvth0` | `f64 = 0.0` | m^llodvth | Length dependence of kvth0. | default | none |
| `wkvth0` | `wkvth0` | `f64 = 0.0` | m^wlodvth | Width dependence of kvth0. | default | none |
| `pkvth0` | `pkvth0` | `f64 = 0.0` | m^(llodvth+wlodvth) | Cross-term dependence of kvth0. | default | none |
| `stk2` | `stk2` | `f64 = 0.0` | m | K2 shift factor related to stress effect on vth. | default | none |
| `lodk2` | `lodk2` | `f64 = 1.0` | — | K2 shift modification factor for stress effect. | default | none |
| `steta0` | `steta0` | `f64 = 0.0` | m | Eta0 shift factor related to stress effect on vth. | default | none |
| `lodeta0` | `lodeta0` | `f64 = 1.0` | — | Eta0 shift modification factor for stress effect. | default | none |
| `web` | `web` | `f64 = 0.0` | — | Coefficient for SCB. | default | none |
| `wec` | `wec` | `f64 = 0.0` | — | Coefficient for SCC. | default | none |
| `kvth0we` | `kvth0we` | `f64 = 0.0` | V | Threshold shift factor for well proximity effect. | default | none |
| `k2we` | `k2we` | `f64 = 0.0` | — | K2 shift factor for well proximity effect. | default | none |
| `ku0we` | `ku0we` | `f64 = 0.0` | — | Mobility degradation factor for well proximity effect. | default | none |
| `scref` | `scref` | `f64 = 1e-6` | m | Reference distance to calculate SCA, SCB and SCC. | default | none |
| `wpemod` | `wpemod` | `f64 = 0.0` | — | Flag for WPE model (WPEMOD=1 to activate this model). | default | none |
| `lkvth0we` | `lkvth0we` | `f64 = 0.0` | V µm | Length dependence of kvth0we. | default | none |
| `lk2we` | `lk2we` | `f64 = 0.0` | µm | Length dependence of k2we. | default | none |
| `lku0we` | `lku0we` | `f64 = 0.0` | µm | Length dependence of ku0we. | default | none |
| `wkvth0we` | `wkvth0we` | `f64 = 0.0` | V µm | Width dependence of kvth0we. | default | none |
| `wk2we` | `wk2we` | `f64 = 0.0` | µm | Width dependence of k2we. | default | none |
| `wku0we` | `wku0we` | `f64 = 0.0` | µm | Width dependence of ku0we. | default | none |
| `pkvth0we` | `pkvth0we` | `f64 = 0.0` | V µm^2 | Cross-term dependence of kvth0we. | default | none |
| `pk2we` | `pk2we` | `f64 = 0.0` | µm^2 | Cross-term dependence of k2we. | default | none |
| `pku0we` | `pku0we` | `f64 = 0.0` | µm^2 | Cross-term dependence of ku0we. | default | none |
| `noia` | `noia` | `Option<f64>` | 1/(eV s^(1-ef) m^3) | Flicker noise parameter. | option (resolved by hand: see Decisions taken) | none |
| `noib` | `noib` | `Option<f64>` | 1/(eV s^(1-ef) m) | Flicker noise parameter. | option (resolved by hand: see Decisions taken) | none |
| `noic` | `noic` | `f64 = 8750000000.0` | m/(eV s^(1-ef)) | Flicker noise parameter. | default | none |
| `tnoia` | `tnoia` | `f64 = 1.5` | — | Thermal noise parameter. | default | none |
| `tnoib` | `tnoib` | `f64 = 3.5` | — | Thermal noise parameter. | default | none |
| `tnoic` | `tnoic` | `f64 = 0.0` | — | Thermal noise parameter. | default | none |
| `rnoia` | `rnoia` | `f64 = 0.577` | — | Thermal noise coefficient. | default | none |
| `rnoib` | `rnoib` | `f64 = 0.5164` | — | Thermal noise coefficient. | default | none |
| `rnoic` | `rnoic` | `f64 = 0.395` | — | Thermal noise coefficient. | default | none |
| `gidlclamp` | `gidlclamp` | `f64 = -1e-5` | A | Gidl clamp value. | default | none |
| `idovvds` | `idovvds` | `f64 = 1e-9` | — | Noise clamping limit parameter. | default | none |
| `ntnoi` | `ntnoi` | `f64 = 1.0` | — | Thermal noise parameter. | default | none |
| `em` | `em` | `f64 = 41000000.0` | V/m | Flicker noise parameter. | default | none |
| `ef` | `ef` | `f64 = 1.0` | — | Flicker noise frequency exponent. | default | none |
| `af` | `af` | `f64 = 1.0` | — | Flicker noise exponent. | default | none |
| `kf` | `kf` | `f64 = 0.0` | A^(2-af) s^(1-ef) F | Flicker noise coefficient. | default | none |
| `vgs_max` | `vgs_max` | `f64 = 1e99` | V | Maximum voltage G-S branch. | default | none |
| `vgd_max` | `vgd_max` | `f64 = 1e99` | V | Maximum voltage G-D branch. | default | none |
| `vgb_max` | `vgb_max` | `Option<f64>` | V | Maximum voltage G-B branch. | option: the setup or the temperature update reads whether it is given; left out, `1e99` | none |
| `vds_max` | `vds_max` | `f64 = 1e99` | V | Maximum voltage D-S branch. | default | none |
| `vbs_max` | `vbs_max` | `Option<f64>` | V | Maximum voltage B-S branch. | option: the setup or the temperature update reads whether it is given; left out, `1e99` | none |
| `vbd_max` | `vbd_max` | `f64 = 1e99` | V | Maximum voltage B-D branch. | default | none |
| `vgsr_max` | `vgsr_max` | `Option<f64>` | V | Maximum voltage G-S branch. | option: the setup or the temperature update reads whether it is given; left out, `1e99` | none |
| `vgdr_max` | `vgdr_max` | `Option<f64>` | V | Maximum voltage G-D branch. | option: the setup or the temperature update reads whether it is given; left out, `1e99` | none |
| `vgbr_max` | `vgbr_max` | `Option<f64>` | V | Maximum voltage G-B branch. | option: the setup or the temperature update reads whether it is given; left out, `1e99` | none |
| `vbsr_max` | `vbsr_max` | `Option<f64>` | V | Maximum voltage B-S branch. | option: the setup or the temperature update reads whether it is given; left out, `1e99` | none |
| `vbdr_max` | `vbdr_max` | `Option<f64>` | V | Maximum voltage B-D branch. | option: the setup or the temperature update reads whether it is given; left out, `1e99` | the fatal checks that read the size of the instance, one `where` on the last param of the module (design 3.5 rule 3) through `bsim4_size_checks_pass`: the effective length and widths positive and `phi` positive (`b4temp.c` 476-520, 1315); `l + xl > xgl`; `saref`, `sbref` positive when the stress terms apply; the effective `toxe`, `toxp`, `toxm` and `eot` positive (after the defaulting of `b4temp.c` 123-160); and the binned `lpe0 >= -leff`, `lpeb >= -leff`, `lintnoi <= leff / 2`, `ndep`, `nsub`, `xj`, `pclm` positive, `0 <= ngate <= 1e25`, `dvt1`, `dvt1w`, `dsub`, `drout`, `delta`, `fprout`, `pdits`, `clc` not negative, `w0` and `b1` not `-weff`, and under `igbmod` `nigbinv`, `nigbacc`, under `igcmod` `nigc`, `poxedge`, `pigcd` positive (`b4check.c` 85-370: fatal) |

### Usage rules of `Bsim4`

1. **The selectors** (`i32`) and the values ngspice accepts: `mobmod` 0 to 6, `capmod` 0 to 2, `diomod` 0 to 2, `rdsmod` 0 and 1, `rbodymod` 0 to 2, `rgatemod` 0 to 3, `permod` 0 and 1, `fnoimod` 0 and 1, `tnoimod` 0 to 2, `trnqsmod` 0 and 1, `acnqsmod` 0 and 1, `mtrlmod` 0 and 1, `mtrlcompatmod` 0 and 1, `igcmod` 0 to 2, `igbmod` 0 and 1, `tempmod` 0 to 3, `wpemod` 0 and 1, `gidlmod` 0 and 1, `binunit` 1 (lengths in µm in the binning) or any other value (metres), `paramchk` 1 (the checks of `b4check.c` below `paramchk`) or any other value. Another value is replaced by the default with a warning in ngspice (`b4set.c` 74-202, 2378-2412), and here by the same replacement in a body `let` (design 3.5 rule 2); `geomod` outside 0 to 10 is no refusal: `b4geo.c` warns and leaves the areas, perimeters and diffusion resistances zero (150-151, 259-260), and the module does the same.
2. **The internal nodes** (`b4set.c` 2433-2580): `drain` and `source` exist when `rdsmod` is 1, or when `tnoimod` is 1 in a run that has a noise analysis, or when `rsh > 0` and `nrd` (`nrs`) is given and positive, or `nrd` (`nrs`) is left out and `rgeomod` is not 0 and the resistance of `b4geo.c` is positive; `gate` when `rgatemod > 0`; `midgate` when `rgatemod` is 3; `dbody`, `body`, `sbody` when `rbodymod` is 1 or 2; `charge` when `trnqsmod` is 1.
3. **`rgatemod` 2 or 3 with `trnqsmod` or `acnqsmod` 1** is accepted with a warning (`b4check.c` 74): both are modelled.
4. **The stress terms** (`saref`, `sbref`, `ku0`, `kvth0`, `stk2`, `steta0`, ...) apply when `sa > 0`, `sb > 0` and `nf` is 1, or `nf > 1` and `sd > 0` (`b4temp.c` 1630); **the well-proximity terms** when `wpemod` is 1, from `sca`, `scb`, `scc`, or, when none of the three is given, from `sc` (`b4temp.c` 1690).
5. **`k1` and `k2`** given (either) replace the derivation from `nsub`, `xt`, `vbx`, `gamma1`, `gamma2` (`b4temp.c` 1425); **`vth0`** given makes `vfb` follow from it, and left out it follows from `vfb` (`b4temp.c` 1475-1500).
6. **`toxe`, `toxp`, `dtox`** (with `mtrlmod` 0): two of the three give the third (`b4temp.c` 113-140); **`eot`, `toxp`, `dtox`** play the same part with `mtrlmod` 1 and `mtrlcompatmod` 1; with `mtrlmod` 1 and `mtrlcompatmod` 0, `toxp` is computed from `eot` at `vddeot` and `tempeot` (`b4temp.c` 2272-2395).
7. **The SOA limits** `vgs_max` ... `vbdr_max` are read by the safe-operating-area check (`b4soachk.c`), a reaction that writes a warning record (design section 4, `DEVsoaCheck`); they change no current.

### Fatal checks of `Bsim4`

The checks of `b4check.c` and `b4temp.c` that stop ngspice are the `where`s of the table: the one-param checks on their param, the body resistances on `rbsby0`, and the size-dependent checks (the binned values, the effective dimensions, the oxide thicknesses after their defaulting) on `vbdr_max`, the last param (design 3.5 rule 3). The other checks of `b4check.c` are warnings, and the model continues with the value (design 3.5 rule 2). Two fatal checks read the temperature of the run and so are no `where`: `u0temp <= 0` and `vsattemp <= 0` (`b4check.c` 223, 236); decision 9 below says how the module refuses them.

## `Bsim4V7(d, g, s, b)`

ngspice: element `M`, `level=14` or `54` with `version=4.7` (`bsim4v7/`, BSIM4.7.0). Its equations are those of `Bsim4` but for the changes 4.8 brought, which the module task (T124) lists from the difference of the two directories.

The params of `Bsim4` above, with these differences (from `models/bsim.md`, the section `bsim4v7`, and the setup of `bsim4v7/`):

- **Not params of `Bsim4V7`** (9): `mult_i`, `mult_q`, `mult_fn`, `ketac`, `lketac`, `wketac`, `pketac`, `gidlclamp`, `idovvds`.

- **Params whose declaration or default differs** (100):

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `sd` | `sd` | `Option<f64>` | m | Distance between neighbour fingers. | computed: left out, `2 * BSIM4v7dmcg` (`b4set.c`, `b4temp.c`) | none |
| `vddeot` | `vddeot` | `Option<f64>` | V | Voltage for extraction of Equivalent gate oxide thickness. | computed: left out, `(BSIM4v7type == NMOS) ? 1.5 : -1.5` (`b4set.c`, `b4temp.c`) | none |
| `toxp` | `toxp` | `Option<f64>` | m | Physical gate oxide thickness in meters. | option: the setup or the temperature update reads whether it is given; left out, `BSIM4v7toxe` | none |
| `toxm` | `toxm` | `Option<f64>` | m | Gate oxide thickness at which parameters are extracted. | option: the setup or the temperature update reads whether it is given; left out, `BSIM4v7toxe` | none |
| `dsub` | `dsub` | `Option<f64>` | — | DIBL coefficient in the subthreshold region. | computed: left out, `BSIM4v7drout` (`b4set.c`, `b4temp.c`) | none |
| `vth0` | `vth0` | `Option<f64>` | V | Threshold voltage. | option: the setup or the temperature update reads whether it is given; left out, `(BSIM4v7type == NMOS) ? 0.7 : -0.7` | none |
| `ua` | `ua` | `Option<f64>` | m/V | Linear gate dependence of mobility. | computed: left out, `((BSIM4v7mobMod == 2)) ? 1.0e-15 : 1.0e-9` (`b4set.c`, `b4temp.c`) | none |
| `uc` | `uc` | `Option<f64>` | m/V^2 | Body-bias dependence of mobility. | computed: left out, `(BSIM4v7mobMod == 1) ? -0.0465 : -0.0465e-9` (`b4set.c`, `b4temp.c`) | none |
| `uc1` | `uc1` | `Option<f64>` | m/(V^2 K) | Temperature coefficient of uc. | computed: left out, `(BSIM4v7mobMod == 1) ? -0.056 : -0.056e-9` (`b4set.c`, `b4temp.c`) | none |
| `u0` | `u0` | `Option<f64>` | m^2/(V s) | Low-field mobility at Tnom. | computed: left out, `(BSIM4v7type == NMOS) ? 0.067 : 0.025` (`b4set.c`, `b4temp.c`) | none |
| `eu` | `eu` | `Option<f64>` | — | Mobility exponent. | computed: left out, `(BSIM4v7type == NMOS) ? 1.67 : 1.0` (`b4set.c`, `b4temp.c`) | none |
| `ucs` | `ucs` | `Option<f64>` | — | Colombic scattering exponent. | computed: left out, `(BSIM4v7type == NMOS) ? 1.67 : 1.0` (`b4set.c`, `b4temp.c`) | none |
| `cgbo` | `cgbo` | `Option<f64>` | F/m | Gate-bulk overlap capacitance per length. | computed: left out, `2.0 * BSIM4v7dwc * BSIM4v7coxe` (`b4set.c`, `b4temp.c`) | none |
| `pbswgs` | `pbswgs` | `Option<f64>` | V | Source (gate side) sidewall junction capacitance built in potential. | computed: left out, `BSIM4v7SsidewallJctPotential` (`b4set.c`, `b4temp.c`) | none |
| `mjswgs` | `mjswgs` | `Option<f64>` | — | Source (gate side) sidewall junction capacitance grading coefficient. | computed: left out, `BSIM4v7SbulkJctSideGradingCoeff` (`b4set.c`, `b4temp.c`) | none |
| `cjswgs` | `cjswgs` | `Option<f64>` | F/m | Source (gate side) sidewall junction capacitance per unit width. | computed: left out, `BSIM4v7SunitLengthSidewallJctCap` (`b4set.c`, `b4temp.c`) | none |
| `jsd` | `jsd` | `Option<f64>` | A/m^2 | Bottom drain junction reverse saturation current density. | computed: left out, `BSIM4v7SjctSatCurDensity` (`b4set.c`, `b4temp.c`) | none |
| `jswd` | `jswd` | `Option<f64>` | A/m | Isolation edge sidewall drain junction reverse saturation current density. | computed: left out, `BSIM4v7SjctSidewallSatCurDensity` (`b4set.c`, `b4temp.c`) | none |
| `jswgd` | `jswgd` | `Option<f64>` | A/m | Gate edge drain junction reverse saturation current density. | computed: left out, `BSIM4v7SjctGateSidewallSatCurDensity` (`b4set.c`, `b4temp.c`) | none |
| `pbd` | `pbd` | `Option<f64>` | V | Drain junction built-in potential. | computed: left out, `BSIM4v7SbulkJctPotential` (`b4set.c`, `b4temp.c`) | none |
| `njd` | `njd` | `Option<f64>` | — | Drain junction emission coefficient. | computed: left out, `BSIM4v7SjctEmissionCoeff` (`b4set.c`, `b4temp.c`) | none |
| `xtid` | `xtid` | `Option<f64>` | — | Drainjunction current temperature exponent. | computed: left out, `BSIM4v7SjctTempExponent` (`b4set.c`, `b4temp.c`) | none |
| `mjd` | `mjd` | `Option<f64>` | — | Drain bottom junction capacitance grading coefficient. | computed: left out, `BSIM4v7SbulkJctBotGradingCoeff` (`b4set.c`, `b4temp.c`) | none |
| `pbswd` | `pbswd` | `Option<f64>` | V | Drain sidewall junction capacitance built in potential. | computed: left out, `BSIM4v7SsidewallJctPotential` (`b4set.c`, `b4temp.c`) | none |
| `mjswd` | `mjswd` | `Option<f64>` | — | Drain sidewall junction capacitance grading coefficient. | computed: left out, `BSIM4v7SbulkJctSideGradingCoeff` (`b4set.c`, `b4temp.c`) | none |
| `pbswgd` | `pbswgd` | `Option<f64>` | V | Drain (gate side) sidewall junction capacitance built in potential. | computed: left out, `BSIM4v7SGatesidewallJctPotential` (`b4set.c`, `b4temp.c`) | none |
| `mjswgd` | `mjswgd` | `Option<f64>` | — | Drain (gate side) sidewall junction capacitance grading coefficient. | computed: left out, `BSIM4v7SbulkJctGateSideGradingCoeff` (`b4set.c`, `b4temp.c`) | none |
| `cjd` | `cjd` | `Option<f64>` | F/m^2 | Drain bottom junction capacitance per unit area. | computed: left out, `BSIM4v7SunitAreaJctCap` (`b4set.c`, `b4temp.c`) | none |
| `cjswd` | `cjswd` | `Option<f64>` | F/m | Drain sidewall junction capacitance per unit periphery. | computed: left out, `BSIM4v7SunitLengthSidewallJctCap` (`b4set.c`, `b4temp.c`) | none |
| `cjswgd` | `cjswgd` | `Option<f64>` | F/m | Drain (gate side) sidewall junction capacitance per unit width. | computed: left out, `BSIM4v7SunitLengthGateSidewallJctCap` (`b4set.c`, `b4temp.c`) | none |
| `dmci` | `dmci` | `Option<f64>` | m | Distance of Mid-Contact to Isolation. | computed: left out, `BSIM4v7dmcg` (`b4set.c`, `b4temp.c`) | none |
| `llc` | `llc` | `Option<f64>` | m^(lln+1) | Length reduction parameter for CV. | computed: left out, `BSIM4v7Ll` (`b4set.c`, `b4temp.c`) | none |
| `lwc` | `lwc` | `Option<f64>` | m^(lwn+1) | Length reduction parameter for CV. | computed: left out, `BSIM4v7Lw` (`b4set.c`, `b4temp.c`) | none |
| `lwlc` | `lwlc` | `Option<f64>` | m^(lwn+lln+1) | Length reduction parameter for CV. | computed: left out, `BSIM4v7Lwl` (`b4set.c`, `b4temp.c`) | none |
| `wlc` | `wlc` | `Option<f64>` | m^(wln+1) | Width reduction parameter for CV. | computed: left out, `BSIM4v7Wl` (`b4set.c`, `b4temp.c`) | none |
| `wwc` | `wwc` | `Option<f64>` | m^(wwn+1) | Width reduction parameter for CV. | computed: left out, `BSIM4v7Ww` (`b4set.c`, `b4temp.c`) | none |
| `wwlc` | `wwlc` | `Option<f64>` | m^(wwn+wln+1) | Width reduction parameter for CV. | computed: left out, `BSIM4v7Wwl` (`b4set.c`, `b4temp.c`) | none |
| `ckappad` | `ckappad` | `Option<f64>` | V | D/G overlap C-V parameter. | computed: left out, `BSIM4v7ckappas` (`b4set.c`, `b4temp.c`) | none |
| `cf` | `cf` | `Option<f64>` | F/m | Fringe capacitance parameter. | computed: left out, `2.0 * BSIM4v7epsrox * EPS0 / PI * log(1.0 + 0.4e-6 / BSIM4v7toxe)` (`b4set.c`, `b4temp.c`) | none |
| `dwc` | `dwc` | `Option<f64>` | m | Delta W for C-V model. | computed: left out, `BSIM4v7Wint` (`b4set.c`, `b4temp.c`) | none |
| `dlc` | `dlc` | `Option<f64>` | m | Delta L for C-V model. | option: the setup or the temperature update reads whether it is given; left out, `BSIM4v7Lint` | none |
| `dlcig` | `dlcig` | `Option<f64>` | m | Delta L for Ig model. | option: the setup or the temperature update reads whether it is given; left out, `BSIM4v7Lint` | none |
| `dwj` | `dwj` | `Option<f64>` | m | Delta W for S/D junctions. | computed: left out, `BSIM4v7dwc` (`b4set.c`, `b4temp.c`) | none |
| `fgidl` | `fgidl` | `f64 = 0.0` | V | GIDL vb parameter. | default | none |
| `agisl` | `agisl` | `Option<f64>` | 1/Ω | Pre-exponential constant for GISL. | option (resolved by hand: see Decisions taken) | none |
| `bgisl` | `bgisl` | `Option<f64>` | V/m | Exponential constant for GISL. | option (resolved by hand: see Decisions taken) | none |
| `cgisl` | `cgisl` | `Option<f64>` | V^3 | Parameter for body-bias dependence of GISL. | option (resolved by hand: see Decisions taken) | none |
| `rgisl` | `rgisl` | `Option<f64>` | — | GISL vg parameter. | computed: left out, `BSIM4v7rgidl` (`b4set.c`, `b4temp.c`) | none |
| `kgisl` | `kgisl` | `Option<f64>` | V | GISL vb parameter. | computed: left out, `BSIM4v7kgidl` (`b4set.c`, `b4temp.c`) | none |
| `fgisl` | `fgisl` | `Option<f64>` | V | GISL vb parameter. | computed: left out, `BSIM4v7fgidl` (`b4set.c`, `b4temp.c`) | none |
| `egisl` | `egisl` | `Option<f64>` | V | Fitting parameter for Bandbending. | option (resolved by hand: see Decisions taken) | none |
| `aigc` | `aigc` | `Option<f64>` | (F s^2/g)^0.5/m | Parameter for Igc. | computed: left out, `(BSIM4v7type == NMOS) ? 1.36e-2 : 9.80e-3` (`b4set.c`, `b4temp.c`) | none |
| `bigc` | `bigc` | `Option<f64>` | (F s^2/g)^0.5/(m V) | Parameter for Igc. | computed: left out, `(BSIM4v7type == NMOS) ? 1.71e-3 : 7.59e-4` (`b4set.c`, `b4temp.c`) | none |
| `cigc` | `cigc` | `Option<f64>` | 1/V | Parameter for Igc. | computed: left out, `(BSIM4v7type == NMOS) ? 0.075 : 0.03` (`b4set.c`, `b4temp.c`) | none |
| `aigs` | `aigs` | `Option<f64>` | (F s^2/g)^0.5/m | Parameter for Igs. | option: the setup or the temperature update reads whether it is given; left out, `(BSIM4v7type == NMOS) ? 1.36e-2 : 9.80e-3` | none |
| `bigs` | `bigs` | `Option<f64>` | (F s^2/g)^0.5/(m V) | Parameter for Igs. | option: the setup or the temperature update reads whether it is given; left out, `(BSIM4v7type == NMOS) ? 1.71e-3 : 7.59e-4` | none |
| `cigs` | `cigs` | `Option<f64>` | 1/V | Parameter for Igs. | option: the setup or the temperature update reads whether it is given; left out, `(BSIM4v7type == NMOS) ? 0.075 : 0.03` | none |
| `aigd` | `aigd` | `Option<f64>` | (F s^2/g)^0.5/m | Parameter for Igd. | option: the setup or the temperature update reads whether it is given; left out, `(BSIM4v7type == NMOS) ? 1.36e-2 : 9.80e-3` | none |
| `bigd` | `bigd` | `Option<f64>` | (F s^2/g)^0.5/(m V) | Parameter for Igd. | option: the setup or the temperature update reads whether it is given; left out, `(BSIM4v7type == NMOS) ? 1.71e-3 : 7.59e-4` | none |
| `cigd` | `cigd` | `Option<f64>` | 1/V | Parameter for Igd. | option: the setup or the temperature update reads whether it is given; left out, `(BSIM4v7type == NMOS) ? 0.075 : 0.03` | none |
| `ijthdfwd` | `ijthdfwd` | `Option<f64>` | A | Forward drain diode forward limiting current. | computed: left out, `BSIM4v7ijthsfwd` (`b4set.c`, `b4temp.c`) | none |
| `ijthdrev` | `ijthdrev` | `Option<f64>` | A | Reverse drain diode forward limiting current. | computed: left out, `BSIM4v7ijthsrev` (`b4set.c`, `b4temp.c`) | none |
| `xjbvd` | `xjbvd` | `Option<f64>` | — | Fitting parameter for drain diode breakdown current. | computed: left out, `BSIM4v7xjbvs` (`b4set.c`, `b4temp.c`) | none |
| `bvd` | `bvd` | `Option<f64>` | V | Drain diode breakdown voltage. | computed: left out, `BSIM4v7bvs` (`b4set.c`, `b4temp.c`) | none |
| `jtsd` | `jtsd` | `Option<f64>` | A/m^2 | Drain bottom trap-assisted saturation current density. | computed: left out, `BSIM4v7jtss` (`b4set.c`, `b4temp.c`) | none |
| `jtsswd` | `jtsswd` | `Option<f64>` | A/m | Drain STI sidewall trap-assisted saturation current density. | computed: left out, `BSIM4v7jtssws` (`b4set.c`, `b4temp.c`) | none |
| `jtsswgd` | `jtsswgd` | `Option<f64>` | A/m | Drain gate-edge sidewall trap-assisted saturation current density. | computed: left out, `BSIM4v7jtsswgs` (`b4set.c`, `b4temp.c`) | none |
| `xtsd` | `xtsd` | `Option<f64>` | — | Power dependence of JTSD on temperature. | computed: left out, `BSIM4v7xtss` (`b4set.c`, `b4temp.c`) | none |
| `xtsswd` | `xtsswd` | `Option<f64>` | — | Power dependence of JTSSWD on temperature. | computed: left out, `BSIM4v7xtssws` (`b4set.c`, `b4temp.c`) | none |
| `xtsswgd` | `xtsswgd` | `Option<f64>` | — | Power dependence of JTSSWGD on temperature. | computed: left out, `BSIM4v7xtsswgs` (`b4set.c`, `b4temp.c`) | none |
| `vtsd` | `vtsd` | `Option<f64>` | V | Drain bottom trap-assisted voltage dependent parameter. | computed: left out, `BSIM4v7vtss` (`b4set.c`, `b4temp.c`) | `vtsd >= 0`, left out `vtss` (`b4check.c` 375: fatal) |
| `vtsswd` | `vtsswd` | `Option<f64>` | V | Drain STI sidewall trap-assisted voltage dependent parameter. | computed: left out, `BSIM4v7vtssws` (`b4set.c`, `b4temp.c`) | `vtsswd >= 0`, left out `vtssws` (`b4check.c` 387: fatal) |
| `vtsswgd` | `vtsswgd` | `Option<f64>` | V | Drain gate-edge sidewall trap-assisted voltage dependent parameter. | computed: left out, `BSIM4v7vtsswgs` (`b4set.c`, `b4temp.c`) | `vtsswgd >= 0`, left out `vtsswgs` (`b4check.c` 399: fatal) |
| `lk1` | `lk1` | `Option<f64>` | V^0.5 µm | Length dependence of k1. | option (resolved by hand: see Decisions taken) | none |
| `lk2` | `lk2` | `Option<f64>` | µm | Length dependence of k2. | option (resolved by hand: see Decisions taken) | none |
| `lagisl` | `lagisl` | `Option<f64>` | 1/Ω µm | Length dependence of agisl. | option (resolved by hand: see Decisions taken) | none |
| `lbgisl` | `lbgisl` | `Option<f64>` | V/m µm | Length dependence of bgisl. | option (resolved by hand: see Decisions taken) | none |
| `lcgisl` | `lcgisl` | `Option<f64>` | V^3 µm | Length dependence of cgisl. | option (resolved by hand: see Decisions taken) | none |
| `lrgisl` | `lrgisl` | `Option<f64>` | µm | Length dependence of rgisl. | option (resolved by hand: see Decisions taken) | none |
| `lkgisl` | `lkgisl` | `Option<f64>` | V µm | Length dependence of kgisl. | option (resolved by hand: see Decisions taken) | none |
| `lfgisl` | `lfgisl` | `Option<f64>` | V µm | Length dependence of fgisl. | option (resolved by hand: see Decisions taken) | none |
| `legisl` | `legisl` | `Option<f64>` | V µm | Length dependence of egisl. | option (resolved by hand: see Decisions taken) | none |
| `wk1` | `wk1` | `Option<f64>` | V^0.5 µm | Width dependence of k1. | option (resolved by hand: see Decisions taken) | none |
| `wk2` | `wk2` | `Option<f64>` | µm | Width dependence of k2. | option (resolved by hand: see Decisions taken) | none |
| `wagisl` | `wagisl` | `Option<f64>` | 1/Ω µm | Width dependence of agisl. | option (resolved by hand: see Decisions taken) | none |
| `wbgisl` | `wbgisl` | `Option<f64>` | V/m µm | Width dependence of bgisl. | option (resolved by hand: see Decisions taken) | none |
| `wcgisl` | `wcgisl` | `Option<f64>` | V^3 µm | Width dependence of cgisl. | option (resolved by hand: see Decisions taken) | none |
| `wrgisl` | `wrgisl` | `Option<f64>` | µm | Width dependence of rgisl. | option (resolved by hand: see Decisions taken) | none |
| `wkgisl` | `wkgisl` | `Option<f64>` | V µm | Width dependence of kgisl. | option (resolved by hand: see Decisions taken) | none |
| `wfgisl` | `wfgisl` | `Option<f64>` | V µm | Width dependence of fgisl. | option (resolved by hand: see Decisions taken) | none |
| `wegisl` | `wegisl` | `Option<f64>` | V µm | Width dependence of egisl. | option (resolved by hand: see Decisions taken) | none |
| `pk1` | `pk1` | `Option<f64>` | V^0.5 µm^2 | Cross-term dependence of k1. | option (resolved by hand: see Decisions taken) | none |
| `pk2` | `pk2` | `Option<f64>` | µm^2 | Cross-term dependence of k2. | option (resolved by hand: see Decisions taken) | none |
| `pagisl` | `pagisl` | `Option<f64>` | 1/Ω µm^2 | Cross-term dependence of agisl. | option (resolved by hand: see Decisions taken) | none |
| `pbgisl` | `pbgisl` | `Option<f64>` | V/m µm^2 | Cross-term dependence of bgisl. | option (resolved by hand: see Decisions taken) | none |
| `pcgisl` | `pcgisl` | `Option<f64>` | V^3 µm^2 | Cross-term dependence of cgisl. | option (resolved by hand: see Decisions taken) | none |
| `pegisl` | `pegisl` | `Option<f64>` | V µm^2 | Cross-term dependence of egisl. | option (resolved by hand: see Decisions taken) | none |
| `prgisl` | `prgisl` | `Option<f64>` | µm^2 | Cross-term dependence of rgisl. | option (resolved by hand: see Decisions taken) | none |
| `pkgisl` | `pkgisl` | `Option<f64>` | V µm^2 | Cross-term dependence of kgisl. | option (resolved by hand: see Decisions taken) | none |
| `pfgisl` | `pfgisl` | `Option<f64>` | V µm^2 | Cross-term dependence of fgisl. | option (resolved by hand: see Decisions taken) | none |

- **Selectors**: `mobmod` 0 to 3, `diomod`, `capmod` 0 to 2, `rdsmod`, `permod`, `rgeomod` 0 and 1, `fnoimod`, `acnqsmod`, `mtrlmod`, `mtrlcompatmod`, `wpemod` 0 and 1, `rbodymod` 0 to 2, `rgatemod` 0 to 3, `tnoimod` 0 to 2, `igcmod` 0 to 2, `igbmod` 0 and 1, `tempmod` 0 to 3 (`b4v7set.c`).
- `fgidl` defaults to 0, not 1, and `gidlclamp`, `idovvds`, `ketac` with its binning are 4.8 parameters `Bsim4V7` does not have (`gidlmod` is a 4.7 parameter).
- `icvds`, `icvgs`, `icvbs` are params of each version: ngspice gives the versions before 4.8 the vector `ic` alone, and design section 3.9 makes its three values these params (corrected by T124: T118 listed them as not params).

## `Bsim4V6(d, g, s, b)`

ngspice: element `M`, `level=14` or `54` with `version=4.6` (`bsim4v6/`, BSIM4.6.5).

The params of `Bsim4` above, with these differences (from `models/bsim.md`, the section `bsim4v6`, and the setup of `bsim4v6/`):

- **Not params of `Bsim4V6`** (66): `wnflag`, `mult_i`, `mult_q`, `mult_fn`, `mtrlcompatmod`, `gidlmod`, `ketac`, `dvtp2`, `dvtp3`, `dvtp4`, `dvtp5`, `tnfactor`, `teta0`, `tvoffcv`, `rgidl`, `kgidl`, `fgidl`, `rgisl`, `kgisl`, `fgisl`, `lketac`, `ldvtp2`, `ldvtp3`, `ldvtp4`, `ldvtp5`, `lrgidl`, `lkgidl`, `lfgidl`, `lrgisl`, `lkgisl`, `lfgisl`, `ltnfactor`, `lteta0`, `ltvoffcv`, `wketac`, `wdvtp2`, `wdvtp3`, `wdvtp4`, `wdvtp5`, `wrgidl`, `wkgidl`, `wfgidl`, `wrgisl`, `wkgisl`, `wfgisl`, `wtnfactor`, `wteta0`, `wtvoffcv`, `pketac`, `pdvtp2`, `pdvtp3`, `pdvtp4`, `pdvtp5`, `prgidl`, `pkgidl`, `pfgidl`, `prgisl`, `pkgisl`, `pfgisl`, `ptnfactor`, `pteta0`, `ptvoffcv`, `tnoic`, `rnoic`, `gidlclamp`, `idovvds`.

- **Params whose declaration or default differs** (87):

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `sd` | `sd` | `Option<f64>` | m | Distance between neighbour fingers. | computed: left out, `2 * BSIM4v6dmcg` (`b4set.c`, `b4temp.c`) | none |
| `vddeot` | `vddeot` | `Option<f64>` | V | Voltage for extraction of Equivalent gate oxide thickness. | computed: left out, `(BSIM4v6type == NMOS) ? 1.5 : -1.5` (`b4set.c`, `b4temp.c`) | none |
| `toxp` | `toxp` | `Option<f64>` | m | Physical gate oxide thickness in meters. | option: the setup or the temperature update reads whether it is given; left out, `BSIM4v6toxe` | none |
| `toxm` | `toxm` | `Option<f64>` | m | Gate oxide thickness at which parameters are extracted. | computed: left out, `BSIM4v6toxe` (`b4set.c`, `b4temp.c`) | none |
| `dsub` | `dsub` | `Option<f64>` | — | DIBL coefficient in the subthreshold region. | computed: left out, `BSIM4v6drout` (`b4set.c`, `b4temp.c`) | none |
| `vth0` | `vth0` | `Option<f64>` | V | Threshold voltage. | option: the setup or the temperature update reads whether it is given; left out, `(BSIM4v6type == NMOS) ? 0.7 : -0.7` | none |
| `ua` | `ua` | `Option<f64>` | m/V | Linear gate dependence of mobility. | computed: left out, `((BSIM4v6mobMod == 2)) ? 1.0e-15 : 1.0e-9` (`b4set.c`, `b4temp.c`) | none |
| `uc` | `uc` | `Option<f64>` | m/V^2 | Body-bias dependence of mobility. | computed: left out, `(BSIM4v6mobMod == 1) ? -0.0465 : -0.0465e-9` (`b4set.c`, `b4temp.c`) | none |
| `uc1` | `uc1` | `Option<f64>` | m/(V^2 K) | Temperature coefficient of uc. | computed: left out, `(BSIM4v6mobMod == 1) ? -0.056 : -0.056e-9` (`b4set.c`, `b4temp.c`) | none |
| `u0` | `u0` | `Option<f64>` | m^2/(V s) | Low-field mobility at Tnom. | computed: left out, `(BSIM4v6type == NMOS) ? 0.067 : 0.025` (`b4set.c`, `b4temp.c`) | none |
| `eu` | `eu` | `Option<f64>` | — | Mobility exponent. | computed: left out, `(BSIM4v6type == NMOS) ? 1.67 : 1.0` (`b4set.c`, `b4temp.c`) | none |
| `ucs` | `ucs` | `Option<f64>` | — | Colombic scattering exponent. | computed: left out, `(BSIM4v6type == NMOS) ? 1.67 : 1.0` (`b4set.c`, `b4temp.c`) | none |
| `cgbo` | `cgbo` | `Option<f64>` | F/m | Gate-bulk overlap capacitance per length. | computed: left out, `2.0 * BSIM4v6dwc * BSIM4v6coxe` (`b4set.c`, `b4temp.c`) | none |
| `pbswgs` | `pbswgs` | `Option<f64>` | V | Source (gate side) sidewall junction capacitance built in potential. | computed: left out, `BSIM4v6SsidewallJctPotential` (`b4set.c`, `b4temp.c`) | none |
| `mjswgs` | `mjswgs` | `Option<f64>` | — | Source (gate side) sidewall junction capacitance grading coefficient. | computed: left out, `BSIM4v6SbulkJctSideGradingCoeff` (`b4set.c`, `b4temp.c`) | none |
| `cjswgs` | `cjswgs` | `Option<f64>` | F/m | Source (gate side) sidewall junction capacitance per unit width. | computed: left out, `BSIM4v6SunitLengthSidewallJctCap` (`b4set.c`, `b4temp.c`) | none |
| `jsd` | `jsd` | `Option<f64>` | A/m^2 | Bottom drain junction reverse saturation current density. | computed: left out, `BSIM4v6SjctSatCurDensity` (`b4set.c`, `b4temp.c`) | none |
| `jswd` | `jswd` | `Option<f64>` | A/m | Isolation edge sidewall drain junction reverse saturation current density. | computed: left out, `BSIM4v6SjctSidewallSatCurDensity` (`b4set.c`, `b4temp.c`) | none |
| `jswgd` | `jswgd` | `Option<f64>` | A/m | Gate edge drain junction reverse saturation current density. | computed: left out, `BSIM4v6SjctGateSidewallSatCurDensity` (`b4set.c`, `b4temp.c`) | none |
| `pbd` | `pbd` | `Option<f64>` | V | Drain junction built-in potential. | computed: left out, `BSIM4v6SbulkJctPotential` (`b4set.c`, `b4temp.c`) | none |
| `njd` | `njd` | `Option<f64>` | — | Drain junction emission coefficient. | computed: left out, `BSIM4v6SjctEmissionCoeff` (`b4set.c`, `b4temp.c`) | none |
| `xtid` | `xtid` | `Option<f64>` | — | Drainjunction current temperature exponent. | computed: left out, `BSIM4v6SjctTempExponent` (`b4set.c`, `b4temp.c`) | none |
| `mjd` | `mjd` | `Option<f64>` | — | Drain bottom junction capacitance grading coefficient. | computed: left out, `BSIM4v6SbulkJctBotGradingCoeff` (`b4set.c`, `b4temp.c`) | none |
| `pbswd` | `pbswd` | `Option<f64>` | V | Drain sidewall junction capacitance built in potential. | computed: left out, `BSIM4v6SsidewallJctPotential` (`b4set.c`, `b4temp.c`) | none |
| `mjswd` | `mjswd` | `Option<f64>` | — | Drain sidewall junction capacitance grading coefficient. | computed: left out, `BSIM4v6SbulkJctSideGradingCoeff` (`b4set.c`, `b4temp.c`) | none |
| `pbswgd` | `pbswgd` | `Option<f64>` | V | Drain (gate side) sidewall junction capacitance built in potential. | computed: left out, `BSIM4v6SGatesidewallJctPotential` (`b4set.c`, `b4temp.c`) | none |
| `mjswgd` | `mjswgd` | `Option<f64>` | — | Drain (gate side) sidewall junction capacitance grading coefficient. | computed: left out, `BSIM4v6SbulkJctGateSideGradingCoeff` (`b4set.c`, `b4temp.c`) | none |
| `cjd` | `cjd` | `Option<f64>` | F/m^2 | Drain bottom junction capacitance per unit area. | computed: left out, `BSIM4v6SunitAreaJctCap` (`b4set.c`, `b4temp.c`) | none |
| `cjswd` | `cjswd` | `Option<f64>` | F/m | Drain sidewall junction capacitance per unit periphery. | computed: left out, `BSIM4v6SunitLengthSidewallJctCap` (`b4set.c`, `b4temp.c`) | none |
| `cjswgd` | `cjswgd` | `Option<f64>` | F/m | Drain (gate side) sidewall junction capacitance per unit width. | computed: left out, `BSIM4v6SunitLengthGateSidewallJctCap` (`b4set.c`, `b4temp.c`) | none |
| `dmci` | `dmci` | `Option<f64>` | m | Distance of Mid-Contact to Isolation. | computed: left out, `BSIM4v6dmcg` (`b4set.c`, `b4temp.c`) | none |
| `llc` | `llc` | `Option<f64>` | m^(lln+1) | Length reduction parameter for CV. | computed: left out, `BSIM4v6Ll` (`b4set.c`, `b4temp.c`) | none |
| `lwc` | `lwc` | `Option<f64>` | m^(lwn+1) | Length reduction parameter for CV. | computed: left out, `BSIM4v6Lw` (`b4set.c`, `b4temp.c`) | none |
| `lwlc` | `lwlc` | `Option<f64>` | m^(lwn+lln+1) | Length reduction parameter for CV. | computed: left out, `BSIM4v6Lwl` (`b4set.c`, `b4temp.c`) | none |
| `wlc` | `wlc` | `Option<f64>` | m^(wln+1) | Width reduction parameter for CV. | computed: left out, `BSIM4v6Wl` (`b4set.c`, `b4temp.c`) | none |
| `wwc` | `wwc` | `Option<f64>` | m^(wwn+1) | Width reduction parameter for CV. | computed: left out, `BSIM4v6Ww` (`b4set.c`, `b4temp.c`) | none |
| `wwlc` | `wwlc` | `Option<f64>` | m^(wwn+wln+1) | Width reduction parameter for CV. | computed: left out, `BSIM4v6Wwl` (`b4set.c`, `b4temp.c`) | none |
| `ckappad` | `ckappad` | `Option<f64>` | V | D/G overlap C-V parameter. | computed: left out, `BSIM4v6ckappas` (`b4set.c`, `b4temp.c`) | none |
| `cf` | `cf` | `Option<f64>` | F/m | Fringe capacitance parameter. | computed: left out, `2.0 * BSIM4v6epsrox * EPS0 / PI * log(1.0 + 0.4e-6 / BSIM4v6toxe)` (`b4set.c`, `b4temp.c`) | none |
| `dwc` | `dwc` | `Option<f64>` | m | Delta W for C-V model. | computed: left out, `BSIM4v6Wint` (`b4set.c`, `b4temp.c`) | none |
| `dlc` | `dlc` | `Option<f64>` | m | Delta L for C-V model. | option: the setup or the temperature update reads whether it is given; left out, `BSIM4v6Lint` | none |
| `dlcig` | `dlcig` | `Option<f64>` | m | Delta L for Ig model. | option: the setup or the temperature update reads whether it is given; left out, `BSIM4v6Lint` | none |
| `dwj` | `dwj` | `Option<f64>` | m | Delta W for S/D junctions. | computed: left out, `BSIM4v6dwc` (`b4set.c`, `b4temp.c`) | none |
| `agisl` | `agisl` | `Option<f64>` | 1/Ω | Pre-exponential constant for GISL. | option (resolved by hand: see Decisions taken) | none |
| `bgisl` | `bgisl` | `Option<f64>` | V/m | Exponential constant for GISL. | option (resolved by hand: see Decisions taken) | none |
| `cgisl` | `cgisl` | `Option<f64>` | V^3 | Parameter for body-bias dependence of GISL. | option (resolved by hand: see Decisions taken) | none |
| `egisl` | `egisl` | `Option<f64>` | V | Fitting parameter for Bandbending. | option (resolved by hand: see Decisions taken) | none |
| `aigc` | `aigc` | `Option<f64>` | (F s^2/g)^0.5/m | Parameter for Igc. | computed: left out, `(BSIM4v6type == NMOS) ? 1.36e-2 : 9.80e-3` (`b4set.c`, `b4temp.c`) | none |
| `bigc` | `bigc` | `Option<f64>` | (F s^2/g)^0.5/(m V) | Parameter for Igc. | computed: left out, `(BSIM4v6type == NMOS) ? 1.71e-3 : 7.59e-4` (`b4set.c`, `b4temp.c`) | none |
| `cigc` | `cigc` | `Option<f64>` | 1/V | Parameter for Igc. | computed: left out, `(BSIM4v6type == NMOS) ? 0.075 : 0.03` (`b4set.c`, `b4temp.c`) | none |
| `aigs` | `aigs` | `Option<f64>` | (F s^2/g)^0.5/m | Parameter for Igs. | option: the setup or the temperature update reads whether it is given; left out, `(BSIM4v6type == NMOS) ? 1.36e-2 : 9.80e-3` | none |
| `bigs` | `bigs` | `Option<f64>` | (F s^2/g)^0.5/(m V) | Parameter for Igs. | option: the setup or the temperature update reads whether it is given; left out, `(BSIM4v6type == NMOS) ? 1.71e-3 : 7.59e-4` | none |
| `cigs` | `cigs` | `Option<f64>` | 1/V | Parameter for Igs. | option: the setup or the temperature update reads whether it is given; left out, `(BSIM4v6type == NMOS) ? 0.075 : 0.03` | none |
| `aigd` | `aigd` | `Option<f64>` | (F s^2/g)^0.5/m | Parameter for Igd. | option: the setup or the temperature update reads whether it is given; left out, `(BSIM4v6type == NMOS) ? 1.36e-2 : 9.80e-3` | none |
| `bigd` | `bigd` | `Option<f64>` | (F s^2/g)^0.5/(m V) | Parameter for Igd. | option: the setup or the temperature update reads whether it is given; left out, `(BSIM4v6type == NMOS) ? 1.71e-3 : 7.59e-4` | none |
| `cigd` | `cigd` | `Option<f64>` | 1/V | Parameter for Igd. | option: the setup or the temperature update reads whether it is given; left out, `(BSIM4v6type == NMOS) ? 0.075 : 0.03` | none |
| `ijthdfwd` | `ijthdfwd` | `Option<f64>` | A | Forward drain diode forward limiting current. | computed: left out, `BSIM4v6ijthsfwd` (`b4set.c`, `b4temp.c`) | none |
| `ijthdrev` | `ijthdrev` | `Option<f64>` | A | Reverse drain diode forward limiting current. | computed: left out, `BSIM4v6ijthsrev` (`b4set.c`, `b4temp.c`) | none |
| `xjbvd` | `xjbvd` | `Option<f64>` | — | Fitting parameter for drain diode breakdown current. | computed: left out, `BSIM4v6xjbvs` (`b4set.c`, `b4temp.c`) | none |
| `bvd` | `bvd` | `Option<f64>` | V | Drain diode breakdown voltage. | computed: left out, `BSIM4v6bvs` (`b4set.c`, `b4temp.c`) | none |
| `jtsd` | `jtsd` | `Option<f64>` | A/m^2 | Drain bottom trap-assisted saturation current density. | computed: left out, `BSIM4v6jtss` (`b4set.c`, `b4temp.c`) | none |
| `jtsswd` | `jtsswd` | `Option<f64>` | A/m | Drain STI sidewall trap-assisted saturation current density. | computed: left out, `BSIM4v6jtssws` (`b4set.c`, `b4temp.c`) | none |
| `jtsswgd` | `jtsswgd` | `Option<f64>` | A/m | Drain gate-edge sidewall trap-assisted saturation current density. | computed: left out, `BSIM4v6jtsswgs` (`b4set.c`, `b4temp.c`) | none |
| `xtsd` | `xtsd` | `Option<f64>` | — | Power dependence of JTSD on temperature. | computed: left out, `BSIM4v6xtss` (`b4set.c`, `b4temp.c`) | none |
| `xtsswd` | `xtsswd` | `Option<f64>` | — | Power dependence of JTSSWD on temperature. | computed: left out, `BSIM4v6xtssws` (`b4set.c`, `b4temp.c`) | none |
| `xtsswgd` | `xtsswgd` | `Option<f64>` | — | Power dependence of JTSSWGD on temperature. | computed: left out, `BSIM4v6xtsswgs` (`b4set.c`, `b4temp.c`) | none |
| `vtsd` | `vtsd` | `Option<f64>` | V | Drain bottom trap-assisted voltage dependent parameter. | computed: left out, `BSIM4v6vtss` (`b4set.c`, `b4temp.c`) | `vtsd >= 0`, left out `vtss` (`b4check.c` 375: fatal) |
| `vtsswd` | `vtsswd` | `Option<f64>` | V | Drain STI sidewall trap-assisted voltage dependent parameter. | computed: left out, `BSIM4v6vtssws` (`b4set.c`, `b4temp.c`) | `vtsswd >= 0`, left out `vtssws` (`b4check.c` 387: fatal) |
| `vtsswgd` | `vtsswgd` | `Option<f64>` | V | Drain gate-edge sidewall trap-assisted voltage dependent parameter. | computed: left out, `BSIM4v6vtsswgs` (`b4set.c`, `b4temp.c`) | `vtsswgd >= 0`, left out `vtsswgs` (`b4check.c` 399: fatal) |
| `lk1` | `lk1` | `Option<f64>` | V^0.5 µm | Length dependence of k1. | option (resolved by hand: see Decisions taken) | none |
| `lk2` | `lk2` | `Option<f64>` | µm | Length dependence of k2. | option (resolved by hand: see Decisions taken) | none |
| `lagisl` | `lagisl` | `Option<f64>` | 1/Ω µm | Length dependence of agisl. | option (resolved by hand: see Decisions taken) | none |
| `lbgisl` | `lbgisl` | `Option<f64>` | V/m µm | Length dependence of bgisl. | option (resolved by hand: see Decisions taken) | none |
| `lcgisl` | `lcgisl` | `Option<f64>` | V^3 µm | Length dependence of cgisl. | option (resolved by hand: see Decisions taken) | none |
| `legisl` | `legisl` | `Option<f64>` | V µm | Length dependence of egisl. | option (resolved by hand: see Decisions taken) | none |
| `wk1` | `wk1` | `Option<f64>` | V^0.5 µm | Width dependence of k1. | option (resolved by hand: see Decisions taken) | none |
| `wk2` | `wk2` | `Option<f64>` | µm | Width dependence of k2. | option (resolved by hand: see Decisions taken) | none |
| `wagisl` | `wagisl` | `Option<f64>` | 1/Ω µm | Width dependence of agisl. | option (resolved by hand: see Decisions taken) | none |
| `wbgisl` | `wbgisl` | `Option<f64>` | V/m µm | Width dependence of bgisl. | option (resolved by hand: see Decisions taken) | none |
| `wcgisl` | `wcgisl` | `Option<f64>` | V^3 µm | Width dependence of cgisl. | option (resolved by hand: see Decisions taken) | none |
| `wegisl` | `wegisl` | `Option<f64>` | V µm | Width dependence of egisl. | option (resolved by hand: see Decisions taken) | none |
| `pk1` | `pk1` | `Option<f64>` | V^0.5 µm^2 | Cross-term dependence of k1. | option (resolved by hand: see Decisions taken) | none |
| `pk2` | `pk2` | `Option<f64>` | µm^2 | Cross-term dependence of k2. | option (resolved by hand: see Decisions taken) | none |
| `pagisl` | `pagisl` | `Option<f64>` | 1/Ω µm^2 | Cross-term dependence of agisl. | option (resolved by hand: see Decisions taken) | none |
| `pbgisl` | `pbgisl` | `Option<f64>` | V/m µm^2 | Cross-term dependence of bgisl. | option (resolved by hand: see Decisions taken) | none |
| `pcgisl` | `pcgisl` | `Option<f64>` | V^3 µm^2 | Cross-term dependence of cgisl. | option (resolved by hand: see Decisions taken) | none |
| `pegisl` | `pegisl` | `Option<f64>` | V µm^2 | Cross-term dependence of egisl. | option (resolved by hand: see Decisions taken) | none |

- **Selectors**: `mobmod` 0 to 3, `diomod`, `capmod` 0 to 2, `rdsmod`, `permod`, `rgeomod` 0 and 1, `fnoimod`, `tnoimod` 0 and 1, `trnqsmod`, `acnqsmod`, `wpemod` 0 and 1, `rbodymod` 0 to 2, `rgatemod` 0 to 3, `igcmod` 0 to 2, `igbmod` 0 and 1, `tempmod` 0 to 3 (`b4v6set.c`).
- No `mtrlcompatmod` and none of the 4.7 additions (the new GIDL/GISL parameters, `tnfactor`, `teta0`, `tvoffcv`, `dvtp2` to `dvtp5`, ...): the list above names each.

## `Bsim4V5(d, g, s, b)`

ngspice: element `M`, `level=14` or `54` with `version=4.5` (`bsim4v5/`, BSIM4.5.0).

The params of `Bsim4` above, with these differences (from `models/bsim.md`, the section `bsim4v5`, and the setup of `bsim4v5/`):

- **Not params of `Bsim4V5`** (144): `wnflag`, `mult_i`, `mult_q`, `mult_fn`, `cvchargemod`, `mtrlmod`, `mtrlcompatmod`, `gidlmod`, `eot`, `vddeot`, `tempeot`, `leffeot`, `weffeot`, `ados`, `bdos`, `ketac`, `phig`, `epsrgate`, `easub`, `epsrsub`, `ni0sub`, `bg0sub`, `tbgasub`, `tbgbsub`, `dvtp2`, `dvtp3`, `dvtp4`, `dvtp5`, `ucs`, `ucste`, `minvcv`, `voffcvl`, `tnfactor`, `teta0`, `tvoffcv`, `dlcigd`, `rgidl`, `kgidl`, `fgidl`, `agisl`, `bgisl`, `cgisl`, `rgisl`, `kgisl`, `fgisl`, `egisl`, `aigs`, `bigs`, `cigs`, `aigd`, `bigd`, `cigd`, `jtweff`, `njtsd`, `njtsswd`, `njtsswgd`, `tnjtsd`, `tnjtsswd`, `tnjtsswgd`, `lketac`, `ldvtp2`, `ldvtp3`, `ldvtp4`, `ldvtp5`, `lucste`, `lminvcv`, `lrgidl`, `lkgidl`, `lfgidl`, `lagisl`, `lbgisl`, `lcgisl`, `lrgisl`, `lkgisl`, `lfgisl`, `legisl`, `laigs`, `lbigs`, `lcigs`, `laigd`, `lbigd`, `lcigd`, `lucs`, `ltnfactor`, `lteta0`, `ltvoffcv`, `wketac`, `wdvtp2`, `wdvtp3`, `wdvtp4`, `wdvtp5`, `wucste`, `wminvcv`, `wrgidl`, `wkgidl`, `wfgidl`, `wagisl`, `wbgisl`, `wcgisl`, `wrgisl`, `wkgisl`, `wfgisl`, `wegisl`, `waigs`, `wbigs`, `wcigs`, `waigd`, `wbigd`, `wcigd`, `wucs`, `wtnfactor`, `wteta0`, `wtvoffcv`, `pketac`, `pdvtp2`, `pdvtp3`, `pdvtp4`, `pdvtp5`, `pucste`, `pminvcv`, `prgidl`, `pkgidl`, `pfgidl`, `pagisl`, `pbgisl`, `pcgisl`, `pegisl`, `prgisl`, `pkgisl`, `pfgisl`, `paigs`, `pbigs`, `pcigs`, `paigd`, `pbigd`, `pcigd`, `pucs`, `ptnfactor`, `pteta0`, `ptvoffcv`, `tnoic`, `rnoic`, `gidlclamp`, `idovvds`.

- **Params whose declaration or default differs** (68):

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `sd` | `sd` | `Option<f64>` | m | Distance between neighbour fingers. | option: the setup or the temperature update reads whether it is given; left out, `0.0` | none |
| `toxp` | `toxp` | `Option<f64>` | m | Physical gate oxide thickness in meters. | option: the setup or the temperature update reads whether it is given; left out, `BSIM4v5toxe` | none |
| `toxm` | `toxm` | `Option<f64>` | m | Gate oxide thickness at which parameters are extracted. | computed: left out, `BSIM4v5toxe` (`b4set.c`, `b4temp.c`) | none |
| `dsub` | `dsub` | `Option<f64>` | — | DIBL coefficient in the subthreshold region. | computed: left out, `BSIM4v5drout` (`b4set.c`, `b4temp.c`) | none |
| `vth0` | `vth0` | `Option<f64>` | V | Threshold voltage. | option: the setup or the temperature update reads whether it is given; left out, `(BSIM4v5type == NMOS) ? 0.7 : -0.7` | none |
| `ua` | `ua` | `Option<f64>` | m/V | Linear gate dependence of mobility. | computed: left out, `(BSIM4v5mobMod == 2) ? 1.0e-15 : 1.0e-9` (`b4set.c`, `b4temp.c`) | none |
| `uc` | `uc` | `Option<f64>` | m/V^2 | Body-bias dependence of mobility. | computed: left out, `(BSIM4v5mobMod == 1) ? -0.0465 : -0.0465e-9` (`b4set.c`, `b4temp.c`) | none |
| `uc1` | `uc1` | `Option<f64>` | m/(V^2 K) | Temperature coefficient of uc. | computed: left out, `(BSIM4v5mobMod == 1) ? -0.056 : -0.056e-9` (`b4set.c`, `b4temp.c`) | none |
| `ud` | `ud` | `f64 = 100000000000000.0` | 1/m^2 | Coulomb scattering factor of mobility. | default | none |
| `u0` | `u0` | `Option<f64>` | m^2/(V s) | Low-field mobility at Tnom. | computed: left out, `(BSIM4v5type == NMOS) ? 0.067 : 0.025` (`b4set.c`, `b4temp.c`) | none |
| `eu` | `eu` | `Option<f64>` | — | Mobility exponent. | computed: left out, `(BSIM4v5type == NMOS) ? 1.67 : 1.0` (`b4set.c`, `b4temp.c`) | none |
| `cgbo` | `cgbo` | `Option<f64>` | F/m | Gate-bulk overlap capacitance per length. | computed: left out, `2.0 * BSIM4v5dwc * BSIM4v5coxe` (`b4set.c`, `b4temp.c`) | none |
| `pbswgs` | `pbswgs` | `Option<f64>` | V | Source (gate side) sidewall junction capacitance built in potential. | computed: left out, `BSIM4v5SsidewallJctPotential` (`b4set.c`, `b4temp.c`) | none |
| `mjswgs` | `mjswgs` | `Option<f64>` | — | Source (gate side) sidewall junction capacitance grading coefficient. | computed: left out, `BSIM4v5SbulkJctSideGradingCoeff` (`b4set.c`, `b4temp.c`) | none |
| `cjswgs` | `cjswgs` | `Option<f64>` | F/m | Source (gate side) sidewall junction capacitance per unit width. | computed: left out, `BSIM4v5SunitLengthSidewallJctCap` (`b4set.c`, `b4temp.c`) | none |
| `jsd` | `jsd` | `Option<f64>` | A/m^2 | Bottom drain junction reverse saturation current density. | computed: left out, `BSIM4v5SjctSatCurDensity` (`b4set.c`, `b4temp.c`) | none |
| `jswd` | `jswd` | `Option<f64>` | A/m | Isolation edge sidewall drain junction reverse saturation current density. | computed: left out, `BSIM4v5SjctSidewallSatCurDensity` (`b4set.c`, `b4temp.c`) | none |
| `jswgd` | `jswgd` | `Option<f64>` | A/m | Gate edge drain junction reverse saturation current density. | computed: left out, `BSIM4v5SjctGateSidewallSatCurDensity` (`b4set.c`, `b4temp.c`) | none |
| `pbd` | `pbd` | `Option<f64>` | V | Drain junction built-in potential. | computed: left out, `BSIM4v5SbulkJctPotential` (`b4set.c`, `b4temp.c`) | none |
| `njd` | `njd` | `Option<f64>` | — | Drain junction emission coefficient. | computed: left out, `BSIM4v5SjctEmissionCoeff` (`b4set.c`, `b4temp.c`) | none |
| `xtid` | `xtid` | `Option<f64>` | — | Drainjunction current temperature exponent. | computed: left out, `BSIM4v5SjctTempExponent` (`b4set.c`, `b4temp.c`) | none |
| `mjd` | `mjd` | `Option<f64>` | — | Drain bottom junction capacitance grading coefficient. | computed: left out, `BSIM4v5SbulkJctBotGradingCoeff` (`b4set.c`, `b4temp.c`) | none |
| `pbswd` | `pbswd` | `Option<f64>` | V | Drain sidewall junction capacitance built in potential. | computed: left out, `BSIM4v5SsidewallJctPotential` (`b4set.c`, `b4temp.c`) | none |
| `mjswd` | `mjswd` | `Option<f64>` | — | Drain sidewall junction capacitance grading coefficient. | computed: left out, `BSIM4v5SbulkJctSideGradingCoeff` (`b4set.c`, `b4temp.c`) | none |
| `pbswgd` | `pbswgd` | `Option<f64>` | V | Drain (gate side) sidewall junction capacitance built in potential. | computed: left out, `BSIM4v5SGatesidewallJctPotential` (`b4set.c`, `b4temp.c`) | none |
| `mjswgd` | `mjswgd` | `Option<f64>` | — | Drain (gate side) sidewall junction capacitance grading coefficient. | computed: left out, `BSIM4v5SbulkJctGateSideGradingCoeff` (`b4set.c`, `b4temp.c`) | none |
| `cjd` | `cjd` | `Option<f64>` | F/m^2 | Drain bottom junction capacitance per unit area. | computed: left out, `BSIM4v5SunitAreaJctCap` (`b4set.c`, `b4temp.c`) | none |
| `cjswd` | `cjswd` | `Option<f64>` | F/m | Drain sidewall junction capacitance per unit periphery. | computed: left out, `BSIM4v5SunitLengthSidewallJctCap` (`b4set.c`, `b4temp.c`) | none |
| `cjswgd` | `cjswgd` | `Option<f64>` | F/m | Drain (gate side) sidewall junction capacitance per unit width. | computed: left out, `BSIM4v5SunitLengthGateSidewallJctCap` (`b4set.c`, `b4temp.c`) | none |
| `vfb` | `vfb` | `Option<f64>` | V | Flat Band Voltage. | option (resolved by hand: see Decisions taken) | none |
| `dmci` | `dmci` | `Option<f64>` | m | Distance of Mid-Contact to Isolation. | computed: left out, `BSIM4v5dmcg` (`b4set.c`, `b4temp.c`) | none |
| `llc` | `llc` | `Option<f64>` | m^(lln+1) | Length reduction parameter for CV. | computed: left out, `BSIM4v5Ll` (`b4set.c`, `b4temp.c`) | none |
| `lwc` | `lwc` | `Option<f64>` | m^(lwn+1) | Length reduction parameter for CV. | computed: left out, `BSIM4v5Lw` (`b4set.c`, `b4temp.c`) | none |
| `lwlc` | `lwlc` | `Option<f64>` | m^(lwn+lln+1) | Length reduction parameter for CV. | computed: left out, `BSIM4v5Lwl` (`b4set.c`, `b4temp.c`) | none |
| `wlc` | `wlc` | `Option<f64>` | m^(wln+1) | Width reduction parameter for CV. | computed: left out, `BSIM4v5Wl` (`b4set.c`, `b4temp.c`) | none |
| `wwc` | `wwc` | `Option<f64>` | m^(wwn+1) | Width reduction parameter for CV. | computed: left out, `BSIM4v5Ww` (`b4set.c`, `b4temp.c`) | none |
| `wwlc` | `wwlc` | `Option<f64>` | m^(wwn+wln+1) | Width reduction parameter for CV. | computed: left out, `BSIM4v5Wwl` (`b4set.c`, `b4temp.c`) | none |
| `ckappad` | `ckappad` | `Option<f64>` | V | D/G overlap C-V parameter. | computed: left out, `BSIM4v5ckappas` (`b4set.c`, `b4temp.c`) | none |
| `cf` | `cf` | `Option<f64>` | F/m | Fringe capacitance parameter. | computed: left out, `2.0 * BSIM4v5epsrox * EPS0 / PI * log(1.0 + 0.4e-6 / BSIM4v5toxe)` (`b4set.c`, `b4temp.c`) | none |
| `dwc` | `dwc` | `Option<f64>` | m | Delta W for C-V model. | computed: left out, `BSIM4v5Wint` (`b4set.c`, `b4temp.c`) | none |
| `dlc` | `dlc` | `Option<f64>` | m | Delta L for C-V model. | option: the setup or the temperature update reads whether it is given; left out, `BSIM4v5Lint` | none |
| `dlcig` | `dlcig` | `Option<f64>` | m | Delta L for Ig model. | computed: left out, `BSIM4v5Lint` (`b4set.c`, `b4temp.c`) | none |
| `dwj` | `dwj` | `Option<f64>` | m | Delta W for S/D junctions. | computed: left out, `BSIM4v5dwc` (`b4set.c`, `b4temp.c`) | none |
| `aigc` | `aigc` | `Option<f64>` | (F s^2/g)^0.5/m | Parameter for Igc. | computed: left out, `(BSIM4v5type == NMOS) ? 1.36e-2 : 9.80e-3` (`b4set.c`, `b4temp.c`) | none |
| `bigc` | `bigc` | `Option<f64>` | (F s^2/g)^0.5/(m V) | Parameter for Igc. | computed: left out, `(BSIM4v5type == NMOS) ? 1.71e-3 : 7.59e-4` (`b4set.c`, `b4temp.c`) | none |
| `cigc` | `cigc` | `Option<f64>` | 1/V | Parameter for Igc. | computed: left out, `(BSIM4v5type == NMOS) ? 0.075 : 0.03` (`b4set.c`, `b4temp.c`) | none |
| `aigsd` | `aigsd` | `Option<f64>` | (F s^2/g)^0.5/m | Parameter for Igs,d. | computed: left out, `(BSIM4v5type == NMOS) ? 1.36e-2 : 9.80e-3` (`b4set.c`, `b4temp.c`) | none |
| `bigsd` | `bigsd` | `Option<f64>` | (F s^2/g)^0.5/(m V) | Parameter for Igs,d. | computed: left out, `(BSIM4v5type == NMOS) ? 1.71e-3 : 7.59e-4` (`b4set.c`, `b4temp.c`) | none |
| `cigsd` | `cigsd` | `Option<f64>` | 1/V | Parameter for Igs,d. | computed: left out, `(BSIM4v5type == NMOS) ? 0.075 : 0.03` (`b4set.c`, `b4temp.c`) | none |
| `ijthdfwd` | `ijthdfwd` | `Option<f64>` | A | Forward drain diode forward limiting current. | computed: left out, `BSIM4v5ijthsfwd` (`b4set.c`, `b4temp.c`) | none |
| `ijthdrev` | `ijthdrev` | `Option<f64>` | A | Reverse drain diode forward limiting current. | computed: left out, `BSIM4v5ijthsrev` (`b4set.c`, `b4temp.c`) | none |
| `xjbvd` | `xjbvd` | `Option<f64>` | — | Fitting parameter for drain diode breakdown current. | computed: left out, `BSIM4v5xjbvs` (`b4set.c`, `b4temp.c`) | none |
| `bvd` | `bvd` | `Option<f64>` | V | Drain diode breakdown voltage. | computed: left out, `BSIM4v5bvs` (`b4set.c`, `b4temp.c`) | none |
| `jtsd` | `jtsd` | `Option<f64>` | A/m^2 | Drain bottom trap-assisted saturation current density. | computed: left out, `BSIM4v5jtss` (`b4set.c`, `b4temp.c`) | none |
| `jtsswd` | `jtsswd` | `Option<f64>` | A/m | Drain STI sidewall trap-assisted saturation current density. | computed: left out, `BSIM4v5jtssws` (`b4set.c`, `b4temp.c`) | none |
| `jtsswgd` | `jtsswgd` | `Option<f64>` | A/m | Drain gate-edge sidewall trap-assisted saturation current density. | computed: left out, `BSIM4v5jtsswgs` (`b4set.c`, `b4temp.c`) | none |
| `xtsd` | `xtsd` | `Option<f64>` | — | Power dependence of JTSD on temperature. | computed: left out, `BSIM4v5xtss` (`b4set.c`, `b4temp.c`) | none |
| `xtsswd` | `xtsswd` | `Option<f64>` | — | Power dependence of JTSSWD on temperature. | computed: left out, `BSIM4v5xtssws` (`b4set.c`, `b4temp.c`) | none |
| `xtsswgd` | `xtsswgd` | `Option<f64>` | — | Power dependence of JTSSWGD on temperature. | computed: left out, `BSIM4v5xtsswgs` (`b4set.c`, `b4temp.c`) | none |
| `vtsd` | `vtsd` | `Option<f64>` | V | Drain bottom trap-assisted voltage dependent parameter. | computed: left out, `BSIM4v5vtss` (`b4set.c`, `b4temp.c`) | `vtsd >= 0`, left out `vtss` (`b4check.c` 375: fatal) |
| `vtsswd` | `vtsswd` | `Option<f64>` | V | Drain STI sidewall trap-assisted voltage dependent parameter. | computed: left out, `BSIM4v5vtssws` (`b4set.c`, `b4temp.c`) | `vtsswd >= 0`, left out `vtssws` (`b4check.c` 387: fatal) |
| `vtsswgd` | `vtsswgd` | `Option<f64>` | V | Drain gate-edge sidewall trap-assisted voltage dependent parameter. | computed: left out, `BSIM4v5vtsswgs` (`b4set.c`, `b4temp.c`) | `vtsswgd >= 0`, left out `vtsswgs` (`b4check.c` 399: fatal) |
| `lk1` | `lk1` | `Option<f64>` | V^0.5 µm | Length dependence of k1. | option (resolved by hand: see Decisions taken) | none |
| `lk2` | `lk2` | `Option<f64>` | µm | Length dependence of k2. | option (resolved by hand: see Decisions taken) | none |
| `wk1` | `wk1` | `Option<f64>` | V^0.5 µm | Width dependence of k1. | option (resolved by hand: see Decisions taken) | none |
| `wk2` | `wk2` | `Option<f64>` | µm | Width dependence of k2. | option (resolved by hand: see Decisions taken) | none |
| `pk1` | `pk1` | `Option<f64>` | V^0.5 µm^2 | Cross-term dependence of k1. | option (resolved by hand: see Decisions taken) | none |
| `pk2` | `pk2` | `Option<f64>` | µm^2 | Cross-term dependence of k2. | option (resolved by hand: see Decisions taken) | none |

- **Selectors**: `mobmod` 0 to 2, `diomod`, `capmod` 0 to 2, `rdsmod`, `permod`, `rgeomod` 0 and 1, `fnoimod`, `tnoimod` 0 and 1, `trnqsmod`, `acnqsmod`, `wpemod` 0 and 1, `rbodymod` 0 to 2, `rgatemod` 0 to 3, `igcmod` 0 to 2, `igbmod` 0 and 1, `tempmod` 0 to 2 (`b4v5set.c`).
- `ud` defaults to 1e14 (the mobility parameter of 4.5), not 0; there is no material model (`mtrlmod`, `eot`, `phig`, ...).

## Ngspice parameters of BSIM4 with no param

| ngspice | Device | Row of design section 3.9 |
| --- | --- | --- |
| `version` | bsim4 | `level-version`: the module |
| `nmos`, `pmos` | bsim4 | `type-keyword`: the param `polarity` |
| `ic` (the vector of initial conditions) | bsim4 | `ic-vector`: the scalar params `icvds`, `icvgs`, `icvbs` |
| `sens_*` | bsim4 | `sens` |
| `version` | bsim4v7 | `level-version`: the module |
| `nmos`, `pmos` | bsim4v7 | `type-keyword`: the param `polarity` |
| `ic` (the vector of initial conditions) | bsim4v7 | `ic-vector`: the scalar params `icvds`, `icvgs`, `icvbs` |
| `sens_*` | bsim4v7 | `sens` |
| `version` | bsim4v6 | `level-version`: the module |
| `nmos`, `pmos` | bsim4v6 | `type-keyword`: the param `polarity` |
| `ic` (the vector of initial conditions) | bsim4v6 | `ic-vector`: the scalar params `icvds`, `icvgs`, `icvbs` |
| `sens_*` | bsim4v6 | `sens` |
| `version` | bsim4v5 | `level-version`: the module |
| `nmos`, `pmos` | bsim4v5 | `type-keyword`: the param `polarity` |
| `ic` (the vector of initial conditions) | bsim4v5 | `ic-vector`: the scalar params `icvds`, `icvgs`, `icvbs` |
| `sens_*` | bsim4v5 | `sens` |

## Decisions taken (BSIM4)

1. **The module is the version.** `Bsim4` is BSIM4.8.3, what ngspice-47 runs for `level=14` or `54` with no `version` and for any `version` that starts with `4.8`; `version` is no param (design 3.1 rule 1). The branches of 4.8.0 in the sources (`b4set.c` 358, `b4temp.c` 1375, `b4noi.c` 369, 421, 448) are dead: `b4set.c` 207 tests `!strncmp(version, "4.8", 3)` first, so every `4.8*` string runs as 4.8.3 (measured: `version` 4.8.0, 4.8.1, 4.8.2, 4.8.3, 4.80 and none give the same `v(d)` and `onoise_total`; 4.9 is refused). A 4.8.0 card is placed on `Bsim4` with ngspice's own answer (deviations.md, BSIM4-7; corrected in fix round 1, review sm-e).
2. **One param for a name in both tables** (design 3.2 rule 3): `rbdb`, `rbsb`, `rbpb`, `rbps`, `rbpd`, `xgw`, `ngcon`, `trnqsmod`, `acnqsmod`, `rbodymod`, `rgatemod`, `geomod` (and `rgeomod` in the earlier versions). ngspice's instance value replaces the model's; here the placement replaces what the card bound, the same effect. Their given-ness in the map is that copy and nothing else, so they are `f64 = default` and `i32 = default`.
3. **A selector outside its values** is replaced by the default, in a body `let`, as ngspice's setup does with a warning (design 3.5 rule 2). For the instance selectors ngspice falls back to the model's value; with one param that value is the default. `geomod` outside 0 to 10 is not replaced: ngspice warns and continues with zero areas, perimeters and diffusion resistances (`b4geo.c` 150-151, 259-260), and the module computes the same zeros (corrected in fix round 1, review sm-e finding 17).
4. **Temperature.** BSIM4 has no instance `temp` in ngspice, so the module has none (name fidelity, design 6.4); its temperature is the run's, `device_kelvin(None, 0.0)`. ngspice-47 accepts `dtemp` and no equation of BSIM4 reads it (`b4set.c` 2374 defaults it, `b4par.c` 169 stores it, `b4ask.c` returns it; `b4temp.c` 96, `b4ld.c` 1133 and `b4noi.c` 536-538 read `ckt->CKTtemp`; the same in `bsim4v7`, `bsim4v6`, `bsim4v5`): the module keeps `dtemp` as a param, says so in its `///`, and reads the run temperature, the noise's included (measured: `dtemp` 0 and 80 give the same `i(vd)`).
5. **`m`** is `Option<f64>`: left out `multiplicity()`, else 1 (design 3.7 rule 4); `mult_i`, `mult_q`, `mult_fn` are the variability factors of the current, the charge and the flicker noise, `mult_fn` left out `mult_i`.
6. **The unit of a binning param** (`l...`, `w...`, `p...` of 160 parameters) is the unit of its base times µm (`l`, `w`) or µm² (`p`): `binunit` 1, the default, bins over `1e-6 / leff`. With `binunit` 0 the factor is m or m².
7. **`given-ness read` and `computed default` rows are `Option`**, resolved in the body in ngspice's order (`b4set.c`, then `b4temp.c`); the one exception is the instance copy of decision 2. The binned `aigs`, `aigd`, `bigs`, ... are `f64 = 0.0`: `b4set.c` 650-700 replaces them by the binned `aigsd` (`bigsd`, `cigsd`) unless `aigsd` is left out and `aigs` or `aigd` is given, and the body makes that replacement.
8. **`wnflag`** is a param read by no equation: ngspice reads it to choose a bin by `w / nf` (`inp2m.c`), which in MSL is the binning function of the card (design 3.6 rule 4); the module carries it so that the function can read it. `wnflag`, `lmin`, `lmax`, `wmin` and `wmax` are read only by binning, by no equation of the module; the `wnflag` cells hold a binning function over two aliases `Card1`, `Card2`, not the module.
9. **The two fatal checks that read the run's temperature** (`u0temp <= 0`, `vsattemp <= 0`, `b4check.c` 223, 236) are not `where`s: the module refuses them where the run's temperature is known. ngspice refuses the instance before the operating point; the module's refusal is the run's (`P0001`-class is for forms; this is a value), written by the model task (T119) with the form the language gives for a refusal at the start of a run, and reported if it has none.
10. **`tnoimod` 1 and the noise analysis.** ngspice creates the `drain` and `source` nodes for `tnoimod` 1 only when the deck holds a noise analysis (`b4set.c` 2436), and then, with no resistance, stamps 1e3 S (`b4temp.c` 2065). The module has the two signals always; their branch is that conductance under `analysis(Analysis::Noise)` with `tnoimod` 1, and a short otherwise.
11. **The SOA limits** keep ngspice's declarations; the `given-ness read` ones are `Option`, and the check (T122) places its warning only for a limit that is given, as `b4soachk.c` does.
12. **The fatal checks** are the `where`s of the table; the size-dependent ones are one `where` on the last param, `vbdr_max`, through the function `bsim4_size_checks_pass` of the model file, which restates the effective dimensions and the binning of `b4temp.c` (design 3.5 rules 1, 3, 4).
13. **Doping given in 1/m^3.** The model setters of every version multiply `ndep` and its bins above 1e20, and `nsd`, `ngate` and their bins above 1e23, by 1e-6 (`b4mpar.c` 283-300, 1560-1578, 2184-2202, 2808-2826; `b4v7mpar.c` 279-294, `b4v6mpar.c` 270-285, `b4v5mpar.c` 198-213 and their bins), except that before 4.8 the base `nsd` and `ngate` are rescaled only above 1.000001e24 (`b4v7mpar.c` 286, 292, `b4v6mpar.c` 277, 283, `b4v5mpar.c` 205, 211; cells `doping_nsd_below_old_limit`, `doping_ngate_below_old_limit`): the module reads each through `doping_per_cubic_centimetre`, in the body and in the size check of the `where` (design 3.5).
14. **`rgeomod` in the earlier versions is the instance's.** `Bsim4V7`, `Bsim4V6` and `Bsim4V5` read `rgeomod` as the instance param: a value other than 0 and 1 takes the model's value, 0 when the card does not give one (`b4v7set.c` 2285-2291, `b4v6set.c` 2134-2140, `b4v5set.c` 1780-1786). A card that gives an invalid model `rgeomod` (which ngspice makes 1, `b4v7set.c` 142-147) is not expressed by the one param; the twins place `rgeomod` on the instance.

<!-- bsim4 sections: end (T118) -->

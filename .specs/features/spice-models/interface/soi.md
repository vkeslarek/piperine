# Interface page: soi (`std::spice::soi`)

The page of the family `soi`: one section per module, one row per param. Written by T128 from design 3, `interface-review.md`, `models/soi.md` and `models/parameters.tsv`, and the ngspice-47 setup, temperature and parameter files of each device, by `tools/interface.py` (the rules it applies are the list under "Decisions taken"). Columns as in `passive.md`: *Param* is the MSL name, *ngspice* the ngspice name, *Unit* is `—` for a pure number.

## `Soi3(d, gf, s, gb)`

ngspice: element `M`, `.model ... nsoi|psoi level=60` (`soi3/`). STAG, the thick-film SOI model of Southampton: front gate `gf`, back gate `gb`, the body `b`, and the thermal network of up to five stages (`rt`, `ct`, `rt1`..`rt4`, `ct1`..`ct4`) behind the temperature node. The equations are written once in the private module `Soi3Device(d, gf, s, gb, b, t)`; the terminal lists ngspice accepts are the public modules below.

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `polarity` | `nsoi`, `psoi` | `Soi3Polarity = Soi3Polarity::Nsoi` | — | The type keyword of the model card: `nsoi`, `psoi`. | default (ngspice has no default: the card names one) | none |
| `l` | `l` | `Option<f64>` | m | Length. | computed | none |
| `w` | `w` | `Option<f64>` | m | Width. | computed | none |
| `m` | `m` | `Option<f64>` | — | Parallel Multiplier. | option | none |
| `as_` | `as` | `Option<f64>` | m^2 | Source area. | option | none |
| `ad` | `ad` | `Option<f64>` | m^2 | Drain area. | option | none |
| `ab` | `ab` | `Option<f64>` | m^2 | Body area. | option | none |
| `nrd` | `nrd` | `f64 = 1.0` | — | Drain squares. | default | none |
| `nrs` | `nrs` | `f64 = 1.0` | — | Source squares. | default | none |
| `off` | `off` | `bool = false` | — | Device initially off. | flag | none |
| `icvds` | `icvds` | `Option<f64>` | V | Initial D-S voltage. | option | none |
| `icvgfs` | `icvgfs` | `Option<f64>` | V | Initial GF-S voltage. | option | none |
| `icvgbs` | `icvgbs` | `Option<f64>` | V | Initial GB-S voltage. | option | none |
| `icvbs` | `icvbs` | `Option<f64>` | V | Initial B-S voltage. | option | none |
| `temp` | `temp` | `Option<f64>` | °C | Instance temperature. | option | none |
| `rt` | `rt` | `Option<f64>` | K/W | Instance Lumped Thermal Resistance. | option | none |
| `ct` | `ct` | `Option<f64>` | J/K | Instance Lumped Thermal Capacitance. | option | none |
| `rt1` | `rt1` | `f64 = 0.0` | K/W | Second Thermal Resistance. | default | none |
| `ct1` | `ct1` | `f64 = 0.0` | J/K | Second Thermal Capacitance. | default | none |
| `rt2` | `rt2` | `f64 = 0.0` | K/W | Third Thermal Resistance. | default | none |
| `ct2` | `ct2` | `f64 = 0.0` | J/K | Third Thermal Capacitance. | default | none |
| `rt3` | `rt3` | `f64 = 0.0` | K/W | Fourth Thermal Resistance. | default | none |
| `ct3` | `ct3` | `f64 = 0.0` | J/K | Fourth Thermal Capacitance. | default | none |
| `rt4` | `rt4` | `f64 = 0.0` | K/W | Fifth Thermal Resistance. | default | none |
| `ct4` | `ct4` | `f64 = 0.0` | J/K | Fifth Thermal Capacitance. | default | none |
| `vto` | `vto` | `Option<f64>` | V | Threshold voltage. | option | none |
| `vfbf` | `vfbf` | `Option<f64>` | V | Flat band voltage. | option | none |
| `kp` | `kp` | `Option<f64>` | A/V^2 | Transconductance parameter. | option | none |
| `gamma` | `gamma` | `Option<f64>` | V^0.5 | Body Factor. | option | none |
| `phi` | `phi` | `Option<f64>` | V | Surface potential. | computed | none |
| `lambda` | `lambda` | `Option<f64>` | m/V | Channel length modulation. | option | none |
| `theta` | `theta` | `f64 = 0.0` | 1/V | Vertical field mobility degradation. | default | none |
| `rd` | `rd` | `Option<f64>` | Ω | Drain ohmic resistance. | option | none |
| `rs` | `rs` | `Option<f64>` | Ω | Source ohmic resistance. | option | none |
| `cbd` | `cbd` | `Option<f64>` | F | B-D junction capacitance. | option | none |
| `cbs` | `cbs` | `Option<f64>` | F | B-S junction capacitance. | option | none |
| `is` | `is` | `f64 = 0.0` | A | Bulk junction sat. current. | default | none |
| `is1` | `is1` | `f64 = 0.0` | A | 2nd Bulk junction sat. current. | default | none |
| `pb` | `pb` | `f64 = 0.8` | V | Bulk junction potential. | default | none |
| `cgfso` | `cgfso` | `Option<f64>` | F/m | Front Gate-source overlap cap. | option | none |
| `cgfdo` | `cgfdo` | `Option<f64>` | F/m | Front Gate-drain overlap cap. | option | none |
| `cgfbo` | `cgfbo` | `Option<f64>` | F/m | Front Gate-bulk overlap cap. | option | none |
| `cgbso` | `cgbso` | `Option<f64>` | F/m | Back Gate-source overlap cap. | option | none |
| `cgbdo` | `cgbdo` | `Option<f64>` | F/m | Back Gate-drain overlap cap. | option | none |
| `cgbbo` | `cgbbo` | `Option<f64>` | F/m | Back Gate-bulk overlap cap. | option | none |
| `rsh` | `rsh` | `Option<f64>` | Ω/□ | Sheet resistance. | option | none |
| `cj` | `cj` | `Option<f64>` | F/m^2 | Side junction cap per area. | option | none |
| `mj` | `mj` | `f64 = 0.5` | — | Side grading coefficient. | default | none |
| `js` | `js` | `f64 = 1e-10` | A/m^2 | Bulk jct. sat. current density. | default | none |
| `js1` | `js1` | `f64 = 0.0` | A/m^2 | 2nd Bulk jct. sat. current density. | default | none |
| `tof` | `tof` | `f64`, required | m | Front Oxide thickness. | required: ngspice refuses a card that leaves out `tof`, `tob` or `tb` or gives one as 0 ("device film thickness must be supplied", `soi3temp.c` 90-101) | `tof != 0.0` |
| `tob` | `tob` | `f64`, required | m | Back Oxide thickness. | required: ngspice refuses a card that leaves out `tof`, `tob` or `tb` or gives one as 0 ("device film thickness must be supplied", `soi3temp.c` 90-101) | `tob != 0.0` |
| `tb` | `tb` | `f64`, required | m | Bulk film thickness. | required: ngspice refuses a card that leaves out `tof`, `tob` or `tb` or gives one as 0 ("device film thickness must be supplied", `soi3temp.c` 90-101) | `tb != 0.0` |
| `ld` | `ld` | `f64 = 0.0` | m | Lateral diffusion. | default | none |
| `u0` | `u0` | `Option<f64>` | cm^2/(V s) | Surface mobility. | option: left out, 600 when `kp` is left out too, else 0 | none |
| `fc` | `fc` | `f64 = 0.5` | — | Forward bias jct. fit parm. | default | none |
| `kox` | `kox` | `f64 = 1.4` | W/(m K) | Oxide thermal conductivity. | default | none |
| `shsi` | `shsi` | `f64 = 700.0` | J/(kg K) | Specific heat of silicon. | default | none |
| `dsi` | `dsi` | `f64 = 2330.0` | kg/m^3 | Density of silicon. | default | none |
| `nsub` | `nsub` | `Option<f64>` | 1/cm^3 | Substrate doping. | option | `nsub.is_none() \|\| nsub.unwrap_or(0.0) * 1e6 > INTRINSIC_DENSITY` |
| `tpg` | `tpg` | `Option<i32>` | — | Gate type. | option: left out, 1 when the flat-band voltage is computed from `nsub`, else 0 | none |
| `nqff` | `nqff` | `f64 = 0.0` | 1/cm^2 | Front fixed oxide charge density. | default | none |
| `nqfb` | `nqfb` | `f64 = 0.0` | 1/cm^2 | Back fixed oxide charge density. | default | none |
| `nssf` | `nssf` | `f64 = 0.0` | 1/cm^2 | Front surface state density. | default | none |
| `nssb` | `nssb` | `f64 = 0.0` | 1/cm^2 | Back surface state density. | default | none |
| `tnom` | `tnom` | `f64 = 27.0` | °C | Parameter measurement temp. | computed (ngspice: the run's nominal temperature, design 3.4 rule 6) | none |
| `kf` | `kf` | `f64 = 0.0` | — | Flicker noise coefficient. | default | none |
| `af` | `af` | `f64 = 1.0` | — | Flicker noise exponent. | default | none |
| `sigma` | `sigma` | `f64 = 0.0` | — | DIBL coefficient. | default | none |
| `chifb` | `chifb` | `f64 = 0.0` | V/K | Temperature coeff of flatband voltage. | default | none |
| `chiphi` | `chiphi` | `f64 = 0.0` | V/K | Temperature coeff of PHI. | default | none |
| `deltaw` | `deltaw` | `f64 = 0.0` | — | Narrow width factor. | default | none |
| `deltal` | `deltal` | `f64 = 0.0` | — | Short channel factor. | default | none |
| `vsat` | `vsat` | `f64 = 0.0` | m/s | Saturation velocity. | default | none |
| `k` | `k` | `f64 = 1.5` | — | Thermal exponent. | default | none |
| `lx` | `lx` | `Option<f64>` | m | Channel length modulation (alternative). | option | none |
| `vp` | `vp` | `f64 = 0.0` | V | Channel length modulation (alt. empirical). | default | none |
| `eta` | `eta` | `f64 = 1.0` | — | Impact ionization field adjustment factor. | default | none |
| `alpha0` | `alpha0` | `f64 = 0.0` | m/V | First impact ionisation coeff (alpha0). | default | none |
| `beta0` | `beta0` | `f64 = 1920000.0` | V | Second impact ionisation coeff (beta0). | default | none |
| `lm` | `lm` | `f64 = 0.0` | m | Impact ion. drain region length. | default | none |
| `lm1` | `lm1` | `f64 = 0.0` | — | Impact ion. drain region length coeff. | default | none |
| `lm2` | `lm2` | `f64 = 0.0` | — | Impact ion. drain region length coeff. | default | none |
| `etad` | `etad` | `f64 = 1.0` | — | Diode ideality factor. | default | none |
| `etad1` | `etad1` | `f64 = 1.0` | — | 2nd Diode ideality factor. | default | none |
| `chibeta` | `chibeta` | `f64 = 0.0` | 1/K | Impact ionisation temperature coefficient. | default | none |
| `vfbb` | `vfbb` | `Option<f64>` | V | Back Flat band voltage. | option | none |
| `gammab` | `gammab` | `Option<f64>` | V^0.5 | Back Body Factor. | option | none |
| `chid` | `chid` | `Option<f64>` | — | Junction temperature factor. | computed | none |
| `chid1` | `chid1` | `Option<f64>` | — | 2nd Junction temperature factor. | computed | none |
| `dvt` | `dvt` | `i32 = 1` | — | Switch for temperature dependence of vt in diodes. | default | none |
| `nlev` | `nlev` | `i32 = 0` | — | Level switch for flicker noise model. | default | none |
| `betabjt` | `betabjt` | `f64 = 0.0` | — | Beta for BJT. | default | none |
| `tauf` | `tauf` | `f64 = 0.0` | s | Forward tau for BJT. | default | none |
| `taur` | `taur` | `f64 = 0.0` | s | Reverse tau for BJT. | default | none |
| `betaexp` | `betaexp` | `f64 = 2.0` | — | Exponent for Beta of BJT. | default | none |
| `tauexp` | `tauexp` | `f64 = 0.0` | — | Exponent for Transit time of BJT. | default | none |
| `rsw` | `rsw` | `f64 = 0.0` | Ω μm | Source resistance width scaling factor. | default | none |
| `rdw` | `rdw` | `f64 = 0.0` | Ω μm | Drain resistance width scaling factor. | default | none |
| `fmin` | `fmin` | `f64 = 0.0` | m | Minimum feature size of technology. | default | none |
| `vtex` | `vtex` | `Option<f64>` | V | Extracted threshold voltage. | option | none |
| `vdex` | `vdex` | `f64 = 0.0` | V | Drain bias at which vtex extracted. | default | none |
| `delta0` | `delta0` | `f64 = 0.0` | — | Surface potential factor for vtex conversion. | default | none |
| `csf` | `csf` | `f64 = 0.5` | — | Saturation region charge sharing factor. | default | none |
| `nplus` | `nplus` | `f64 = 1e20` | 1/cm^3 | Doping concentration of N+ or P+ regions. | default | none |
| `rta` | `rta` | `Option<f64>` | K m^2/W | Thermal resistance area scaling factor. | option | none |
| `cta` | `cta` | `Option<f64>` | J/(K m^2) | Thermal capacitance area scaling factor. | option | none |
| `mexp` | `mexp` | `f64 = 0.0` | — | Exponent for CLM smoothing. | default | none |
| `body_port` | — | `bool = false` | — | Whether the body `b` is a terminal, bound by the variant module (a param of the private `Soi3Device` only); the terminal lists are those the model task reads from `soi3set.c`. | structural | none |
| `thermal_port` | — | `bool = false` | — | Whether the temperature node `t` is a terminal or the module's own node, bound by the variant module (a param of the private `Soi3Device` only). | structural | none |

### The terminal lists of `Soi3`

Each list of terminals ngspice accepts is a module (design 3.1 rule 4). Every module below has the params of the table above, row for row, except the structural rows (`body`, `body_port`, `substrate_port`, `thermal_port`), which it binds; it places the private device module with the terminals it lacks as its own internal nodes. `t` is of the nature `Thermal`; the others are `Electrical`.

| Module | Terminals | ngspice's node list |
| --- | --- | --- |
| `Soi3` | `d, gf, s, gb` | four nodes: the body floats; the thermal network ends in the module's own temperature node |
| `Soi3Body` | `d, gf, s, gb, b` | five nodes: the body `b` a terminal |
| `Soi3BodySelfHeating` | `d, gf, s, gb, b, t` | six nodes: the body and the temperature node `t`; the one list ngspice-47 runs (with four or five nodes `soi3set.c` passes the node -1 to the matrix and ngspice asserts) |

## `Bsim3SoiPd(d, g, s, e)`

ngspice: element `M`, `.model ... nmos|pmos level=57` (`bsim3soi_pd/`). BSIM3SOI 2.2.3, partially depleted: the floating or contacted body with its diode, bipolar, recombination, tunnelling, GIDL and impact-ionization currents, the gate tunnelling current, self-heating and the charges of each `capmod`. The equations are written once in the private module `Bsim3SoiPdDevice(d, g, s, e, p, b, t)`; the six terminal lists ngspice accepts are the public modules below.

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `polarity` | `nmos`, `pmos` | `MosfetPolarity = MosfetPolarity::Nmos` | — | The type keyword of the model card: `nmos`, `pmos`. | default (ngspice has no default: the card names one) | none |
| `l` | `l` | `f64 = 5e-06` | m | Length. | default | none |
| `w` | `w` | `f64 = 5e-06` | m | Width. | default | none |
| `m` | `m` | `Option<f64>` | — | Parallel Multiplier. | option | none |
| `ad` | `ad` | `f64 = 0.0` | m^2 | Drain area. | default | none |
| `as_` | `as` | `f64 = 0.0` | m^2 | Source area. | default | none |
| `pd` | `pd` | `f64 = 0.0` | m | Drain perimeter. | default | none |
| `ps` | `ps` | `f64 = 0.0` | m | Source perimeter. | default | none |
| `nrd` | `nrd` | `f64 = 1.0` | — | Number of squares in drain. | default | none |
| `nrs` | `nrs` | `f64 = 1.0` | — | Number of squares in source. | default | none |
| `off` | `off` | `bool = false` | — | Device is initially off. | flag | none |
| `bjtoff` | `bjtoff` | `i32 = 0` | — | BJT on/off flag. | default | none |
| `debug` | `debug` | `i32 = 0` | — | BJT on/off flag. | default | none |
| `rth0` | `rth0` | `f64 = 0.0` | K m/W | Instance Thermal Resistance. | default | none |
| `cth0` | `cth0` | `f64 = 0.0` | J/K | Instance Thermal Capacitance. | default | none |
| `nrb` | `nrb` | `f64 = 1.0` | — | Number of squares in body. | default | none |
| `frbody` | `frbody` | `f64 = 1.0` | — | Layout dependent body-resistance coefficient. | default | none |
| `nbc` | `nbc` | `f64 = 0.0` | — | Number of body contact isolation edge. | default | none |
| `nseg` | `nseg` | `f64 = 1.0` | — | Number segments for width partitioning. | default | none |
| `pdbcp` | `pdbcp` | `f64 = 0.0` | m | Perimeter length for bc parasitics at drain side. | default | none |
| `psbcp` | `psbcp` | `f64 = 0.0` | m | Perimeter length for bc parasitics at source side. | default | none |
| `agbcp` | `agbcp` | `f64 = 0.0` | m^2 | Gate to body overlap area for bc parasitics. | default | none |
| `aebcp` | `aebcp` | `f64 = 0.0` | m^2 | Substrate to body overlap area for bc prasitics. | default | none |
| `vbsusr` | `vbsusr` | `Option<f64>` | V | Vbs specified by user. | option | none |
| `capmod` | `capmod` | `i32 = 2` | — | Capacitance model selector. | default | none |
| `mobmod` | `mobmod` | `i32 = 1` | — | Mobility model selector. | default | none |
| `noimod` | `noimod` | `i32 = 1` | — | Noise model selector. | default | none |
| `paramchk` | `paramchk` | `i32 = 0` | — | Model parameter checking selector. | default | none |
| `binunit` | `binunit` | `i32 = 1` | — | Bin unit selector. | default | none |
| `tox` | `tox` | `f64 = 100.0e-10` | m | Gate oxide thickness in meters. | default | `tox > 0.0` |
| `dtoxcv` | `dtoxcv` | `f64 = 0.0` | m | Delta oxide thickness in meters in CapMod3. | default | `tox - dtoxcv > 0.0` |
| `cdsc` | `cdsc` | `f64 = 0.00024` | F/m^2 | Drain/Source and channel coupling capacitance. | default | none |
| `cdscb` | `cdscb` | `f64 = 0.0` | F/(V m^2) | Body-bias dependence of cdsc. | default | none |
| `cdscd` | `cdscd` | `f64 = 0.0` | F/(V m^2) | Drain-bias dependence of cdsc. | default | none |
| `cit` | `cit` | `f64 = 0.0` | F/m^2 | Interface state capacitance. | default | none |
| `nfactor` | `nfactor` | `f64 = 1.0` | — | Subthreshold swing Coefficient. | default | none |
| `vsat` | `vsat` | `f64 = 80000.0` | m/s | Saturation velocity at tnom. | default | none |
| `at` | `at` | `f64 = 33000.0` | m/s | Temperature coefficient of vsat. | default | none |
| `a0` | `a0` | `f64 = 1.0` | — | Non-uniform depletion width effect coefficient. | default | none |
| `ags` | `ags` | `f64 = 0.0` | 1/V | Gate bias coefficient of Abulk. | default | none |
| `a1` | `a1` | `f64 = 0.0` | 1/V | Non-saturation effect coefficient. | default | none |
| `a2` | `a2` | `f64 = 1.0` | — | Non-saturation effect coefficient. | default | none |
| `keta` | `keta` | `f64 = -0.6` | 1/V | Body-bias coefficient of non-uniform depletion width effect. | default | none |
| `nsub` | `nsub` | `f64 = 6e16` | 1/cm^3 | Substrate doping concentration with polarity. | default | none |
| `nch` | `nch` | `Option<f64>` | 1/cm^3 | Channel doping concentration. | option | none |
| `ngate` | `ngate` | `f64 = 0.0` | 1/cm^3 | Poly-gate doping concentration. | default | none |
| `gamma1` | `gamma1` | `Option<f64>` | V^0.5 | Vth body coefficient. | option | none |
| `gamma2` | `gamma2` | `Option<f64>` | V^0.5 | Vth body coefficient. | option | none |
| `vbx` | `vbx` | `Option<f64>` | V | Vth transition body Voltage. | option | none |
| `vbm` | `vbm` | `f64 = -3.0` | V | Maximum body voltage. | default | none |
| `xt` | `xt` | `f64 = 1.55e-7` | m | Doping depth. | default | none |
| `k1` | `k1` | `Option<f64>` | V^0.5 | Bulk effect coefficient 1. | option | none |
| `kt1` | `kt1` | `f64 = -0.11` | V | Temperature coefficient of Vth. | default | none |
| `kt1l` | `kt1l` | `f64 = 0.0` | V m | Temperature coefficient of Vth. | default | none |
| `kt2` | `kt2` | `f64 = 0.022` | — | Body-coefficient of kt1. | default | none |
| `k2` | `k2` | `Option<f64>` | — | Bulk effect coefficient 2. | option | none |
| `k3` | `k3` | `f64 = 0.0` | — | Narrow width effect coefficient. | default | none |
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
| `dsub` | `dsub` | `Option<f64>` | — | DIBL coefficient in the subthreshold region. | computed | none |
| `vth0` | `vth0` | `Option<f64>` | V | Threshold voltage. | option | none |
| `ua` | `ua` | `f64 = 2.25e-09` | m/V | Linear gate dependence of mobility. | default | none |
| `ua1` | `ua1` | `f64 = 4.31e-09` | m/(V K) | Temperature coefficient of ua. | default | none |
| `ub` | `ub` | `f64 = 5.87e-19` | (m/V)^2 | Quadratic gate dependence of mobility. | default | none |
| `ub1` | `ub1` | `f64 = -7.61e-18` | (m/V)^2/K | Temperature coefficient of ub. | default | none |
| `uc` | `uc` | `Option<f64>` | 1/V | Body-bias dependence of mobility. | computed | none |
| `uc1` | `uc1` | `Option<f64>` | 1/(V K) | Temperature coefficient of uc. | computed | none |
| `u0` | `u0` | `Option<f64>` | m^2/(V s) | Low-field mobility at Tnom. | computed | none |
| `ute` | `ute` | `f64 = -1.5` | — | Temperature coefficient of mobility. | default | none |
| `voff` | `voff` | `f64 = -0.08` | V | Threshold voltage offset. | default | none |
| `tnom` | `tnom` | `f64 = 27.0` | °C | Parameter measurement temperature. | computed (ngspice: the run's nominal temperature, design 3.4 rule 6) | none |
| `cgso` | `cgso` | `Option<f64>` | F/m | Gate-source overlap capacitance per width. | option | none |
| `cgdo` | `cgdo` | `Option<f64>` | F/m | Gate-drain overlap capacitance per width. | option | none |
| `xpart` | `xpart` | `f64 = 0.0` | — | Channel charge partitioning. | default | none |
| `delta` | `delta` | `f64 = 0.01` | V | Effective Vds parameter. | default | none |
| `rsh` | `rsh` | `f64 = 0.0` | Ω/□ | Source-drain sheet resistance. | default | none |
| `rdsw` | `rdsw` | `f64 = 100.0` | Ω μm | Source-drain resistance per width. | default | none |
| `prwg` | `prwg` | `f64 = 0.0` | 1/V | Gate-bias effect on parasitic resistance. | default | none |
| `prwb` | `prwb` | `f64 = 0.0` | 1/V^0.5 | Body-effect on parasitic resistance. | default | none |
| `prt` | `prt` | `f64 = 0.0` | Ω μm | Temperature coefficient of parasitic resistance. | default | none |
| `eta0` | `eta0` | `f64 = 0.08` | — | Subthreshold region DIBL coefficient. | default | none |
| `etab` | `etab` | `f64 = -0.07` | 1/V | Subthreshold region DIBL coefficient. | default | none |
| `pclm` | `pclm` | `f64 = 1.3` | — | Channel length modulation Coefficient. | default | none |
| `pdiblc1` | `pdiblc1` | `f64 = 0.39` | — | Drain-induced barrier lowering coefficient. | default | none |
| `pdiblc2` | `pdiblc2` | `f64 = 0.0086` | — | Drain-induced barrier lowering coefficient. | default | none |
| `pdiblcb` | `pdiblcb` | `f64 = 0.0` | 1/V | Body-effect on drain-induced barrier lowering. | default | none |
| `pvag` | `pvag` | `f64 = 0.0` | — | Gate dependence of output resistance parameter. | default | none |
| `shmod` | `shmod` | `i32 = 0` | — | Self heating mode selector. | default | none |
| `tbox` | `tbox` | `f64 = 3e-7` | m | Back gate oxide thickness in meters. | default | `tbox > 0.0` |
| `tsi` | `tsi` | `f64 = 1e-07` | m | Silicon-on-insulator thickness in meters. | default | none |
| `xj` | `xj` | `Option<f64>` | m | Junction Depth. | computed | none |
| `ngidl` | `ngidl` | `f64 = 1.2` | V | GIDL first parameter. | default | none |
| `agidl` | `agidl` | `f64 = 0.0` | 1/Ω | GIDL second parameter. | default | none |
| `bgidl` | `bgidl` | `f64 = 0.0` | V/m | GIDL third parameter. | default | none |
| `ndiode` | `ndiode` | `f64 = 1.0` | — | Diode non-ideality factor. | default | none |
| `xbjt` | `xbjt` | `f64 = 1.0` | — | Temperature coefficient for Isbjt. | default | none |
| `xdif` | `xdif` | `Option<f64>` | — | Temperature coefficient for Isdif. | computed | none |
| `xrec` | `xrec` | `f64 = 1.0` | — | Temperature coefficient for Isrec. | default | none |
| `xtun` | `xtun` | `f64 = 0.0` | — | Temperature coefficient for Istun. | default | none |
| `pbswg` | `pbswg` | `f64 = 0.7` | V | Source/drain (gate side) sidewall junction capacitance built in potential. | default | none |
| `mjswg` | `mjswg` | `f64 = 0.5` | — | Source/drain (gate side) sidewall junction capacitance grading coefficient. | default | none |
| `cjswg` | `cjswg` | `f64 = 1e-10` | F/m | Source/drain (gate side) sidewall junction capacitance per unit width. | default | none |
| `lint` | `lint` | `f64 = 0.0` | m | Length reduction parameter. | default | none |
| `ll` | `ll` | `f64 = 0.0` | m^lln | Length reduction parameter. | default | none |
| `llc` | `llc` | `f64 = 0.0` | m^lln | Length reduction parameter. | default | none |
| `lln` | `lln` | `f64 = 1.0` | — | Length reduction parameter. | default | none |
| `lw` | `lw` | `f64 = 0.0` | m^lwn | Length reduction parameter. | default | none |
| `lwc` | `lwc` | `f64 = 0.0` | m^lwn | Length reduction parameter. | default | none |
| `lwn` | `lwn` | `f64 = 1.0` | — | Length reduction parameter. | default | none |
| `lwl` | `lwl` | `f64 = 0.0` | m^(lwn+lln) | Length reduction parameter. | default | none |
| `lwlc` | `lwlc` | `f64 = 0.0` | m^(lwn+lln) | Length reduction parameter. | default | none |
| `wr` | `wr` | `f64 = 1.0` | — | Width dependence of rds. | default | none |
| `wint` | `wint` | `f64 = 0.0` | m | Width reduction parameter. | default | none |
| `dwg` | `dwg` | `f64 = 0.0` | m/V | Width reduction parameter. | default | none |
| `dwb` | `dwb` | `f64 = 0.0` | m/V^0.5 | Width reduction parameter. | default | none |
| `wl` | `wl` | `f64 = 0.0` | m^wln | Width reduction parameter. | default | none |
| `wlc` | `wlc` | `f64 = 0.0` | m^wln | Width reduction parameter. | default | none |
| `wln` | `wln` | `f64 = 1.0` | — | Width reduction parameter. | default | none |
| `ww` | `ww` | `f64 = 0.0` | m^wwn | Width reduction parameter. | default | none |
| `wwc` | `wwc` | `f64 = 0.0` | m^wwn | Width reduction parameter. | default | none |
| `wwn` | `wwn` | `f64 = 1.0` | — | Width reduction parameter. | default | none |
| `wwl` | `wwl` | `f64 = 0.0` | m^(wwn+wln) | Width reduction parameter. | default | none |
| `wwlc` | `wwlc` | `f64 = 0.0` | m^(wwn+wln) | Width reduction parameter. | default | none |
| `b0` | `b0` | `f64 = 0.0` | m | Abulk narrow width parameter. | default | none |
| `b1` | `b1` | `f64 = 0.0` | m | Abulk narrow width parameter. | default | none |
| `cgsl` | `cgsl` | `f64 = 0.0` | F/m | New C-V model parameter. | default | none |
| `cgdl` | `cgdl` | `f64 = 0.0` | F/m | New C-V model parameter. | default | none |
| `ckappa` | `ckappa` | `f64 = 0.6` | V | New C-V model parameter. | default | none |
| `cf` | `cf` | `Option<f64>` | F/m | Fringe capacitance parameter. | computed | none |
| `clc` | `clc` | `f64 = 0.1e-7` | m | Vdsat parameter for C-V model. | default | `clc >= 0.0` |
| `cle` | `cle` | `f64 = 0.0` | — | Vdsat parameter for C-V model. | default | none |
| `dwc` | `dwc` | `Option<f64>` | m | Delta W for C-V model. | computed | none |
| `dlc` | `dlc` | `Option<f64>` | m | Delta L for C-V model. | option | none |
| `alpha0` | `alpha0` | `f64 = 0.0` | m/V | Substrate current model parameter. | default | none |
| `noia` | `noia` | `Option<f64>` | — | Flicker noise parameter. | option | none |
| `noib` | `noib` | `Option<f64>` | — | Flicker noise parameter. | option | none |
| `noic` | `noic` | `Option<f64>` | — | Flicker noise parameter. | option | none |
| `em` | `em` | `f64 = 41000000.0` | V/m | Flicker noise parameter. | default | none |
| `ef` | `ef` | `f64 = 1.0` | — | Flicker noise frequency exponent. | default | none |
| `af` | `af` | `f64 = 1.0` | — | Flicker noise exponent. | default | none |
| `kf` | `kf` | `f64 = 0.0` | — | Flicker noise coefficient. | default | none |
| `noif` | `noif` | `f64 = 1.0` | — | Floating body excess noise ideality factor. | default | none |
| `k1w1` | `k1w1` | `f64 = 0.0` | m | First Body effect width dependent parameter. | default | none |
| `k1w2` | `k1w2` | `f64 = 0.0` | m | Second Boby effect width dependent parameter. | default | none |
| `ketas` | `ketas` | `f64 = 0.0` | V | Surface potential adjustment for bulk charge effect. | default | none |
| `dwbc` | `dwbc` | `f64 = 0.0` | m | Width offset for body contact isolation edge. | default | none |
| `beta0` | `beta0` | `f64 = 0.0` | V | First Vds dependent parameter of impact ionizition current. | default | none |
| `beta1` | `beta1` | `f64 = 0.0` | — | Second Vds dependent parameter of impact ionizition current. | default | none |
| `beta2` | `beta2` | `f64 = 0.1` | V | Third Vds dependent parameter of impact ionizition current. | default | none |
| `vdsatii0` | `vdsatii0` | `f64 = 0.9` | V | Nominal drain saturation voltage at threshold for impact ionizition current. | default | none |
| `tii` | `tii` | `f64 = 0.0` | — | Temperature dependent parameter for impact ionizition. | default | none |
| `lii` | `lii` | `f64 = 0.0` | — | Channel length dependent parameter at threshold for impact ionizition current. | default | none |
| `sii0` | `sii0` | `f64 = 0.5` | 1/V | First Vgs dependent parameter for impact ionizition current. | default | none |
| `sii1` | `sii1` | `f64 = 0.1` | 1/V | Second Vgs dependent parameter for impact ionizition current. | default | none |
| `sii2` | `sii2` | `f64 = 0.0` | — | Third Vgs dependent parameter for impact ionizition current. | default | none |
| `siid` | `siid` | `f64 = 0.0` | 1/V | Vds dependent parameter of drain saturation voltage for impact ionizition current. | default | none |
| `fbjtii` | `fbjtii` | `f64 = 0.0` | — | Fraction of bipolar current affecting the impact ionization. | default | none |
| `esatii` | `esatii` | `f64 = 10000000.0` | V/m | Saturation electric field for impact ionization. | default | none |
| `ntun` | `ntun` | `f64 = 10.0` | — | Reverse tunneling non-ideality factor. | default | none |
| `nrecf0` | `nrecf0` | `f64 = 2.0` | — | Recombination non-ideality factor at forward bias. | default | none |
| `nrecr0` | `nrecr0` | `f64 = 10.0` | — | Recombination non-ideality factor at reversed bias. | default | none |
| `isbjt` | `isbjt` | `f64 = 1e-06` | A/m^2 | BJT injection saturation current. | default | none |
| `isdif` | `isdif` | `f64 = 0.0` | A/m^2 | Body to source/drain injection saturation current. | default | none |
| `isrec` | `isrec` | `f64 = 1e-05` | A/m^2 | Recombination in depletion saturation current. | default | none |
| `istun` | `istun` | `f64 = 0.0` | A/m^2 | Reverse tunneling saturation current. | default | none |
| `ln` | `ln` | `f64 = 2e-06` | m | Electron/hole diffusion length. | default | none |
| `vrec0` | `vrec0` | `f64 = 0.0` | V | Voltage dependent parameter for recombination current. | default | none |
| `vtun0` | `vtun0` | `f64 = 0.0` | V | Voltage dependent parameter for tunneling current. | default | none |
| `nbjt` | `nbjt` | `f64 = 1.0` | — | Power coefficient of channel length dependency for bipolar current. | default | none |
| `lbjt0` | `lbjt0` | `f64 = 2e-07` | m | Refferenc channel length for bipolar cuurent. | default | none |
| `ldif0` | `ldif0` | `f64 = 1.0` | — | Channel-length dependency coefficient of diffusion cap. | default | none |
| `vabjt` | `vabjt` | `f64 = 10.0` | V | Early voltage for bipolar current. | default | none |
| `aely` | `aely` | `f64 = 0.0` | V/m | Channel length dependency of early voltage for bipolar cuurent. | default | none |
| `ahli` | `ahli` | `f64 = 0.0` | — | High level injection parameter for bipolar current. | default | none |
| `rbody` | `rbody` | `f64 = 0.0` | Ω/□ | Intrinsic body contact sheet resistance. | default | none |
| `rbsh` | `rbsh` | `f64 = 0.0` | Ω/□ | Extrinsic body contact sheet resistance. | default | none |
| `cgeo` | `cgeo` | `f64 = 0.0` | F/m | Gate substrate overlap capacitance per unit channel length. | default | none |
| `tt` | `tt` | `f64 = 1e-12` | s | Diffusion capacitance transit time coefficient. | default | none |
| `ndif` | `ndif` | `f64 = -1.0` | — | Power coefficient of channel length dependency for diffusion capacitance. | default | none |
| `vsdfb` | `vsdfb` | `Option<f64>` | V | Source/drain bottom diffusion capacitance flatband voltage. | option | none |
| `vsdth` | `vsdth` | `Option<f64>` | V | Source/drain bottom diffusion capacitance threshold voltage. | option | none |
| `csdmin` | `csdmin` | `Option<f64>` | F/m^2 | Source/drain bottom diffusion minimum capacitance. | option | none |
| `asd` | `asd` | `f64 = 0.3` | — | Source/drain bottom diffusion smoothing parameter. | default | none |
| `csdesw` | `csdesw` | `f64 = 0.0` | F/m | Source/drain sidewall fringing capacitance per unit length. | default | none |
| `ntrecf` | `ntrecf` | `f64 = 0.0` | — | Temperature coefficient for Nrecf. | default | none |
| `ntrecr` | `ntrecr` | `f64 = 0.0` | — | Temperature coefficient for Nrecr. | default | none |
| `dlcb` | `dlcb` | `f64 = 0.0` | m | Length offset fitting parameter for body charge. | default | none |
| `fbody` | `fbody` | `f64 = 1.0` | — | Scaling factor for body charge. | default | none |
| `tcjswg` | `tcjswg` | `f64 = 0.0` | 1/K | Temperature coefficient of Cjswg. | default | none |
| `tpbswg` | `tpbswg` | `f64 = 0.0` | V/K | Temperature coefficient of Pbswg. | default | none |
| `acde` | `acde` | `f64 = 1.0` | m/V | Exponential coefficient for charge thickness in capMod=3 for accumulation and depletion regions. | default | none |
| `moin` | `moin` | `f64 = 15.0` | — | Coefficient for the gate-bias dependent surface potential. | default | none |
| `delvt` | `delvt` | `f64 = 0.0` | V | Threshold voltage adjust for CV. | default | none |
| `kb1` | `kb1` | `f64 = 1.0` | — | Scaling factor for backgate charge. | default | none |
| `dlbg` | `dlbg` | `f64 = 0.0` | m | Length offset fitting parameter for backgate charge. | default | none |
| `igmod` | `igmod` | `i32 = 0` | — | Gate current model selector. | default | none |
| `toxqm` | `toxqm` | `Option<f64>` | m | Effective oxide thickness considering quantum effect. | computed | `paramchk != 1 \|\| toxqm.unwrap_or(tox) > 0.0` |
| `wth0` | `wth0` | `f64 = 0.0` | m | Minimum width for thermal resistance calculation. | default | none |
| `rhalo` | `rhalo` | `f64 = 1000000000000000.0` | Ω/□ | Body halo sheet resistance. | default | none |
| `ntox` | `ntox` | `f64 = 1.0` | — | Power term of gate current. | default | none |
| `toxref` | `toxref` | `f64 = 2.5e-9` | m | Target oxide thickness. | default | `paramchk != 1 \|\| toxref >= 0.0` |
| `ebg` | `ebg` | `f64 = 1.2` | eV | Effective bandgap in gate current calcula. | default | none |
| `vevb` | `vevb` | `f64 = 0.075` | V | Vaux parameter for valence-band electron tunneling. | default | none |
| `alphagb1` | `alphagb1` | `f64 = 0.35` | 1/V | First Vox dependent parameter for gate current in inversion. | default | none |
| `betagb1` | `betagb1` | `f64 = 0.03` | 1/V^2 | Second Vox dependent parameter for gate current in inversion. | default | none |
| `vgb1` | `vgb1` | `f64 = 300.0` | V | Third Vox dependent parameter for gate current in inversion. | default | none |
| `vecb` | `vecb` | `f64 = 0.026` | V | Vaux parameter for conduction-band electron tunneling. | default | none |
| `alphagb2` | `alphagb2` | `f64 = 0.43` | 1/V | First Vox dependent parameter for gate current in accumulation. | default | none |
| `betagb2` | `betagb2` | `f64 = 0.05` | 1/V^2 | Second Vox dependent parameter for gate current in accumulation. | default | none |
| `vgb2` | `vgb2` | `f64 = 17.0` | V | Third Vox dependent parameter for gate current in accumulation. | default | none |
| `voxh` | `voxh` | `f64 = 5.0` | V | The limit of Vox in gate current calculation. | default | none |
| `deltavox` | `deltavox` | `f64 = 0.005` | V | The smoothing parameter in the Vox smoothing function. | default | none |
| `lnch` | `lnch` | `f64 = 0.0` | (1/cm^3) m (µm with `binunit` 1) | Length dependence of nch. | default | none |
| `lnsub` | `lnsub` | `f64 = 0.0` | (1/cm^3) m (µm with `binunit` 1) | Length dependence of nsub. | default | none |
| `lngate` | `lngate` | `f64 = 0.0` | (1/cm^3) m (µm with `binunit` 1) | Length dependence of ngate. | default | none |
| `lvth0` | `lvth0` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of vth0. | default | none |
| `lk1` | `lk1` | `f64 = 0.0` | V^0.5 m (µm with `binunit` 1) | Length dependence of k1. | default | none |
| `lk1w1` | `lk1w1` | `f64 = 0.0` | m m (µm with `binunit` 1) | Length dependence of k1w1. | default | none |
| `lk1w2` | `lk1w2` | `f64 = 0.0` | m m (µm with `binunit` 1) | Length dependence of k1w2. | default | none |
| `lk2` | `lk2` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of k2. | default | none |
| `lk3` | `lk3` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of k3. | default | none |
| `lk3b` | `lk3b` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of k3b. | default | none |
| `lkb1` | `lkb1` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of kb1. | default | none |
| `lw0` | `lw0` | `f64 = 0.0` | m m (µm with `binunit` 1) | Length dependence of w0. | default | none |
| `lnlx` | `lnlx` | `f64 = 0.0` | m m (µm with `binunit` 1) | Length dependence of nlx. | default | none |
| `ldvt0` | `ldvt0` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of dvt0. | default | none |
| `ldvt1` | `ldvt1` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of dvt1. | default | none |
| `ldvt2` | `ldvt2` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of dvt2. | default | none |
| `ldvt0w` | `ldvt0w` | `f64 = 0.0` | (1/m) m (µm with `binunit` 1) | Length dependence of dvt0w. | default | none |
| `ldvt1w` | `ldvt1w` | `f64 = 0.0` | (1/m) m (µm with `binunit` 1) | Length dependence of dvt1w. | default | none |
| `ldvt2w` | `ldvt2w` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of dvt2w. | default | none |
| `lu0` | `lu0` | `f64 = 0.0` | (m^2/(V s)) m (µm with `binunit` 1) | Length dependence of u0. | default | none |
| `lua` | `lua` | `f64 = 0.0` | (m/V) m (µm with `binunit` 1) | Length dependence of ua. | default | none |
| `lub` | `lub` | `f64 = 0.0` | ((m/V)^2) m (µm with `binunit` 1) | Length dependence of ub. | default | none |
| `luc` | `luc` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of uc. | default | none |
| `lvsat` | `lvsat` | `f64 = 0.0` | (m/s) m (µm with `binunit` 1) | Length dependence of vsat. | default | none |
| `la0` | `la0` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of a0. | default | none |
| `lags` | `lags` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of ags. | default | none |
| `lb0` | `lb0` | `f64 = 0.0` | m m (µm with `binunit` 1) | Length dependence of b0. | default | none |
| `lb1` | `lb1` | `f64 = 0.0` | m m (µm with `binunit` 1) | Length dependence of b1. | default | none |
| `lketa` | `lketa` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of keta. | default | none |
| `lketas` | `lketas` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of ketas. | default | none |
| `la1` | `la1` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of a1. | default | none |
| `la2` | `la2` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of a2. | default | none |
| `lrdsw` | `lrdsw` | `f64 = 0.0` | (Ω μm) m (µm with `binunit` 1) | Length dependence of rdsw. | default | none |
| `lprwb` | `lprwb` | `f64 = 0.0` | (1/V^0.5) m (µm with `binunit` 1) | Length dependence of prwb. | default | none |
| `lprwg` | `lprwg` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of prwg. | default | none |
| `lwr` | `lwr` | `f64 = 0.0` | m | Length dependence of wr. | default | none |
| `lnfactor` | `lnfactor` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of nfactor. | default | none |
| `ldwg` | `ldwg` | `f64 = 0.0` | (m/V) m (µm with `binunit` 1) | Length dependence of dwg. | default | none |
| `ldwb` | `ldwb` | `f64 = 0.0` | (m/V^0.5) m (µm with `binunit` 1) | Length dependence of dwb. | default | none |
| `lvoff` | `lvoff` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of voff. | default | none |
| `leta0` | `leta0` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of eta0. | default | none |
| `letab` | `letab` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of etab. | default | none |
| `ldsub` | `ldsub` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of dsub. | default | none |
| `lcit` | `lcit` | `f64 = 0.0` | (F/m^2) m (µm with `binunit` 1) | Length dependence of cit. | default | none |
| `lcdsc` | `lcdsc` | `f64 = 0.0` | (F/m^2) m (µm with `binunit` 1) | Length dependence of cdsc. | default | none |
| `lcdscb` | `lcdscb` | `f64 = 0.0` | (F/(V m^2)) m (µm with `binunit` 1) | Length dependence of cdscb. | default | none |
| `lcdscd` | `lcdscd` | `f64 = 0.0` | (F/(V m^2)) m (µm with `binunit` 1) | Length dependence of cdscd. | default | none |
| `lpclm` | `lpclm` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of pclm. | default | none |
| `lpdiblc1` | `lpdiblc1` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of pdiblc1. | default | none |
| `lpdiblc2` | `lpdiblc2` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of pdiblc2. | default | none |
| `lpdiblcb` | `lpdiblcb` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of pdiblcb. | default | none |
| `ldrout` | `ldrout` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of drout. | default | none |
| `lpvag` | `lpvag` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of pvag. | default | none |
| `ldelta` | `ldelta` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of delta. | default | none |
| `lalpha0` | `lalpha0` | `f64 = 0.0` | (m/V) m (µm with `binunit` 1) | Length dependence of alpha0. | default | none |
| `lfbjtii` | `lfbjtii` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of fbjtii. | default | none |
| `lbeta0` | `lbeta0` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of beta0. | default | none |
| `lbeta1` | `lbeta1` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of beta1. | default | none |
| `lbeta2` | `lbeta2` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of beta2. | default | none |
| `lvdsatii0` | `lvdsatii0` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of vdsatii0. | default | none |
| `llii` | `llii` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of lii. | default | none |
| `lesatii` | `lesatii` | `f64 = 0.0` | (V/m) m (µm with `binunit` 1) | Length dependence of esatii. | default | none |
| `lsii0` | `lsii0` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of sii0. | default | none |
| `lsii1` | `lsii1` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of sii1. | default | none |
| `lsii2` | `lsii2` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of sii2. | default | none |
| `lsiid` | `lsiid` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of siid. | default | none |
| `lagidl` | `lagidl` | `f64 = 0.0` | (1/Ω) m (µm with `binunit` 1) | Length dependence of agidl. | default | none |
| `lbgidl` | `lbgidl` | `f64 = 0.0` | (V/m) m (µm with `binunit` 1) | Length dependence of bgidl. | default | none |
| `lngidl` | `lngidl` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of ngidl. | default | none |
| `lntun` | `lntun` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of ntun. | default | none |
| `lndiode` | `lndiode` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of ndiode. | default | none |
| `lnrecf0` | `lnrecf0` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of nrecf0. | default | none |
| `lnrecr0` | `lnrecr0` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of nrecr0. | default | none |
| `lisbjt` | `lisbjt` | `f64 = 0.0` | (A/m^2) m (µm with `binunit` 1) | Length dependence of isbjt. | default | none |
| `lisdif` | `lisdif` | `f64 = 0.0` | (A/m^2) m (µm with `binunit` 1) | Length dependence of isdif. | default | none |
| `lisrec` | `lisrec` | `f64 = 0.0` | (A/m^2) m (µm with `binunit` 1) | Length dependence of isrec. | default | none |
| `listun` | `listun` | `f64 = 0.0` | (A/m^2) m (µm with `binunit` 1) | Length dependence of istun. | default | none |
| `lvrec0` | `lvrec0` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of vrec0. | default | none |
| `lvtun0` | `lvtun0` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of vtun0. | default | none |
| `lnbjt` | `lnbjt` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of nbjt. | default | none |
| `llbjt0` | `llbjt0` | `f64 = 0.0` | m m (µm with `binunit` 1) | Length dependence of lbjt0. | default | none |
| `lvabjt` | `lvabjt` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of vabjt. | default | none |
| `laely` | `laely` | `f64 = 0.0` | (V/m) m (µm with `binunit` 1) | Length dependence of aely. | default | none |
| `lahli` | `lahli` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of ahli. | default | none |
| `lvsdfb` | `lvsdfb` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of vsdfb. | default | none |
| `lvsdth` | `lvsdth` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of vsdth. | default | none |
| `ldelvt` | `ldelvt` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of delvt. | default | none |
| `lacde` | `lacde` | `f64 = 0.0` | (m/V) m (µm with `binunit` 1) | Length dependence of acde. | default | none |
| `lmoin` | `lmoin` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of amoin. | default | none |
| `wnch` | `wnch` | `f64 = 0.0` | (1/cm^3) m (µm with `binunit` 1) | Width dependence of nch. | default | none |
| `wnsub` | `wnsub` | `f64 = 0.0` | (1/cm^3) m (µm with `binunit` 1) | Width dependence of nsub. | default | none |
| `wngate` | `wngate` | `f64 = 0.0` | (1/cm^3) m (µm with `binunit` 1) | Width dependence of ngate. | default | none |
| `wvth0` | `wvth0` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of vth0. | default | none |
| `wk1` | `wk1` | `f64 = 0.0` | V^0.5 m (µm with `binunit` 1) | Width dependence of k1. | default | none |
| `wk1w1` | `wk1w1` | `f64 = 0.0` | m m (µm with `binunit` 1) | Width dependence of k1w1. | default | none |
| `wk1w2` | `wk1w2` | `f64 = 0.0` | m m (µm with `binunit` 1) | Width dependence of k1w2. | default | none |
| `wk2` | `wk2` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of k2. | default | none |
| `wk3` | `wk3` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of k3. | default | none |
| `wk3b` | `wk3b` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of k3b. | default | none |
| `wkb1` | `wkb1` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of kb1. | default | none |
| `ww0` | `ww0` | `f64 = 0.0` | m m (µm with `binunit` 1) | Width dependence of w0. | default | none |
| `wnlx` | `wnlx` | `f64 = 0.0` | m m (µm with `binunit` 1) | Width dependence of nlx. | default | none |
| `wdvt0` | `wdvt0` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of dvt0. | default | none |
| `wdvt1` | `wdvt1` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of dvt1. | default | none |
| `wdvt2` | `wdvt2` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of dvt2. | default | none |
| `wdvt0w` | `wdvt0w` | `f64 = 0.0` | (1/m) m (µm with `binunit` 1) | Width dependence of dvt0w. | default | none |
| `wdvt1w` | `wdvt1w` | `f64 = 0.0` | (1/m) m (µm with `binunit` 1) | Width dependence of dvt1w. | default | none |
| `wdvt2w` | `wdvt2w` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of dvt2w. | default | none |
| `wu0` | `wu0` | `f64 = 0.0` | (m^2/(V s)) m (µm with `binunit` 1) | Width dependence of u0. | default | none |
| `wua` | `wua` | `f64 = 0.0` | (m/V) m (µm with `binunit` 1) | Width dependence of ua. | default | none |
| `wub` | `wub` | `f64 = 0.0` | ((m/V)^2) m (µm with `binunit` 1) | Width dependence of ub. | default | none |
| `wuc` | `wuc` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of uc. | default | none |
| `wvsat` | `wvsat` | `f64 = 0.0` | (m/s) m (µm with `binunit` 1) | Width dependence of vsat. | default | none |
| `wa0` | `wa0` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of a0. | default | none |
| `wags` | `wags` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of ags. | default | none |
| `wb0` | `wb0` | `f64 = 0.0` | m m (µm with `binunit` 1) | Width dependence of b0. | default | none |
| `wb1` | `wb1` | `f64 = 0.0` | m m (µm with `binunit` 1) | Width dependence of b1. | default | none |
| `wketa` | `wketa` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of keta. | default | none |
| `wketas` | `wketas` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of ketas. | default | none |
| `wa1` | `wa1` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of a1. | default | none |
| `wa2` | `wa2` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of a2. | default | none |
| `wrdsw` | `wrdsw` | `f64 = 0.0` | (Ω μm) m (µm with `binunit` 1) | Width dependence of rdsw. | default | none |
| `wprwb` | `wprwb` | `f64 = 0.0` | (1/V^0.5) m (µm with `binunit` 1) | Width dependence of prwb. | default | none |
| `wprwg` | `wprwg` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of prwg. | default | none |
| `wwr` | `wwr` | `f64 = 0.0` | m | Width dependence of wr. | default | none |
| `wnfactor` | `wnfactor` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of nfactor. | default | none |
| `wdwg` | `wdwg` | `f64 = 0.0` | (m/V) m (µm with `binunit` 1) | Width dependence of dwg. | default | none |
| `wdwb` | `wdwb` | `f64 = 0.0` | (m/V^0.5) m (µm with `binunit` 1) | Width dependence of dwb. | default | none |
| `wvoff` | `wvoff` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of voff. | default | none |
| `weta0` | `weta0` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of eta0. | default | none |
| `wetab` | `wetab` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of etab. | default | none |
| `wdsub` | `wdsub` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of dsub. | default | none |
| `wcit` | `wcit` | `f64 = 0.0` | (F/m^2) m (µm with `binunit` 1) | Width dependence of cit. | default | none |
| `wcdsc` | `wcdsc` | `f64 = 0.0` | (F/m^2) m (µm with `binunit` 1) | Width dependence of cdsc. | default | none |
| `wcdscb` | `wcdscb` | `f64 = 0.0` | (F/(V m^2)) m (µm with `binunit` 1) | Width dependence of cdscb. | default | none |
| `wcdscd` | `wcdscd` | `f64 = 0.0` | (F/(V m^2)) m (µm with `binunit` 1) | Width dependence of cdscd. | default | none |
| `wpclm` | `wpclm` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of pclm. | default | none |
| `wpdiblc1` | `wpdiblc1` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of pdiblc1. | default | none |
| `wpdiblc2` | `wpdiblc2` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of pdiblc2. | default | none |
| `wpdiblcb` | `wpdiblcb` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of pdiblcb. | default | none |
| `wdrout` | `wdrout` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of drout. | default | none |
| `wpvag` | `wpvag` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of pvag. | default | none |
| `wdelta` | `wdelta` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of delta. | default | none |
| `walpha0` | `walpha0` | `f64 = 0.0` | (m/V) m (µm with `binunit` 1) | Width dependence of alpha0. | default | none |
| `wfbjtii` | `wfbjtii` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of fbjtii. | default | none |
| `wbeta0` | `wbeta0` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of beta0. | default | none |
| `wbeta1` | `wbeta1` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of beta1. | default | none |
| `wbeta2` | `wbeta2` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of beta2. | default | none |
| `wvdsatii0` | `wvdsatii0` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of vdsatii0. | default | none |
| `wlii` | `wlii` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of lii. | default | none |
| `wesatii` | `wesatii` | `f64 = 0.0` | (V/m) m (µm with `binunit` 1) | Width dependence of esatii. | default | none |
| `wsii0` | `wsii0` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of sii0. | default | none |
| `wsii1` | `wsii1` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of sii1. | default | none |
| `wsii2` | `wsii2` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of sii2. | default | none |
| `wsiid` | `wsiid` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of siid. | default | none |
| `wagidl` | `wagidl` | `f64 = 0.0` | (1/Ω) m (µm with `binunit` 1) | Width dependence of agidl. | default | none |
| `wbgidl` | `wbgidl` | `f64 = 0.0` | (V/m) m (µm with `binunit` 1) | Width dependence of bgidl. | default | none |
| `wngidl` | `wngidl` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of ngidl. | default | none |
| `wntun` | `wntun` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of ntun. | default | none |
| `wndiode` | `wndiode` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of ndiode. | default | none |
| `wnrecf0` | `wnrecf0` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of nrecf0. | default | none |
| `wnrecr0` | `wnrecr0` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of nrecr0. | default | none |
| `wisbjt` | `wisbjt` | `f64 = 0.0` | (A/m^2) m (µm with `binunit` 1) | Width dependence of isbjt. | default | none |
| `wisdif` | `wisdif` | `f64 = 0.0` | (A/m^2) m (µm with `binunit` 1) | Width dependence of isdif. | default | none |
| `wisrec` | `wisrec` | `f64 = 0.0` | (A/m^2) m (µm with `binunit` 1) | Width dependence of isrec. | default | none |
| `wistun` | `wistun` | `f64 = 0.0` | (A/m^2) m (µm with `binunit` 1) | Width dependence of istun. | default | none |
| `wvrec0` | `wvrec0` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of vrec0. | default | none |
| `wvtun0` | `wvtun0` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of vtun0. | default | none |
| `wnbjt` | `wnbjt` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of nbjt. | default | none |
| `wlbjt0` | `wlbjt0` | `f64 = 0.0` | m m (µm with `binunit` 1) | Width dependence of lbjt0. | default | none |
| `wvabjt` | `wvabjt` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of vabjt. | default | none |
| `waely` | `waely` | `f64 = 0.0` | (V/m) m (µm with `binunit` 1) | Width dependence of aely. | default | none |
| `wahli` | `wahli` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of ahli. | default | none |
| `wvsdfb` | `wvsdfb` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of vsdfb. | default | none |
| `wvsdth` | `wvsdth` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of vsdth. | default | none |
| `wdelvt` | `wdelvt` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of delvt. | default | none |
| `wacde` | `wacde` | `f64 = 0.0` | (m/V) m (µm with `binunit` 1) | Width dependence of acde. | default | none |
| `wmoin` | `wmoin` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of amoin. | default | none |
| `pnch` | `pnch` | `f64 = 0.0` | (1/cm^3) m^2 (µm with `binunit` 1) | Cross-term dependence of nch. | default | none |
| `pnsub` | `pnsub` | `f64 = 0.0` | (1/cm^3) m^2 (µm with `binunit` 1) | Cross-term dependence of nsub. | default | none |
| `pngate` | `pngate` | `f64 = 0.0` | (1/cm^3) m^2 (µm with `binunit` 1) | Cross-term dependence of ngate. | default | none |
| `pvth0` | `pvth0` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of vth0. | default | none |
| `pk1` | `pk1` | `f64 = 0.0` | V^0.5 m^2 (µm with `binunit` 1) | Cross-term dependence of k1. | default | none |
| `pk1w1` | `pk1w1` | `f64 = 0.0` | m m^2 (µm with `binunit` 1) | Cross-term dependence of k1w1. | default | none |
| `pk1w2` | `pk1w2` | `f64 = 0.0` | m m^2 (µm with `binunit` 1) | Cross-term dependence of k1w2. | default | none |
| `pk2` | `pk2` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of k2. | default | none |
| `pk3` | `pk3` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of k3. | default | none |
| `pk3b` | `pk3b` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of k3b. | default | none |
| `pkb1` | `pkb1` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of kb1. | default | none |
| `pw0` | `pw0` | `f64 = 0.0` | m m^2 (µm with `binunit` 1) | Cross-term dependence of w0. | default | none |
| `pnlx` | `pnlx` | `f64 = 0.0` | m m^2 (µm with `binunit` 1) | Cross-term dependence of nlx. | default | none |
| `pdvt0` | `pdvt0` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of dvt0. | default | none |
| `pdvt1` | `pdvt1` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of dvt1. | default | none |
| `pdvt2` | `pdvt2` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of dvt2. | default | none |
| `pdvt0w` | `pdvt0w` | `f64 = 0.0` | (1/m) m^2 (µm with `binunit` 1) | Cross-term dependence of dvt0w. | default | none |
| `pdvt1w` | `pdvt1w` | `f64 = 0.0` | (1/m) m^2 (µm with `binunit` 1) | Cross-term dependence of dvt1w. | default | none |
| `pdvt2w` | `pdvt2w` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of dvt2w. | default | none |
| `pu0` | `pu0` | `f64 = 0.0` | (m^2/(V s)) m^2 (µm with `binunit` 1) | Cross-term dependence of u0. | default | none |
| `pua` | `pua` | `f64 = 0.0` | (m/V) m^2 (µm with `binunit` 1) | Cross-term dependence of ua. | default | none |
| `pub_` | `pub` | `f64 = 0.0` | ((m/V)^2) m^2 (µm with `binunit` 1) | Cross-term dependence of ub. | default | none |
| `puc` | `puc` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of uc. | default | none |
| `pvsat` | `pvsat` | `f64 = 0.0` | (m/s) m^2 (µm with `binunit` 1) | Cross-term dependence of vsat. | default | none |
| `pa0` | `pa0` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of a0. | default | none |
| `pags` | `pags` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of ags. | default | none |
| `pb0` | `pb0` | `f64 = 0.0` | m m^2 (µm with `binunit` 1) | Cross-term dependence of b0. | default | none |
| `pb1` | `pb1` | `f64 = 0.0` | m m^2 (µm with `binunit` 1) | Cross-term dependence of b1. | default | none |
| `pketa` | `pketa` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of keta. | default | none |
| `pketas` | `pketas` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of ketas. | default | none |
| `pa1` | `pa1` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of a1. | default | none |
| `pa2` | `pa2` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of a2. | default | none |
| `prdsw` | `prdsw` | `f64 = 0.0` | (Ω μm) m^2 (µm with `binunit` 1) | Cross-term dependence of rdsw. | default | none |
| `pprwb` | `pprwb` | `f64 = 0.0` | (1/V^0.5) m^2 (µm with `binunit` 1) | Cross-term dependence of prwb. | default | none |
| `pprwg` | `pprwg` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of prwg. | default | none |
| `pwr` | `pwr` | `f64 = 0.0` | m^2 | Cross-term dependence of wr. | default | none |
| `pnfactor` | `pnfactor` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of nfactor. | default | none |
| `pdwg` | `pdwg` | `f64 = 0.0` | (m/V) m^2 (µm with `binunit` 1) | Cross-term dependence of dwg. | default | none |
| `pdwb` | `pdwb` | `f64 = 0.0` | (m/V^0.5) m^2 (µm with `binunit` 1) | Cross-term dependence of dwb. | default | none |
| `pvoff` | `pvoff` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of voff. | default | none |
| `peta0` | `peta0` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of eta0. | default | none |
| `petab` | `petab` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of etab. | default | none |
| `pdsub` | `pdsub` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of dsub. | default | none |
| `pcit` | `pcit` | `f64 = 0.0` | (F/m^2) m^2 (µm with `binunit` 1) | Cross-term dependence of cit. | default | none |
| `pcdsc` | `pcdsc` | `f64 = 0.0` | (F/m^2) m^2 (µm with `binunit` 1) | Cross-term dependence of cdsc. | default | none |
| `pcdscb` | `pcdscb` | `f64 = 0.0` | (F/(V m^2)) m^2 (µm with `binunit` 1) | Cross-term dependence of cdscb. | default | none |
| `pcdscd` | `pcdscd` | `f64 = 0.0` | (F/(V m^2)) m^2 (µm with `binunit` 1) | Cross-term dependence of cdscd. | default | none |
| `ppclm` | `ppclm` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of pclm. | default | none |
| `ppdiblc1` | `ppdiblc1` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of pdiblc1. | default | none |
| `ppdiblc2` | `ppdiblc2` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of pdiblc2. | default | none |
| `ppdiblcb` | `ppdiblcb` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of pdiblcb. | default | none |
| `pdrout` | `pdrout` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of drout. | default | none |
| `ppvag` | `ppvag` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of pvag. | default | none |
| `pdelta` | `pdelta` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of delta. | default | none |
| `palpha0` | `palpha0` | `f64 = 0.0` | (m/V) m^2 (µm with `binunit` 1) | Cross-term dependence of alpha0. | default | none |
| `pfbjtii` | `pfbjtii` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of fbjtii. | default | none |
| `pbeta0` | `pbeta0` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of beta0. | default | none |
| `pbeta1` | `pbeta1` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of beta1. | default | none |
| `pbeta2` | `pbeta2` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of beta2. | default | none |
| `pvdsatii0` | `pvdsatii0` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of vdsatii0. | default | none |
| `plii` | `plii` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of lii. | default | none |
| `pesatii` | `pesatii` | `f64 = 0.0` | (V/m) m^2 (µm with `binunit` 1) | Cross-term dependence of esatii. | default | none |
| `psii0` | `psii0` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of sii0. | default | none |
| `psii1` | `psii1` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of sii1. | default | none |
| `psii2` | `psii2` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of sii2. | default | none |
| `psiid` | `psiid` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of siid. | default | none |
| `pagidl` | `pagidl` | `f64 = 0.0` | (1/Ω) m^2 (µm with `binunit` 1) | Cross-term dependence of agidl. | default | none |
| `pbgidl` | `pbgidl` | `f64 = 0.0` | (V/m) m^2 (µm with `binunit` 1) | Cross-term dependence of bgidl. | default | none |
| `pngidl` | `pngidl` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of ngidl. | default | none |
| `pntun` | `pntun` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of ntun. | default | none |
| `pndiode` | `pndiode` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of ndiode. | default | none |
| `pnrecf0` | `pnrecf0` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of nrecf0. | default | none |
| `pnrecr0` | `pnrecr0` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of nrecr0. | default | none |
| `pisbjt` | `pisbjt` | `f64 = 0.0` | (A/m^2) m^2 (µm with `binunit` 1) | Cross-term dependence of isbjt. | default | none |
| `pisdif` | `pisdif` | `f64 = 0.0` | (A/m^2) m^2 (µm with `binunit` 1) | Cross-term dependence of isdif. | default | none |
| `pisrec` | `pisrec` | `f64 = 0.0` | (A/m^2) m^2 (µm with `binunit` 1) | Cross-term dependence of isrec. | default | none |
| `pistun` | `pistun` | `f64 = 0.0` | (A/m^2) m^2 (µm with `binunit` 1) | Cross-term dependence of istun. | default | none |
| `pvrec0` | `pvrec0` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of vrec0. | default | none |
| `pvtun0` | `pvtun0` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of vtun0. | default | none |
| `pnbjt` | `pnbjt` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of nbjt. | default | none |
| `plbjt0` | `plbjt0` | `f64 = 0.0` | m m^2 (µm with `binunit` 1) | Cross-term dependence of lbjt0. | default | none |
| `pvabjt` | `pvabjt` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of vabjt. | default | none |
| `paely` | `paely` | `f64 = 0.0` | (V/m) m^2 (µm with `binunit` 1) | Cross-term dependence of aely. | default | none |
| `pahli` | `pahli` | `f64 = 0.0` | — | Cross-term dependence of ahli. | default | none |
| `pvsdfb` | `pvsdfb` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of vsdfb. | default | none |
| `pvsdth` | `pvsdth` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of vsdth. | default | none |
| `pdelvt` | `pdelvt` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of delvt. | default | none |
| `pacde` | `pacde` | `f64 = 0.0` | (m/V) m^2 (µm with `binunit` 1) | Cross-term dependence of acde. | default | none |
| `pmoin` | `pmoin` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of amoin. | default | none |
| `ic` | `ic` | `[Option<f64>; 5] = [None, None, None, None, None]` | V | Initial voltages, in ngspice's order: the D-S, G-S, B-S, E-S, P-S node differences. Each given element holds its branch in the operating point of a transient (section 16 H7); one left out holds nothing. In ngspice a card of k values gives the first k elements. | option, element by element | none |
| `body` | — | `SoiBody = SoiBody::Floating` | — | How the body is reached, bound by the variant module: `Floating` (four terminals, `bodyMod` 0), `Contact` (the contact `p`; `bodyMod` 2 with `rbody` and `rbsh` zero, else 1), `Node` (`p` and `b` both terminals, `bodyMod` 1). A param of the private `...Device` module only. | structural | none |
| `thermal_port` | — | `bool = false` | — | Whether `t` is a terminal (the `...SelfHeating` variants) or the module's own temperature node, bound by the variant module. A param of the private `...Device` module only. | structural | none |
| `vbsusr_evaluation` | — | `bool = false` | — | Whether the placement is the evaluation of the device at vbs = `vbsusr` that ngspice makes with every other voltage of the operating point: the load after an operating point, whose values it reports, and the first load of a transient, whose charges are the first step's history (`b4soild.c` 506-575, `b3soipdld.c` 305-348). Bound only by the private module's own placement `vbsusr_load`, made when `vbsusr` is given; that placement contributes nothing. A param of the private `...Device` module only. | structural | none |

### The terminal lists of `Bsim3SoiPd`

Each list of terminals ngspice accepts is a module (design 3.1 rule 4). Every module below has the params of the table above, row for row, except the structural rows (`body`, `body_port`, `substrate_port`, `thermal_port`), which it binds; it places the private device module with the terminals it lacks as its own internal nodes. `t` is of the nature `Thermal`; the others are `Electrical`.

| Module | Terminals | ngspice's node list |
| --- | --- | --- |
| `Bsim3SoiPd` | `d, g, s, e` | four nodes `d g s e`: the body floats (`Floating`), `t` is the module's own temperature node |
| `Bsim3SoiPdBodyContact` | `d, g, s, e, p` | seven nodes `d g s e b t p` (`b3soipddef.h` 40-42: the fifth node is the body, the sixth the temperature node, the seventh the contact), `b` and `t` on nets of their own: the body contact `p` (`Contact`). The ideal tie (`rbody` and `rbsh` zero) has no ngspice-47 list: with the seventh node the sixth is given, and `b3soipdset.c` 1200-1205 takes `rbody` as 1 |
| `Bsim3SoiPdBodyNode` | `d, g, s, e, p, b` | seven nodes `d g s e b t p`, `t` on a net of its own: the contact `p` and the body `b` (`Node`) |
| `Bsim3SoiPdSelfHeating` | `d, g, s, e, t` | six nodes `d g s e b t`, `b` on a net of its own: with no seventh node the body floats, and the sixth is the temperature node |
| `Bsim3SoiPdBodyContactSelfHeating` | `d, g, s, e, p, t` | seven nodes `d g s e b t p`, `b` on a net of its own |
| `Bsim3SoiPdBodyNodeSelfHeating` | `d, g, s, e, p, b, t` | seven nodes `d g s e b t p` |

## `Bsim3SoiFd(d, g, s, e)`

ngspice: element `M`, `.model ... nmos|pmos level=55` (`bsim3soi_fd/`). BSIM3SOI 2.1, fully depleted. The equations are written once in the private module `Bsim3SoiFdDevice(d, g, s, e, p, b, t)`; the six terminal lists are the public modules below.

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `polarity` | `nmos`, `pmos` | `MosfetPolarity = MosfetPolarity::Nmos` | — | The type keyword of the model card: `nmos`, `pmos`. | default (ngspice has no default: the card names one) | none |
| `l` | `l` | `f64 = 5e-06` | m | Length. | default | none |
| `w` | `w` | `f64 = 5e-06` | m | Width. | default | none |
| `m` | `m` | `Option<f64>` | — | Parallel Multiplier. | option | none |
| `ad` | `ad` | `f64 = 0.0` | m^2 | Drain area. | default | none |
| `as_` | `as` | `f64 = 0.0` | m^2 | Source area. | default | none |
| `pd` | `pd` | `f64 = 0.0` | m | Drain perimeter. | default | none |
| `ps` | `ps` | `f64 = 0.0` | m | Source perimeter. | default | none |
| `nrd` | `nrd` | `f64 = 1.0` | — | Number of squares in drain. | default | none |
| `nrs` | `nrs` | `f64 = 1.0` | — | Number of squares in source. | default | none |
| `off` | `off` | `bool = false` | — | Device is initially off. | flag | none |
| `bjtoff` | `bjtoff` | `i32 = 0` | — | BJT on/off flag. | default | none |
| `debug` | `debug` | `i32 = 0` | — | BJT on/off flag. | default | none |
| `rth0` | `rth0` | `f64 = 0.0` | K m/W | Instance Thermal Resistance. | default | none |
| `cth0` | `cth0` | `f64 = 0.0` | J/K | Instance Thermal Capacitance. | default | none |
| `nrb` | `nrb` | `f64 = 1.0` | — | Number of squares in body. | default | none |
| `capmod` | `capmod` | `i32 = 2` | — | Capacitance model selector. | default | none |
| `mobmod` | `mobmod` | `i32 = 1` | — | Mobility model selector. | default | none |
| `noimod` | `noimod` | `i32 = 1` | — | Noise model selector. | default | `noimod >= 1 && noimod <= 4` |
| `paramchk` | `paramchk` | `i32 = 0` | — | Model parameter checking selector. | default | none |
| `binunit` | `binunit` | `i32 = 1` | — | Bin unit selector. | default | none |
| `tox` | `tox` | `f64 = 100.0e-10` | m | Gate oxide thickness in meters. | default | `tox > 0.0` |
| `cdsc` | `cdsc` | `f64 = 0.00024` | F/m^2 | Drain/Source and channel coupling capacitance. | default | none |
| `cdscb` | `cdscb` | `f64 = 0.0` | F/(V m^2) | Body-bias dependence of cdsc. | default | none |
| `cdscd` | `cdscd` | `f64 = 0.0` | F/(V m^2) | Drain-bias dependence of cdsc. | default | none |
| `cit` | `cit` | `f64 = 0.0` | F/m^2 | Interface state capacitance. | default | none |
| `nfactor` | `nfactor` | `f64 = 1.0` | — | Subthreshold swing Coefficient. | default | none |
| `vsat` | `vsat` | `f64 = 80000.0` | m/s | Saturation velocity at tnom. | default | none |
| `at` | `at` | `f64 = 33000.0` | m/s | Temperature coefficient of vsat. | default | none |
| `a0` | `a0` | `f64 = 1.0` | — | Non-uniform depletion width effect coefficient. | default | none |
| `ags` | `ags` | `f64 = 0.0` | 1/V | Gate bias coefficient of Abulk. | default | none |
| `a1` | `a1` | `f64 = 0.0` | 1/V | Non-saturation effect coefficient. | default | none |
| `a2` | `a2` | `f64 = 1.0` | — | Non-saturation effect coefficient. | default | none |
| `keta` | `keta` | `f64 = -0.6` | 1/V | Body-bias coefficient of non-uniform depletion width effect. | default | none |
| `nsub` | `nsub` | `f64 = 6e16` | 1/cm^3 | Substrate doping concentration with polarity. | default | none |
| `nch` | `nch` | `Option<f64>` | 1/cm^3 | Channel doping concentration. | option | none |
| `ngate` | `ngate` | `f64 = 0.0` | 1/cm^3 | Poly-gate doping concentration. | default | none |
| `gamma1` | `gamma1` | `Option<f64>` | V^0.5 | Vth body coefficient. | option | none |
| `gamma2` | `gamma2` | `Option<f64>` | V^0.5 | Vth body coefficient. | option | none |
| `vbx` | `vbx` | `Option<f64>` | V | Vth transition body Voltage. | option | none |
| `vbm` | `vbm` | `f64 = -3.0` | V | Maximum body voltage. | default | none |
| `xt` | `xt` | `f64 = 1.55e-7` | m | Doping depth. | default | none |
| `k1` | `k1` | `Option<f64>` | V^0.5 | Bulk effect coefficient 1. | option | none |
| `kt1` | `kt1` | `f64 = -0.11` | V | Temperature coefficient of Vth. | default | none |
| `kt1l` | `kt1l` | `f64 = 0.0` | V m | Temperature coefficient of Vth. | default | none |
| `kt2` | `kt2` | `f64 = 0.022` | — | Body-coefficient of kt1. | default | none |
| `k2` | `k2` | `Option<f64>` | — | Bulk effect coefficient 2. | option | none |
| `k3` | `k3` | `f64 = 0.0` | — | Narrow width effect coefficient. | default | none |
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
| `dsub` | `dsub` | `Option<f64>` | — | DIBL coefficient in the subthreshold region. | computed | none |
| `vth0` | `vth0` | `Option<f64>` | V | Threshold voltage. | option | none |
| `ua` | `ua` | `f64 = 2.25e-09` | m/V | Linear gate dependence of mobility. | default | none |
| `ua1` | `ua1` | `f64 = 4.31e-09` | m/(V K) | Temperature coefficient of ua. | default | none |
| `ub` | `ub` | `f64 = 5.87e-19` | (m/V)^2 | Quadratic gate dependence of mobility. | default | none |
| `ub1` | `ub1` | `f64 = -7.61e-18` | (m/V)^2/K | Temperature coefficient of ub. | default | none |
| `uc` | `uc` | `Option<f64>` | 1/V | Body-bias dependence of mobility. | computed | none |
| `uc1` | `uc1` | `Option<f64>` | 1/(V K) | Temperature coefficient of uc. | computed | none |
| `u0` | `u0` | `Option<f64>` | m^2/(V s) | Low-field mobility at Tnom. | computed | none |
| `ute` | `ute` | `f64 = -1.5` | — | Temperature coefficient of mobility. | default | none |
| `voff` | `voff` | `f64 = -0.08` | V | Threshold voltage offset. | default | none |
| `tnom` | `tnom` | `f64 = 27.0` | °C | Parameter measurement temperature. | computed (ngspice: the run's nominal temperature, design 3.4 rule 6) | none |
| `cgso` | `cgso` | `Option<f64>` | F/m | Gate-source overlap capacitance per width. | option | none |
| `cgdo` | `cgdo` | `Option<f64>` | F/m | Gate-drain overlap capacitance per width. | option | none |
| `cgeo` | `cgeo` | `f64 = 0.0` | F/m | Gate-substrate overlap capacitance. | default | none |
| `xpart` | `xpart` | `f64 = 0.0` | — | Channel charge partitioning. | default | none |
| `delta` | `delta` | `f64 = 0.01` | V | Effective Vds parameter. | default | none |
| `rsh` | `rsh` | `f64 = 0.0` | Ω/□ | Source-drain sheet resistance. | default | none |
| `rdsw` | `rdsw` | `f64 = 100.0` | Ω μm | Source-drain resistance per width. | default | none |
| `prwg` | `prwg` | `f64 = 0.0` | 1/V | Gate-bias effect on parasitic resistance. | default | none |
| `prwb` | `prwb` | `f64 = 0.0` | 1/V^0.5 | Body-effect on parasitic resistance. | default | none |
| `prt` | `prt` | `f64 = 0.0` | Ω μm | Temperature coefficient of parasitic resistance. | default | none |
| `eta0` | `eta0` | `f64 = 0.08` | — | Subthreshold region DIBL coefficient. | default | none |
| `etab` | `etab` | `f64 = -0.07` | 1/V | Subthreshold region DIBL coefficient. | default | none |
| `pclm` | `pclm` | `f64 = 1.3` | — | Channel length modulation Coefficient. | default | none |
| `pdiblc1` | `pdiblc1` | `f64 = 0.39` | — | Drain-induced barrier lowering coefficient. | default | none |
| `pdiblc2` | `pdiblc2` | `f64 = 0.0086` | — | Drain-induced barrier lowering coefficient. | default | none |
| `pdiblcb` | `pdiblcb` | `f64 = 0.0` | 1/V | Body-effect on drain-induced barrier lowering. | default | none |
| `pvag` | `pvag` | `f64 = 0.0` | — | Gate dependence of output resistance parameter. | default | none |
| `shmod` | `shmod` | `i32 = 0` | — | Self heating mode selector. | default | none |
| `tbox` | `tbox` | `f64 = 3e-7` | m | Back gate oxide thickness in meters. | default | `tbox > 0.0` |
| `tsi` | `tsi` | `f64 = 1e-07` | m | Silicon-on-insulator thickness in meters. | default | none |
| `xj` | `xj` | `Option<f64>` | m | Junction Depth. | computed | none |
| `kb1` | `kb1` | `f64 = 1.0` | — | Backgate coupling coefficient at strong inversion. | default | none |
| `kb3` | `kb3` | `f64 = 1.0` | — | Backgate coupling coefficient at subthreshold. | default | none |
| `dvbd0` | `dvbd0` | `f64 = 0.0` | — | First coefficient of short-channel effect on Vbs0t. | default | none |
| `dvbd1` | `dvbd1` | `f64 = 0.0` | — | Second coefficient of short-channel effect on Vbs0t. | default | `dvbd1 >= 0.0` |
| `vbsa` | `vbsa` | `f64 = 0.0` | V | Vbs0t offset voltage. | default | none |
| `delp` | `delp` | `f64 = 0.02` | V | Offset constant for limiting Vbseff to Phis. | default | none |
| `rbody` | `rbody` | `f64 = 0.0` | Ω/□ | Intrinsic body contact sheet resistance. | default | none |
| `rbsh` | `rbsh` | `f64 = 0.0` | Ω/□ | Extrinsic body contact sheet resistance. | default | none |
| `adice0` | `adice0` | `f64 = 1.0` | — | DICE constant for bulk charge effect. | default | none |
| `abp` | `abp` | `f64 = 1.0` | — | Gate bias coefficient for Xcsat calculation. | default | none |
| `mxc` | `mxc` | `f64 = -0.9` | — | A smoothing parameter for Xcsat calculation. | default | none |
| `aii` | `aii` | `f64 = 0.0` | 1/V | 1st Vdsatii parameter. | default | none |
| `bii` | `bii` | `f64 = 0.0` | V | 2nd Vdsatii parameter. | default | none |
| `cii` | `cii` | `f64 = 0.0` | — | 3rd Vdsatii parameter. | default | none |
| `dii` | `dii` | `f64 = -1.0` | V | 4th Vdsatii parameter. | default | none |
| `ngidl` | `ngidl` | `f64 = 1.2` | V | GIDL first parameter. | default | none |
| `agidl` | `agidl` | `f64 = 0.0` | 1/Ω | GIDL second parameter. | default | none |
| `bgidl` | `bgidl` | `f64 = 0.0` | V/m | GIDL third parameter. | default | none |
| `ndiode` | `ndiode` | `f64 = 1.0` | — | Diode non-ideality factor. | default | none |
| `ntun` | `ntun` | `f64 = 10.0` | — | Reverse tunneling non-ideality factor. | default | none |
| `isbjt` | `isbjt` | `f64 = 1e-06` | A/m^2 | BJT emitter injection constant. | default | none |
| `isdif` | `isdif` | `f64 = 0.0` | A/m^2 | Body to S/D injection constant. | default | none |
| `isrec` | `isrec` | `f64 = 1e-05` | A/m^2 | Recombination in depletion constant. | default | none |
| `istun` | `istun` | `f64 = 0.0` | A/m^2 | Tunneling diode constant. | default | none |
| `xbjt` | `xbjt` | `f64 = 2.0` | — | Temperature coefficient for Isbjt. | default | none |
| `xrec` | `xrec` | `f64 = 20.0` | — | Temperature coefficient for Isrec. | default | none |
| `xtun` | `xtun` | `f64 = 0.0` | — | Temperature coefficient for Istun. | default | none |
| `edl` | `edl` | `f64 = 2e-06` | m | Electron diffusion length. | default | none |
| `kbjt1` | `kbjt1` | `f64 = 0.0` | m/V | Vds dependency on BJT base width. | default | none |
| `tt` | `tt` | `f64 = 1e-12` | s | Diffusion capacitance transit time coefficient. | default | none |
| `vsdth` | `vsdth` | `Option<f64>` | V | Source/Drain diffusion threshold voltage. | option | none |
| `vsdfb` | `vsdfb` | `Option<f64>` | V | Source/Drain diffusion flatband voltage. | option | none |
| `csdmin` | `csdmin` | `Option<f64>` | F/m^2 | Source/Drain diffusion bottom minimum capacitance. | option | none |
| `asd` | `asd` | `f64 = 0.3` | — | Source/Drain diffusion smoothing parameter. | default | none |
| `pbswg` | `pbswg` | `f64 = 0.7` | V | Source/drain (gate side) sidewall junction capacitance built in potential. | default | none |
| `mjswg` | `mjswg` | `f64 = 0.5` | — | Source/drain (gate side) sidewall junction capacitance grading coefficient. | default | none |
| `cjswg` | `cjswg` | `f64 = 1e-10` | F/m | Source/drain (gate side) sidewall junction capacitance per unit width. | default | none |
| `csdesw` | `csdesw` | `f64 = 0.0` | F/m | Source/drain sidewall fringing constant. | default | none |
| `lint` | `lint` | `f64 = 0.0` | m | Length reduction parameter. | default | none |
| `ll` | `ll` | `f64 = 0.0` | m^lln | Length reduction parameter. | default | none |
| `lln` | `lln` | `f64 = 1.0` | — | Length reduction parameter. | default | none |
| `lw` | `lw` | `f64 = 0.0` | m^lwn | Length reduction parameter. | default | none |
| `lwn` | `lwn` | `f64 = 1.0` | — | Length reduction parameter. | default | none |
| `lwl` | `lwl` | `f64 = 0.0` | m^(lwn+lln) | Length reduction parameter. | default | none |
| `wr` | `wr` | `f64 = 1.0` | — | Width dependence of rds. | default | none |
| `wint` | `wint` | `f64 = 0.0` | m | Width reduction parameter. | default | none |
| `dwg` | `dwg` | `f64 = 0.0` | m/V | Width reduction parameter. | default | none |
| `dwb` | `dwb` | `f64 = 0.0` | m/V^0.5 | Width reduction parameter. | default | none |
| `wl` | `wl` | `f64 = 0.0` | m^wln | Width reduction parameter. | default | none |
| `wln` | `wln` | `f64 = 1.0` | — | Width reduction parameter. | default | none |
| `ww` | `ww` | `f64 = 0.0` | m^wwn | Width reduction parameter. | default | none |
| `wwn` | `wwn` | `f64 = 1.0` | — | Width reduction parameter. | default | none |
| `wwl` | `wwl` | `f64 = 0.0` | m^(wwn+wln) | Width reduction parameter. | default | none |
| `b0` | `b0` | `f64 = 0.0` | m | Abulk narrow width parameter. | default | none |
| `b1` | `b1` | `f64 = 0.0` | m | Abulk narrow width parameter. | default | none |
| `cgsl` | `cgsl` | `f64 = 0.0` | F/m | New C-V model parameter. | default | none |
| `cgdl` | `cgdl` | `f64 = 0.0` | F/m | New C-V model parameter. | default | none |
| `ckappa` | `ckappa` | `f64 = 0.6` | V | New C-V model parameter. | default | none |
| `cf` | `cf` | `Option<f64>` | F/m | Fringe capacitance parameter. | computed | none |
| `clc` | `clc` | `f64 = 0.1e-7` | m | Vdsat parameter for C-V model. | default | `clc >= 0.0` |
| `cle` | `cle` | `f64 = 0.0` | — | Vdsat parameter for C-V model. | default | none |
| `dwc` | `dwc` | `Option<f64>` | m | Delta W for C-V model. | computed | none |
| `dlc` | `dlc` | `Option<f64>` | m | Delta L for C-V model. | option | none |
| `alpha0` | `alpha0` | `f64 = 0.0` | m/V | Substrate current model parameter. | default | none |
| `alpha1` | `alpha1` | `f64 = 1.0` | 1/V | Substrate current model parameter. | default | none |
| `beta0` | `beta0` | `f64 = 30.0` | V | Substrate current model parameter. | default | none |
| `noia` | `noia` | `Option<f64>` | — | Flicker noise parameter. | option | none |
| `noib` | `noib` | `Option<f64>` | — | Flicker noise parameter. | option | none |
| `noic` | `noic` | `Option<f64>` | — | Flicker noise parameter. | option | none |
| `em` | `em` | `f64 = 41000000.0` | V/m | Flicker noise parameter. | default | none |
| `ef` | `ef` | `f64 = 1.0` | — | Flicker noise frequency exponent. | default | none |
| `af` | `af` | `f64 = 1.0` | — | Flicker noise exponent. | default | none |
| `kf` | `kf` | `f64 = 0.0` | — | Flicker noise coefficient. | default | none |
| `noif` | `noif` | `f64 = 1.0` | — | Floating body excess noise ideality factor. | default | none |
| `lnch` | `lnch` | `f64 = 0.0` | (1/cm^3) m (µm with `binunit` 1) | Length dependence of nch. | default | none |
| `lnsub` | `lnsub` | `f64 = 0.0` | (1/cm^3) m (µm with `binunit` 1) | Length dependence of nsub. | default | none |
| `lngate` | `lngate` | `f64 = 0.0` | (1/cm^3) m (µm with `binunit` 1) | Length dependence of ngate. | default | none |
| `lvth0` | `lvth0` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of vth0. | default | none |
| `lk1` | `lk1` | `f64 = 0.0` | V^0.5 m (µm with `binunit` 1) | Length dependence of k1. | default | none |
| `lk2` | `lk2` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of k2. | default | none |
| `lk3` | `lk3` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of k3. | default | none |
| `lk3b` | `lk3b` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of k3b. | default | none |
| `lvbsa` | `lvbsa` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of vbsa. | default | none |
| `ldelp` | `ldelp` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of delp. | default | none |
| `lkb1` | `lkb1` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of kb1. | default | none |
| `lkb3` | `lkb3` | `f64 = 1.0` | m (µm with `binunit` 1) | Length dependence of kb3. | default | none |
| `ldvbd0` | `ldvbd0` | `f64 = 1.0` | m (µm with `binunit` 1) | Length dependence of dvbd0. | default | none |
| `ldvbd1` | `ldvbd1` | `f64 = 1.0` | m (µm with `binunit` 1) | Length dependence of dvbd1. | default | none |
| `lw0` | `lw0` | `f64 = 0.0` | m m (µm with `binunit` 1) | Length dependence of w0. | default | none |
| `lnlx` | `lnlx` | `f64 = 0.0` | m m (µm with `binunit` 1) | Length dependence of nlx. | default | none |
| `ldvt0` | `ldvt0` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of dvt0. | default | none |
| `ldvt1` | `ldvt1` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of dvt1. | default | none |
| `ldvt2` | `ldvt2` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of dvt2. | default | none |
| `ldvt0w` | `ldvt0w` | `f64 = 0.0` | (1/m) m (µm with `binunit` 1) | Length dependence of dvt0w. | default | none |
| `ldvt1w` | `ldvt1w` | `f64 = 0.0` | (1/m) m (µm with `binunit` 1) | Length dependence of dvt1w. | default | none |
| `ldvt2w` | `ldvt2w` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of dvt2w. | default | none |
| `lu0` | `lu0` | `f64 = 0.0` | (m^2/(V s)) m (µm with `binunit` 1) | Length dependence of u0. | default | none |
| `lua` | `lua` | `f64 = 0.0` | (m/V) m (µm with `binunit` 1) | Length dependence of ua. | default | none |
| `lub` | `lub` | `f64 = 0.0` | ((m/V)^2) m (µm with `binunit` 1) | Length dependence of ub. | default | none |
| `luc` | `luc` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of uc. | default | none |
| `lvsat` | `lvsat` | `f64 = 0.0` | (m/s) m (µm with `binunit` 1) | Length dependence of vsat. | default | none |
| `la0` | `la0` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of a0. | default | none |
| `lags` | `lags` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of ags. | default | none |
| `lb0` | `lb0` | `f64 = 0.0` | m m (µm with `binunit` 1) | Length dependence of b0. | default | none |
| `lb1` | `lb1` | `f64 = 0.0` | m m (µm with `binunit` 1) | Length dependence of b1. | default | none |
| `lketa` | `lketa` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of keta. | default | none |
| `labp` | `labp` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of abp. | default | none |
| `lmxc` | `lmxc` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of mxc. | default | none |
| `ladice0` | `ladice0` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of adice0. | default | none |
| `la1` | `la1` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of a1. | default | none |
| `la2` | `la2` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of a2. | default | none |
| `lrdsw` | `lrdsw` | `f64 = 0.0` | (Ω μm) m (µm with `binunit` 1) | Length dependence of rdsw. | default | none |
| `lprwb` | `lprwb` | `f64 = 0.0` | (1/V^0.5) m (µm with `binunit` 1) | Length dependence of prwb. | default | none |
| `lprwg` | `lprwg` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of prwg. | default | none |
| `lwr` | `lwr` | `f64 = 0.0` | m | Length dependence of wr. | default | none |
| `lnfactor` | `lnfactor` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of nfactor. | default | none |
| `ldwg` | `ldwg` | `f64 = 0.0` | (m/V) m (µm with `binunit` 1) | Length dependence of dwg. | default | none |
| `ldwb` | `ldwb` | `f64 = 0.0` | (m/V^0.5) m (µm with `binunit` 1) | Length dependence of dwb. | default | none |
| `lvoff` | `lvoff` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of voff. | default | none |
| `leta0` | `leta0` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of eta0. | default | none |
| `letab` | `letab` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of etab. | default | none |
| `ldsub` | `ldsub` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of dsub. | default | none |
| `lcit` | `lcit` | `f64 = 0.0` | (F/m^2) m (µm with `binunit` 1) | Length dependence of cit. | default | none |
| `lcdsc` | `lcdsc` | `f64 = 0.0` | (F/m^2) m (µm with `binunit` 1) | Length dependence of cdsc. | default | none |
| `lcdscb` | `lcdscb` | `f64 = 0.0` | (F/(V m^2)) m (µm with `binunit` 1) | Length dependence of cdscb. | default | none |
| `lcdscd` | `lcdscd` | `f64 = 0.0` | (F/(V m^2)) m (µm with `binunit` 1) | Length dependence of cdscd. | default | none |
| `lpclm` | `lpclm` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of pclm. | default | none |
| `lpdiblc1` | `lpdiblc1` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of pdiblc1. | default | none |
| `lpdiblc2` | `lpdiblc2` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of pdiblc2. | default | none |
| `lpdiblcb` | `lpdiblcb` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of pdiblcb. | default | none |
| `ldrout` | `ldrout` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of drout. | default | none |
| `lpvag` | `lpvag` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of pvag. | default | none |
| `ldelta` | `ldelta` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of delta. | default | none |
| `laii` | `laii` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of aii. | default | none |
| `lbii` | `lbii` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of bii. | default | none |
| `lcii` | `lcii` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of cii. | default | none |
| `ldii` | `ldii` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of dii. | default | none |
| `lalpha0` | `lalpha0` | `f64 = 0.0` | (m/V) m (µm with `binunit` 1) | Length dependence of alpha0. | default | none |
| `lalpha1` | `lalpha1` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of alpha1. | default | none |
| `lbeta0` | `lbeta0` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of beta0. | default | none |
| `lagidl` | `lagidl` | `f64 = 0.0` | (1/Ω) m (µm with `binunit` 1) | Length dependence of agidl. | default | none |
| `lbgidl` | `lbgidl` | `f64 = 0.0` | (V/m) m (µm with `binunit` 1) | Length dependence of bgidl. | default | none |
| `lngidl` | `lngidl` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of ngidl. | default | none |
| `lntun` | `lntun` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of ntun. | default | none |
| `lndiode` | `lndiode` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of ndiode. | default | none |
| `lisbjt` | `lisbjt` | `f64 = 0.0` | (A/m^2) m (µm with `binunit` 1) | Length dependence of isbjt. | default | none |
| `lisdif` | `lisdif` | `f64 = 0.0` | (A/m^2) m (µm with `binunit` 1) | Length dependence of isdif. | default | none |
| `lisrec` | `lisrec` | `f64 = 0.0` | (A/m^2) m (µm with `binunit` 1) | Length dependence of isrec. | default | none |
| `listun` | `listun` | `f64 = 0.0` | (A/m^2) m (µm with `binunit` 1) | Length dependence of istun. | default | none |
| `ledl` | `ledl` | `f64 = 0.0` | m m (µm with `binunit` 1) | Length dependence of edl. | default | none |
| `lkbjt1` | `lkbjt1` | `f64 = 0.0` | (m/V) m (µm with `binunit` 1) | Length dependence of kbjt1. | default | none |
| `lvsdfb` | `lvsdfb` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of vsdfb. | default | none |
| `lvsdth` | `lvsdth` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of vsdth. | default | none |
| `wnch` | `wnch` | `f64 = 0.0` | (1/cm^3) m (µm with `binunit` 1) | Width dependence of nch. | default | none |
| `wnsub` | `wnsub` | `f64 = 0.0` | (1/cm^3) m (µm with `binunit` 1) | Width dependence of nsub. | default | none |
| `wngate` | `wngate` | `f64 = 0.0` | (1/cm^3) m (µm with `binunit` 1) | Width dependence of ngate. | default | none |
| `wvth0` | `wvth0` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of vth0. | default | none |
| `wk1` | `wk1` | `f64 = 0.0` | V^0.5 m (µm with `binunit` 1) | Width dependence of k1. | default | none |
| `wk2` | `wk2` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of k2. | default | none |
| `wk3` | `wk3` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of k3. | default | none |
| `wk3b` | `wk3b` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of k3b. | default | none |
| `wvbsa` | `wvbsa` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of vbsa. | default | none |
| `wdelp` | `wdelp` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of delp. | default | none |
| `wkb1` | `wkb1` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of kb1. | default | none |
| `wkb3` | `wkb3` | `f64 = 1.0` | m (µm with `binunit` 1) | Width dependence of kb3. | default | none |
| `wdvbd0` | `wdvbd0` | `f64 = 1.0` | m (µm with `binunit` 1) | Width dependence of dvbd0. | default | none |
| `wdvbd1` | `wdvbd1` | `f64 = 1.0` | m (µm with `binunit` 1) | Width dependence of dvbd1. | default | none |
| `ww0` | `ww0` | `f64 = 0.0` | m m (µm with `binunit` 1) | Width dependence of w0. | default | none |
| `wnlx` | `wnlx` | `f64 = 0.0` | m m (µm with `binunit` 1) | Width dependence of nlx. | default | none |
| `wdvt0` | `wdvt0` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of dvt0. | default | none |
| `wdvt1` | `wdvt1` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of dvt1. | default | none |
| `wdvt2` | `wdvt2` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of dvt2. | default | none |
| `wdvt0w` | `wdvt0w` | `f64 = 0.0` | (1/m) m (µm with `binunit` 1) | Width dependence of dvt0w. | default | none |
| `wdvt1w` | `wdvt1w` | `f64 = 0.0` | (1/m) m (µm with `binunit` 1) | Width dependence of dvt1w. | default | none |
| `wdvt2w` | `wdvt2w` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of dvt2w. | default | none |
| `wu0` | `wu0` | `f64 = 0.0` | (m^2/(V s)) m (µm with `binunit` 1) | Width dependence of u0. | default | none |
| `wua` | `wua` | `f64 = 0.0` | (m/V) m (µm with `binunit` 1) | Width dependence of ua. | default | none |
| `wub` | `wub` | `f64 = 0.0` | ((m/V)^2) m (µm with `binunit` 1) | Width dependence of ub. | default | none |
| `wuc` | `wuc` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of uc. | default | none |
| `wvsat` | `wvsat` | `f64 = 0.0` | (m/s) m (µm with `binunit` 1) | Width dependence of vsat. | default | none |
| `wa0` | `wa0` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of a0. | default | none |
| `wags` | `wags` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of ags. | default | none |
| `wb0` | `wb0` | `f64 = 0.0` | m m (µm with `binunit` 1) | Width dependence of b0. | default | none |
| `wb1` | `wb1` | `f64 = 0.0` | m m (µm with `binunit` 1) | Width dependence of b1. | default | none |
| `wketa` | `wketa` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of keta. | default | none |
| `wabp` | `wabp` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of abp. | default | none |
| `wmxc` | `wmxc` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of mxc. | default | none |
| `wadice0` | `wadice0` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of adice0. | default | none |
| `wa1` | `wa1` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of a1. | default | none |
| `wa2` | `wa2` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of a2. | default | none |
| `wrdsw` | `wrdsw` | `f64 = 0.0` | (Ω μm) m (µm with `binunit` 1) | Width dependence of rdsw. | default | none |
| `wprwb` | `wprwb` | `f64 = 0.0` | (1/V^0.5) m (µm with `binunit` 1) | Width dependence of prwb. | default | none |
| `wprwg` | `wprwg` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of prwg. | default | none |
| `wwr` | `wwr` | `f64 = 0.0` | m | Width dependence of wr. | default | none |
| `wnfactor` | `wnfactor` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of nfactor. | default | none |
| `wdwg` | `wdwg` | `f64 = 0.0` | (m/V) m (µm with `binunit` 1) | Width dependence of dwg. | default | none |
| `wdwb` | `wdwb` | `f64 = 0.0` | (m/V^0.5) m (µm with `binunit` 1) | Width dependence of dwb. | default | none |
| `wvoff` | `wvoff` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of voff. | default | none |
| `weta0` | `weta0` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of eta0. | default | none |
| `wetab` | `wetab` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of etab. | default | none |
| `wdsub` | `wdsub` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of dsub. | default | none |
| `wcit` | `wcit` | `f64 = 0.0` | (F/m^2) m (µm with `binunit` 1) | Width dependence of cit. | default | none |
| `wcdsc` | `wcdsc` | `f64 = 0.0` | (F/m^2) m (µm with `binunit` 1) | Width dependence of cdsc. | default | none |
| `wcdscb` | `wcdscb` | `f64 = 0.0` | (F/(V m^2)) m (µm with `binunit` 1) | Width dependence of cdscb. | default | none |
| `wcdscd` | `wcdscd` | `f64 = 0.0` | (F/(V m^2)) m (µm with `binunit` 1) | Width dependence of cdscd. | default | none |
| `wpclm` | `wpclm` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of pclm. | default | none |
| `wpdiblc1` | `wpdiblc1` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of pdiblc1. | default | none |
| `wpdiblc2` | `wpdiblc2` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of pdiblc2. | default | none |
| `wpdiblcb` | `wpdiblcb` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of pdiblcb. | default | none |
| `wdrout` | `wdrout` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of drout. | default | none |
| `wpvag` | `wpvag` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of pvag. | default | none |
| `wdelta` | `wdelta` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of delta. | default | none |
| `waii` | `waii` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of aii. | default | none |
| `wbii` | `wbii` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of bii. | default | none |
| `wcii` | `wcii` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of cii. | default | none |
| `wdii` | `wdii` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of dii. | default | none |
| `walpha0` | `walpha0` | `f64 = 0.0` | (m/V) m (µm with `binunit` 1) | Width dependence of alpha0. | default | none |
| `walpha1` | `walpha1` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of alpha1. | default | none |
| `wbeta0` | `wbeta0` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of beta0. | default | none |
| `wagidl` | `wagidl` | `f64 = 0.0` | (1/Ω) m (µm with `binunit` 1) | Width dependence of agidl. | default | none |
| `wbgidl` | `wbgidl` | `f64 = 0.0` | (V/m) m (µm with `binunit` 1) | Width dependence of bgidl. | default | none |
| `wngidl` | `wngidl` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of ngidl. | default | none |
| `wntun` | `wntun` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of ntun. | default | none |
| `wndiode` | `wndiode` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of ndiode. | default | none |
| `wisbjt` | `wisbjt` | `f64 = 0.0` | (A/m^2) m (µm with `binunit` 1) | Width dependence of isbjt. | default | none |
| `wisdif` | `wisdif` | `f64 = 0.0` | (A/m^2) m (µm with `binunit` 1) | Width dependence of isdif. | default | none |
| `wisrec` | `wisrec` | `f64 = 0.0` | (A/m^2) m (µm with `binunit` 1) | Width dependence of isrec. | default | none |
| `wistun` | `wistun` | `f64 = 0.0` | (A/m^2) m (µm with `binunit` 1) | Width dependence of istun. | default | none |
| `wedl` | `wedl` | `f64 = 0.0` | m m (µm with `binunit` 1) | Width dependence of edl. | default | none |
| `wkbjt1` | `wkbjt1` | `f64 = 0.0` | (m/V) m (µm with `binunit` 1) | Width dependence of kbjt1. | default | none |
| `wvsdfb` | `wvsdfb` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of vsdfb. | default | none |
| `wvsdth` | `wvsdth` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of vsdth. | default | none |
| `pnch` | `pnch` | `f64 = 0.0` | (1/cm^3) m^2 (µm with `binunit` 1) | Cross-term dependence of nch. | default | none |
| `pnsub` | `pnsub` | `f64 = 0.0` | (1/cm^3) m^2 (µm with `binunit` 1) | Cross-term dependence of nsub. | default | none |
| `pngate` | `pngate` | `f64 = 0.0` | (1/cm^3) m^2 (µm with `binunit` 1) | Cross-term dependence of ngate. | default | none |
| `pvth0` | `pvth0` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of vth0. | default | none |
| `pk1` | `pk1` | `f64 = 0.0` | V^0.5 m^2 (µm with `binunit` 1) | Cross-term dependence of k1. | default | none |
| `pk2` | `pk2` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of k2. | default | none |
| `pk3` | `pk3` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of k3. | default | none |
| `pk3b` | `pk3b` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of k3b. | default | none |
| `pvbsa` | `pvbsa` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of vbsa. | default | none |
| `pdelp` | `pdelp` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of delp. | default | none |
| `pkb1` | `pkb1` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of kb1. | default | none |
| `pkb3` | `pkb3` | `f64 = 1.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of kb3. | default | none |
| `pdvbd0` | `pdvbd0` | `f64 = 1.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of dvbd0. | default | none |
| `pdvbd1` | `pdvbd1` | `f64 = 1.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of dvbd1. | default | none |
| `pw0` | `pw0` | `f64 = 0.0` | m m^2 (µm with `binunit` 1) | Cross-term dependence of w0. | default | none |
| `pnlx` | `pnlx` | `f64 = 0.0` | m m^2 (µm with `binunit` 1) | Cross-term dependence of nlx. | default | none |
| `pdvt0` | `pdvt0` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of dvt0. | default | none |
| `pdvt1` | `pdvt1` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of dvt1. | default | none |
| `pdvt2` | `pdvt2` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of dvt2. | default | none |
| `pdvt0w` | `pdvt0w` | `f64 = 0.0` | (1/m) m^2 (µm with `binunit` 1) | Cross-term dependence of dvt0w. | default | none |
| `pdvt1w` | `pdvt1w` | `f64 = 0.0` | (1/m) m^2 (µm with `binunit` 1) | Cross-term dependence of dvt1w. | default | none |
| `pdvt2w` | `pdvt2w` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of dvt2w. | default | none |
| `pu0` | `pu0` | `f64 = 0.0` | (m^2/(V s)) m^2 (µm with `binunit` 1) | Cross-term dependence of u0. | default | none |
| `pua` | `pua` | `f64 = 0.0` | (m/V) m^2 (µm with `binunit` 1) | Cross-term dependence of ua. | default | none |
| `pub_` | `pub` | `f64 = 0.0` | ((m/V)^2) m^2 (µm with `binunit` 1) | Cross-term dependence of ub. | default | none |
| `puc` | `puc` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of uc. | default | none |
| `pvsat` | `pvsat` | `f64 = 0.0` | (m/s) m^2 (µm with `binunit` 1) | Cross-term dependence of vsat. | default | none |
| `pa0` | `pa0` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of a0. | default | none |
| `pags` | `pags` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of ags. | default | none |
| `pb0` | `pb0` | `f64 = 0.0` | m m^2 (µm with `binunit` 1) | Cross-term dependence of b0. | default | none |
| `pb1` | `pb1` | `f64 = 0.0` | m m^2 (µm with `binunit` 1) | Cross-term dependence of b1. | default | none |
| `pketa` | `pketa` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of keta. | default | none |
| `pabp` | `pabp` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of abp. | default | none |
| `pmxc` | `pmxc` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of mxc. | default | none |
| `padice0` | `padice0` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of adice0. | default | none |
| `pa1` | `pa1` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of a1. | default | none |
| `pa2` | `pa2` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of a2. | default | none |
| `prdsw` | `prdsw` | `f64 = 0.0` | (Ω μm) m^2 (µm with `binunit` 1) | Cross-term dependence of rdsw. | default | none |
| `pprwb` | `pprwb` | `f64 = 0.0` | (1/V^0.5) m^2 (µm with `binunit` 1) | Cross-term dependence of prwb. | default | none |
| `pprwg` | `pprwg` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of prwg. | default | none |
| `pwr` | `pwr` | `f64 = 0.0` | m^2 | Cross-term dependence of wr. | default | none |
| `pnfactor` | `pnfactor` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of nfactor. | default | none |
| `pdwg` | `pdwg` | `f64 = 0.0` | (m/V) m^2 (µm with `binunit` 1) | Cross-term dependence of dwg. | default | none |
| `pdwb` | `pdwb` | `f64 = 0.0` | (m/V^0.5) m^2 (µm with `binunit` 1) | Cross-term dependence of dwb. | default | none |
| `pvoff` | `pvoff` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of voff. | default | none |
| `peta0` | `peta0` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of eta0. | default | none |
| `petab` | `petab` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of etab. | default | none |
| `pdsub` | `pdsub` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of dsub. | default | none |
| `pcit` | `pcit` | `f64 = 0.0` | (F/m^2) m^2 (µm with `binunit` 1) | Cross-term dependence of cit. | default | none |
| `pcdsc` | `pcdsc` | `f64 = 0.0` | (F/m^2) m^2 (µm with `binunit` 1) | Cross-term dependence of cdsc. | default | none |
| `pcdscb` | `pcdscb` | `f64 = 0.0` | (F/(V m^2)) m^2 (µm with `binunit` 1) | Cross-term dependence of cdscb. | default | none |
| `pcdscd` | `pcdscd` | `f64 = 0.0` | (F/(V m^2)) m^2 (µm with `binunit` 1) | Cross-term dependence of cdscd. | default | none |
| `ppclm` | `ppclm` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of pclm. | default | none |
| `ppdiblc1` | `ppdiblc1` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of pdiblc1. | default | none |
| `ppdiblc2` | `ppdiblc2` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of pdiblc2. | default | none |
| `ppdiblcb` | `ppdiblcb` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of pdiblcb. | default | none |
| `pdrout` | `pdrout` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of drout. | default | none |
| `ppvag` | `ppvag` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of pvag. | default | none |
| `pdelta` | `pdelta` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of delta. | default | none |
| `paii` | `paii` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of aii. | default | none |
| `pbii` | `pbii` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of bii. | default | none |
| `pcii` | `pcii` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of cii. | default | none |
| `pdii` | `pdii` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of dii. | default | none |
| `palpha0` | `palpha0` | `f64 = 0.0` | (m/V) m^2 (µm with `binunit` 1) | Cross-term dependence of alpha0. | default | none |
| `palpha1` | `palpha1` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of alpha1. | default | none |
| `pbeta0` | `pbeta0` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of beta0. | default | none |
| `pagidl` | `pagidl` | `f64 = 0.0` | (1/Ω) m^2 (µm with `binunit` 1) | Cross-term dependence of agidl. | default | none |
| `pbgidl` | `pbgidl` | `f64 = 0.0` | (V/m) m^2 (µm with `binunit` 1) | Cross-term dependence of bgidl. | default | none |
| `pngidl` | `pngidl` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of ngidl. | default | none |
| `pntun` | `pntun` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of ntun. | default | none |
| `pndiode` | `pndiode` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of ndiode. | default | none |
| `pisbjt` | `pisbjt` | `f64 = 0.0` | (A/m^2) m^2 (µm with `binunit` 1) | Cross-term dependence of isbjt. | default | none |
| `pisdif` | `pisdif` | `f64 = 0.0` | (A/m^2) m^2 (µm with `binunit` 1) | Cross-term dependence of isdif. | default | none |
| `pisrec` | `pisrec` | `f64 = 0.0` | (A/m^2) m^2 (µm with `binunit` 1) | Cross-term dependence of isrec. | default | none |
| `pistun` | `pistun` | `f64 = 0.0` | (A/m^2) m^2 (µm with `binunit` 1) | Cross-term dependence of istun. | default | none |
| `pedl` | `pedl` | `f64 = 0.0` | m m^2 (µm with `binunit` 1) | Cross-term dependence of edl. | default | none |
| `pkbjt1` | `pkbjt1` | `f64 = 0.0` | (m/V) m^2 (µm with `binunit` 1) | Cross-term dependence of kbjt1. | default | none |
| `pvsdfb` | `pvsdfb` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of vsdfb. | default | none |
| `pvsdth` | `pvsdth` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of vsdth. | default | none |
| `ic` | `ic` | `[Option<f64>; 5] = [None, None, None, None, None]` | V | Initial voltages, in ngspice's order: the D-S, G-S, B-S, E-S, P-S node differences. Each given element holds its branch in the operating point of a transient (section 16 H7); one left out holds nothing. In ngspice a card of k values gives the first k elements. | option, element by element | none |
| `body` | — | `SoiBody = SoiBody::Floating` | — | How the body is reached, bound by the variant module: `Floating` (four terminals, `bodyMod` 0), `Contact` (the contact `p`; `bodyMod` 2 with `rbody` and `rbsh` zero, else 1), `Node` (`p` and `b` both terminals, `bodyMod` 1). A param of the private `...Device` module only. | structural | none |
| `thermal_port` | — | `bool = false` | — | Whether `t` is a terminal (the `...SelfHeating` variants) or the module's own temperature node, bound by the variant module. A param of the private `...Device` module only. | structural | none |

### The terminal lists of `Bsim3SoiFd`

Each list of terminals ngspice accepts is a module (design 3.1 rule 4). Every module below has the params of the table above, row for row, except the structural rows (`body`, `body_port`, `substrate_port`, `thermal_port`), which it binds; it places the private device module with the terminals it lacks as its own internal nodes. `t` is of the nature `Thermal`; the others are `Electrical`.

| Module | Terminals | ngspice's node list |
| --- | --- | --- |
| `Bsim3SoiFd` | `d, g, s, e` | four nodes `d g s e`: the body floats (`Floating`), `t` is the module's own temperature node |
| `Bsim3SoiFdBodyContact` | `d, g, s, e, p` | five nodes `d g s e p`: the fifth is the body itself with `rbody` and `rbsh` zero, else the contact `p` with the body behind the body resistance (`Contact`) |
| `Bsim3SoiFdBodyNode` | `d, g, s, e, p, b` | six nodes `d g s e p b`: ngspice never connects the sixth node, so `b` takes no contribution (`Node`) |
| `Bsim3SoiFdSelfHeating` | `d, g, s, e, t` | four nodes `d g s e`: ngspice keeps the temperature node inside and connects no outside node to it, so `t` matches ngspice when nothing else is connected to it |
| `Bsim3SoiFdBodyContactSelfHeating` | `d, g, s, e, p, t` | five nodes `d g s e p`; `t` as in the four-node list |
| `Bsim3SoiFdBodyNodeSelfHeating` | `d, g, s, e, p, b, t` | six nodes `d g s e p b`; `t` as in the four-node list |

## `Bsim3SoiDd(d, g, s, e)`

ngspice: element `M`, `.model ... nmos|pmos level=56` (`bsim3soi_dd/`). BSIM3SOI 2.1, dynamically depleted. The equations are written once in the private module `Bsim3SoiDdDevice(d, g, s, e, p, b, t)`; the six terminal lists are the public modules below.

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `polarity` | `nmos`, `pmos` | `MosfetPolarity = MosfetPolarity::Nmos` | — | The type keyword of the model card: `nmos`, `pmos`. | default (ngspice has no default: the card names one) | none |
| `l` | `l` | `f64 = 5e-06` | m | Length. | default | none |
| `w` | `w` | `f64 = 5e-06` | m | Width. | default | none |
| `m` | `m` | `Option<f64>` | — | Parallel Multiplier. | option | none |
| `ad` | `ad` | `f64 = 0.0` | m^2 | Drain area. | default | none |
| `as_` | `as` | `f64 = 0.0` | m^2 | Source area. | default | none |
| `pd` | `pd` | `f64 = 0.0` | m | Drain perimeter. | default | none |
| `ps` | `ps` | `f64 = 0.0` | m | Source perimeter. | default | none |
| `nrd` | `nrd` | `f64 = 1.0` | — | Number of squares in drain. | default | none |
| `nrs` | `nrs` | `f64 = 1.0` | — | Number of squares in source. | default | none |
| `off` | `off` | `bool = false` | — | Device is initially off. | flag | none |
| `bjtoff` | `bjtoff` | `i32 = 0` | — | BJT on/off flag. | default | none |
| `debug` | `debug` | `i32 = 0` | — | BJT on/off flag. | default | none |
| `rth0` | `rth0` | `f64 = 0.0` | K m/W | Instance Thermal Resistance. | default | none |
| `cth0` | `cth0` | `f64 = 0.0` | J/K | Instance Thermal Capacitance. | default | none |
| `nrb` | `nrb` | `f64 = 1.0` | — | Number of squares in body. | default | none |
| `capmod` | `capmod` | `i32 = 2` | — | Capacitance model selector. | default | none |
| `mobmod` | `mobmod` | `i32 = 1` | — | Mobility model selector. | default | none |
| `noimod` | `noimod` | `i32 = 1` | — | Noise model selector. | default | `noimod >= 1 && noimod <= 4` |
| `paramchk` | `paramchk` | `i32 = 0` | — | Model parameter checking selector. | default | none |
| `binunit` | `binunit` | `i32 = 1` | — | Bin unit selector. | default | none |
| `tox` | `tox` | `f64 = 100.0e-10` | m | Gate oxide thickness in meters. | default | `tox > 0.0` |
| `cdsc` | `cdsc` | `f64 = 0.00024` | F/m^2 | Drain/Source and channel coupling capacitance. | default | none |
| `cdscb` | `cdscb` | `f64 = 0.0` | F/(V m^2) | Body-bias dependence of cdsc. | default | none |
| `cdscd` | `cdscd` | `f64 = 0.0` | F/(V m^2) | Drain-bias dependence of cdsc. | default | none |
| `cit` | `cit` | `f64 = 0.0` | F/m^2 | Interface state capacitance. | default | none |
| `nfactor` | `nfactor` | `f64 = 1.0` | — | Subthreshold swing Coefficient. | default | none |
| `vsat` | `vsat` | `f64 = 80000.0` | m/s | Saturation velocity at tnom. | default | none |
| `at` | `at` | `f64 = 33000.0` | m/s | Temperature coefficient of vsat. | default | none |
| `a0` | `a0` | `f64 = 1.0` | — | Non-uniform depletion width effect coefficient. | default | none |
| `ags` | `ags` | `f64 = 0.0` | 1/V | Gate bias coefficient of Abulk. | default | none |
| `a1` | `a1` | `f64 = 0.0` | 1/V | Non-saturation effect coefficient. | default | none |
| `a2` | `a2` | `f64 = 1.0` | — | Non-saturation effect coefficient. | default | none |
| `keta` | `keta` | `f64 = -0.6` | 1/V | Body-bias coefficient of non-uniform depletion width effect. | default | none |
| `nsub` | `nsub` | `f64 = 6e16` | 1/cm^3 | Substrate doping concentration with polarity. | default | none |
| `nch` | `nch` | `Option<f64>` | 1/cm^3 | Channel doping concentration. | option | none |
| `ngate` | `ngate` | `f64 = 0.0` | 1/cm^3 | Poly-gate doping concentration. | default | none |
| `gamma1` | `gamma1` | `Option<f64>` | V^0.5 | Vth body coefficient. | option | none |
| `gamma2` | `gamma2` | `Option<f64>` | V^0.5 | Vth body coefficient. | option | none |
| `vbx` | `vbx` | `Option<f64>` | V | Vth transition body Voltage. | option | none |
| `vbm` | `vbm` | `f64 = -3.0` | V | Maximum body voltage. | default | none |
| `xt` | `xt` | `f64 = 1.55e-7` | m | Doping depth. | default | none |
| `k1` | `k1` | `Option<f64>` | V^0.5 | Bulk effect coefficient 1. | option | none |
| `kt1` | `kt1` | `f64 = -0.11` | V | Temperature coefficient of Vth. | default | none |
| `kt1l` | `kt1l` | `f64 = 0.0` | V m | Temperature coefficient of Vth. | default | none |
| `kt2` | `kt2` | `f64 = 0.022` | — | Body-coefficient of kt1. | default | none |
| `k2` | `k2` | `Option<f64>` | — | Bulk effect coefficient 2. | option | none |
| `k3` | `k3` | `f64 = 0.0` | — | Narrow width effect coefficient. | default | none |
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
| `dsub` | `dsub` | `Option<f64>` | — | DIBL coefficient in the subthreshold region. | computed | none |
| `vth0` | `vth0` | `Option<f64>` | V | Threshold voltage. | option | none |
| `ua` | `ua` | `f64 = 2.25e-09` | m/V | Linear gate dependence of mobility. | default | none |
| `ua1` | `ua1` | `f64 = 4.31e-09` | m/(V K) | Temperature coefficient of ua. | default | none |
| `ub` | `ub` | `f64 = 5.87e-19` | (m/V)^2 | Quadratic gate dependence of mobility. | default | none |
| `ub1` | `ub1` | `f64 = -7.61e-18` | (m/V)^2/K | Temperature coefficient of ub. | default | none |
| `uc` | `uc` | `Option<f64>` | 1/V | Body-bias dependence of mobility. | computed | none |
| `uc1` | `uc1` | `Option<f64>` | 1/(V K) | Temperature coefficient of uc. | computed | none |
| `u0` | `u0` | `Option<f64>` | m^2/(V s) | Low-field mobility at Tnom. | computed | none |
| `ute` | `ute` | `f64 = -1.5` | — | Temperature coefficient of mobility. | default | none |
| `voff` | `voff` | `f64 = -0.08` | V | Threshold voltage offset. | default | none |
| `tnom` | `tnom` | `f64 = 27.0` | °C | Parameter measurement temperature. | computed (ngspice: the run's nominal temperature, design 3.4 rule 6) | none |
| `cgso` | `cgso` | `Option<f64>` | F/m | Gate-source overlap capacitance per width. | option | none |
| `cgdo` | `cgdo` | `Option<f64>` | F/m | Gate-drain overlap capacitance per width. | option | none |
| `cgeo` | `cgeo` | `f64 = 0.0` | F/m | Gate-substrate overlap capacitance. | default | none |
| `xpart` | `xpart` | `f64 = 0.0` | — | Channel charge partitioning. | default | none |
| `delta` | `delta` | `f64 = 0.01` | V | Effective Vds parameter. | default | none |
| `rsh` | `rsh` | `f64 = 0.0` | Ω/□ | Source-drain sheet resistance. | default | none |
| `rdsw` | `rdsw` | `f64 = 100.0` | Ω μm | Source-drain resistance per width. | default | none |
| `prwg` | `prwg` | `f64 = 0.0` | 1/V | Gate-bias effect on parasitic resistance. | default | none |
| `prwb` | `prwb` | `f64 = 0.0` | 1/V^0.5 | Body-effect on parasitic resistance. | default | none |
| `prt` | `prt` | `f64 = 0.0` | Ω μm | Temperature coefficient of parasitic resistance. | default | none |
| `eta0` | `eta0` | `f64 = 0.08` | — | Subthreshold region DIBL coefficient. | default | none |
| `etab` | `etab` | `f64 = -0.07` | 1/V | Subthreshold region DIBL coefficient. | default | none |
| `pclm` | `pclm` | `f64 = 1.3` | — | Channel length modulation Coefficient. | default | none |
| `pdiblc1` | `pdiblc1` | `f64 = 0.39` | — | Drain-induced barrier lowering coefficient. | default | none |
| `pdiblc2` | `pdiblc2` | `f64 = 0.0086` | — | Drain-induced barrier lowering coefficient. | default | none |
| `pdiblcb` | `pdiblcb` | `f64 = 0.0` | 1/V | Body-effect on drain-induced barrier lowering. | default | none |
| `pvag` | `pvag` | `f64 = 0.0` | — | Gate dependence of output resistance parameter. | default | none |
| `shmod` | `shmod` | `i32 = 0` | — | Self heating mode selector. | default | none |
| `tbox` | `tbox` | `f64 = 3e-7` | m | Back gate oxide thickness in meters. | default | `tbox > 0.0` |
| `tsi` | `tsi` | `f64 = 1e-07` | m | Silicon-on-insulator thickness in meters. | default | none |
| `xj` | `xj` | `Option<f64>` | m | Junction Depth. | computed | none |
| `kb1` | `kb1` | `f64 = 1.0` | — | Backgate coupling coefficient at strong inversion. | default | none |
| `kb3` | `kb3` | `f64 = 1.0` | — | Backgate coupling coefficient at subthreshold. | default | none |
| `dvbd0` | `dvbd0` | `f64 = 0.0` | — | First coefficient of short-channel effect on Vbs0t. | default | none |
| `dvbd1` | `dvbd1` | `f64 = 0.0` | — | Second coefficient of short-channel effect on Vbs0t. | default | `dvbd1 >= 0.0` |
| `vbsa` | `vbsa` | `f64 = 0.0` | V | Vbs0t offset voltage. | default | none |
| `delp` | `delp` | `f64 = 0.02` | V | Offset constant for limiting Vbseff to Phis. | default | none |
| `rbody` | `rbody` | `f64 = 0.0` | Ω/□ | Intrinsic body contact sheet resistance. | default | none |
| `rbsh` | `rbsh` | `f64 = 0.0` | Ω/□ | Extrinsic body contact sheet resistance. | default | none |
| `adice0` | `adice0` | `f64 = 1.0` | — | DICE constant for bulk charge effect. | default | none |
| `abp` | `abp` | `f64 = 1.0` | — | Gate bias coefficient for Xcsat calculation. | default | none |
| `mxc` | `mxc` | `f64 = -0.9` | — | A smoothing parameter for Xcsat calculation. | default | none |
| `aii` | `aii` | `f64 = 0.0` | 1/V | 1st Vdsatii parameter. | default | none |
| `bii` | `bii` | `f64 = 0.0` | V | 2nd Vdsatii parameter. | default | none |
| `cii` | `cii` | `f64 = 0.0` | — | 3rd Vdsatii parameter. | default | none |
| `dii` | `dii` | `f64 = -1.0` | V | 4th Vdsatii parameter. | default | none |
| `ngidl` | `ngidl` | `f64 = 1.2` | V | GIDL first parameter. | default | none |
| `agidl` | `agidl` | `f64 = 0.0` | 1/Ω | GIDL second parameter. | default | none |
| `bgidl` | `bgidl` | `f64 = 0.0` | V/m | GIDL third parameter. | default | none |
| `ndiode` | `ndiode` | `f64 = 1.0` | — | Diode non-ideality factor. | default | none |
| `ntun` | `ntun` | `f64 = 10.0` | — | Reverse tunneling non-ideality factor. | default | none |
| `isbjt` | `isbjt` | `f64 = 1e-06` | A/m^2 | BJT emitter injection constant. | default | none |
| `isdif` | `isdif` | `f64 = 0.0` | A/m^2 | Body to S/D injection constant. | default | none |
| `isrec` | `isrec` | `f64 = 1e-05` | A/m^2 | Recombination in depletion constant. | default | none |
| `istun` | `istun` | `f64 = 0.0` | A/m^2 | Tunneling diode constant. | default | none |
| `xbjt` | `xbjt` | `f64 = 2.0` | — | Temperature coefficient for Isbjt. | default | none |
| `xrec` | `xrec` | `f64 = 20.0` | — | Temperature coefficient for Isrec. | default | none |
| `xtun` | `xtun` | `f64 = 0.0` | — | Temperature coefficient for Istun. | default | none |
| `edl` | `edl` | `f64 = 2e-06` | m | Electron diffusion length. | default | none |
| `kbjt1` | `kbjt1` | `f64 = 0.0` | m/V | Vds dependency on BJT base width. | default | none |
| `tt` | `tt` | `f64 = 1e-12` | s | Diffusion capacitance transit time coefficient. | default | none |
| `vsdth` | `vsdth` | `Option<f64>` | V | Source/Drain diffusion threshold voltage. | option | none |
| `vsdfb` | `vsdfb` | `Option<f64>` | V | Source/Drain diffusion flatband voltage. | option | none |
| `csdmin` | `csdmin` | `Option<f64>` | F/m^2 | Source/Drain diffusion bottom minimum capacitance. | option | none |
| `asd` | `asd` | `f64 = 0.3` | — | Source/Drain diffusion smoothing parameter. | default | none |
| `pbswg` | `pbswg` | `f64 = 0.7` | V | Source/drain (gate side) sidewall junction capacitance built in potential. | default | none |
| `mjswg` | `mjswg` | `f64 = 0.5` | — | Source/drain (gate side) sidewall junction capacitance grading coefficient. | default | none |
| `cjswg` | `cjswg` | `f64 = 1e-10` | F/m | Source/drain (gate side) sidewall junction capacitance per unit width. | default | none |
| `csdesw` | `csdesw` | `f64 = 0.0` | F/m | Source/drain sidewall fringing constant. | default | none |
| `lint` | `lint` | `f64 = 0.0` | m | Length reduction parameter. | default | none |
| `ll` | `ll` | `f64 = 0.0` | m^lln | Length reduction parameter. | default | none |
| `lln` | `lln` | `f64 = 1.0` | — | Length reduction parameter. | default | none |
| `lw` | `lw` | `f64 = 0.0` | m^lwn | Length reduction parameter. | default | none |
| `lwn` | `lwn` | `f64 = 1.0` | — | Length reduction parameter. | default | none |
| `lwl` | `lwl` | `f64 = 0.0` | m^(lwn+lln) | Length reduction parameter. | default | none |
| `wr` | `wr` | `f64 = 1.0` | — | Width dependence of rds. | default | none |
| `wint` | `wint` | `f64 = 0.0` | m | Width reduction parameter. | default | none |
| `dwg` | `dwg` | `f64 = 0.0` | m/V | Width reduction parameter. | default | none |
| `dwb` | `dwb` | `f64 = 0.0` | m/V^0.5 | Width reduction parameter. | default | none |
| `wl` | `wl` | `f64 = 0.0` | m^wln | Width reduction parameter. | default | none |
| `wln` | `wln` | `f64 = 1.0` | — | Width reduction parameter. | default | none |
| `ww` | `ww` | `f64 = 0.0` | m^wwn | Width reduction parameter. | default | none |
| `wwn` | `wwn` | `f64 = 1.0` | — | Width reduction parameter. | default | none |
| `wwl` | `wwl` | `f64 = 0.0` | m^(wwn+wln) | Width reduction parameter. | default | `effective_size(l, lint, ll, lw, lwl, l, w, lln, lwn) > 0.0` |
| `b0` | `b0` | `f64 = 0.0` | m | Abulk narrow width parameter. | default | none |
| `b1` | `b1` | `f64 = 0.0` | m | Abulk narrow width parameter. | default | none |
| `cgsl` | `cgsl` | `f64 = 0.0` | F/m | New C-V model parameter. | default | none |
| `cgdl` | `cgdl` | `f64 = 0.0` | F/m | New C-V model parameter. | default | none |
| `ckappa` | `ckappa` | `f64 = 0.6` | V | New C-V model parameter. | default | none |
| `cf` | `cf` | `Option<f64>` | F/m | Fringe capacitance parameter. | computed | none |
| `clc` | `clc` | `f64 = 0.1e-7` | m | Vdsat parameter for C-V model. | default | `clc >= 0.0` |
| `cle` | `cle` | `f64 = 0.0` | — | Vdsat parameter for C-V model. | default | none |
| `dwc` | `dwc` | `Option<f64>` | m | Delta W for C-V model. | computed | none |
| `dlc` | `dlc` | `Option<f64>` | m | Delta L for C-V model. | option | `effective_size(l, dlc.unwrap_or(lint), ll, lw, lwl, l, w, lln, lwn) > 0.0` |
| `alpha0` | `alpha0` | `f64 = 0.0` | m/V | Substrate current model parameter. | default | none |
| `alpha1` | `alpha1` | `f64 = 1.0` | 1/V | Substrate current model parameter. | default | none |
| `beta0` | `beta0` | `f64 = 30.0` | V | Substrate current model parameter. | default | none |
| `noia` | `noia` | `Option<f64>` | — | Flicker noise parameter. | option | none |
| `noib` | `noib` | `Option<f64>` | — | Flicker noise parameter. | option | none |
| `noic` | `noic` | `Option<f64>` | — | Flicker noise parameter. | option | none |
| `em` | `em` | `f64 = 41000000.0` | V/m | Flicker noise parameter. | default | none |
| `ef` | `ef` | `f64 = 1.0` | — | Flicker noise frequency exponent. | default | none |
| `af` | `af` | `f64 = 1.0` | — | Flicker noise exponent. | default | none |
| `kf` | `kf` | `f64 = 0.0` | — | Flicker noise coefficient. | default | none |
| `noif` | `noif` | `f64 = 1.0` | — | Floating body excess noise ideality factor. | default | none |
| `lnch` | `lnch` | `f64 = 0.0` | (1/cm^3) m (µm with `binunit` 1) | Length dependence of nch. | default | none |
| `lnsub` | `lnsub` | `f64 = 0.0` | (1/cm^3) m (µm with `binunit` 1) | Length dependence of nsub. | default | none |
| `lngate` | `lngate` | `f64 = 0.0` | (1/cm^3) m (µm with `binunit` 1) | Length dependence of ngate. | default | none |
| `lvth0` | `lvth0` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of vth0. | default | none |
| `lk1` | `lk1` | `f64 = 0.0` | V^0.5 m (µm with `binunit` 1) | Length dependence of k1. | default | none |
| `lk2` | `lk2` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of k2. | default | none |
| `lk3` | `lk3` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of k3. | default | none |
| `lk3b` | `lk3b` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of k3b. | default | none |
| `lvbsa` | `lvbsa` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of vbsa. | default | none |
| `ldelp` | `ldelp` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of delp. | default | none |
| `lkb1` | `lkb1` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of kb1. | default | none |
| `lkb3` | `lkb3` | `f64 = 1.0` | m (µm with `binunit` 1) | Length dependence of kb3. | default | none |
| `ldvbd0` | `ldvbd0` | `f64 = 1.0` | m (µm with `binunit` 1) | Length dependence of dvbd0. | default | none |
| `ldvbd1` | `ldvbd1` | `f64 = 1.0` | m (µm with `binunit` 1) | Length dependence of dvbd1. | default | none |
| `lw0` | `lw0` | `f64 = 0.0` | m m (µm with `binunit` 1) | Length dependence of w0. | default | none |
| `lnlx` | `lnlx` | `f64 = 0.0` | m m (µm with `binunit` 1) | Length dependence of nlx. | default | none |
| `ldvt0` | `ldvt0` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of dvt0. | default | none |
| `ldvt1` | `ldvt1` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of dvt1. | default | none |
| `ldvt2` | `ldvt2` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of dvt2. | default | none |
| `ldvt0w` | `ldvt0w` | `f64 = 0.0` | (1/m) m (µm with `binunit` 1) | Length dependence of dvt0w. | default | none |
| `ldvt1w` | `ldvt1w` | `f64 = 0.0` | (1/m) m (µm with `binunit` 1) | Length dependence of dvt1w. | default | none |
| `ldvt2w` | `ldvt2w` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of dvt2w. | default | none |
| `lu0` | `lu0` | `f64 = 0.0` | (m^2/(V s)) m (µm with `binunit` 1) | Length dependence of u0. | default | none |
| `lua` | `lua` | `f64 = 0.0` | (m/V) m (µm with `binunit` 1) | Length dependence of ua. | default | none |
| `lub` | `lub` | `f64 = 0.0` | ((m/V)^2) m (µm with `binunit` 1) | Length dependence of ub. | default | none |
| `luc` | `luc` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of uc. | default | none |
| `lvsat` | `lvsat` | `f64 = 0.0` | (m/s) m (µm with `binunit` 1) | Length dependence of vsat. | default | none |
| `la0` | `la0` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of a0. | default | none |
| `lags` | `lags` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of ags. | default | none |
| `lb0` | `lb0` | `f64 = 0.0` | m m (µm with `binunit` 1) | Length dependence of b0. | default | none |
| `lb1` | `lb1` | `f64 = 0.0` | m m (µm with `binunit` 1) | Length dependence of b1. | default | none |
| `lketa` | `lketa` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of keta. | default | none |
| `labp` | `labp` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of abp. | default | none |
| `lmxc` | `lmxc` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of mxc. | default | none |
| `ladice0` | `ladice0` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of adice0. | default | none |
| `la1` | `la1` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of a1. | default | none |
| `la2` | `la2` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of a2. | default | none |
| `lrdsw` | `lrdsw` | `f64 = 0.0` | (Ω μm) m (µm with `binunit` 1) | Length dependence of rdsw. | default | none |
| `lprwb` | `lprwb` | `f64 = 0.0` | (1/V^0.5) m (µm with `binunit` 1) | Length dependence of prwb. | default | none |
| `lprwg` | `lprwg` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of prwg. | default | none |
| `lwr` | `lwr` | `f64 = 0.0` | m | Length dependence of wr. | default | none |
| `lnfactor` | `lnfactor` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of nfactor. | default | none |
| `ldwg` | `ldwg` | `f64 = 0.0` | (m/V) m (µm with `binunit` 1) | Length dependence of dwg. | default | none |
| `ldwb` | `ldwb` | `f64 = 0.0` | (m/V^0.5) m (µm with `binunit` 1) | Length dependence of dwb. | default | none |
| `lvoff` | `lvoff` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of voff. | default | none |
| `leta0` | `leta0` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of eta0. | default | none |
| `letab` | `letab` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of etab. | default | none |
| `ldsub` | `ldsub` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of dsub. | default | none |
| `lcit` | `lcit` | `f64 = 0.0` | (F/m^2) m (µm with `binunit` 1) | Length dependence of cit. | default | none |
| `lcdsc` | `lcdsc` | `f64 = 0.0` | (F/m^2) m (µm with `binunit` 1) | Length dependence of cdsc. | default | none |
| `lcdscb` | `lcdscb` | `f64 = 0.0` | (F/(V m^2)) m (µm with `binunit` 1) | Length dependence of cdscb. | default | none |
| `lcdscd` | `lcdscd` | `f64 = 0.0` | (F/(V m^2)) m (µm with `binunit` 1) | Length dependence of cdscd. | default | none |
| `lpclm` | `lpclm` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of pclm. | default | none |
| `lpdiblc1` | `lpdiblc1` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of pdiblc1. | default | none |
| `lpdiblc2` | `lpdiblc2` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of pdiblc2. | default | none |
| `lpdiblcb` | `lpdiblcb` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of pdiblcb. | default | none |
| `ldrout` | `ldrout` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of drout. | default | none |
| `lpvag` | `lpvag` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of pvag. | default | none |
| `ldelta` | `ldelta` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of delta. | default | none |
| `laii` | `laii` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of aii. | default | none |
| `lbii` | `lbii` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of bii. | default | none |
| `lcii` | `lcii` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of cii. | default | none |
| `ldii` | `ldii` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of dii. | default | none |
| `lalpha0` | `lalpha0` | `f64 = 0.0` | (m/V) m (µm with `binunit` 1) | Length dependence of alpha0. | default | none |
| `lalpha1` | `lalpha1` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of alpha1. | default | none |
| `lbeta0` | `lbeta0` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of beta0. | default | none |
| `lagidl` | `lagidl` | `f64 = 0.0` | (1/Ω) m (µm with `binunit` 1) | Length dependence of agidl. | default | none |
| `lbgidl` | `lbgidl` | `f64 = 0.0` | (V/m) m (µm with `binunit` 1) | Length dependence of bgidl. | default | none |
| `lngidl` | `lngidl` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of ngidl. | default | none |
| `lntun` | `lntun` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of ntun. | default | none |
| `lndiode` | `lndiode` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of ndiode. | default | none |
| `lisbjt` | `lisbjt` | `f64 = 0.0` | (A/m^2) m (µm with `binunit` 1) | Length dependence of isbjt. | default | none |
| `lisdif` | `lisdif` | `f64 = 0.0` | (A/m^2) m (µm with `binunit` 1) | Length dependence of isdif. | default | none |
| `lisrec` | `lisrec` | `f64 = 0.0` | (A/m^2) m (µm with `binunit` 1) | Length dependence of isrec. | default | none |
| `listun` | `listun` | `f64 = 0.0` | (A/m^2) m (µm with `binunit` 1) | Length dependence of istun. | default | none |
| `ledl` | `ledl` | `f64 = 0.0` | m m (µm with `binunit` 1) | Length dependence of edl. | default | none |
| `lkbjt1` | `lkbjt1` | `f64 = 0.0` | (m/V) m (µm with `binunit` 1) | Length dependence of kbjt1. | default | none |
| `lvsdfb` | `lvsdfb` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of vsdfb. | default | none |
| `lvsdth` | `lvsdth` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of vsdth. | default | none |
| `wnch` | `wnch` | `f64 = 0.0` | (1/cm^3) m (µm with `binunit` 1) | Width dependence of nch. | default | none |
| `wnsub` | `wnsub` | `f64 = 0.0` | (1/cm^3) m (µm with `binunit` 1) | Width dependence of nsub. | default | none |
| `wngate` | `wngate` | `f64 = 0.0` | (1/cm^3) m (µm with `binunit` 1) | Width dependence of ngate. | default | none |
| `wvth0` | `wvth0` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of vth0. | default | none |
| `wk1` | `wk1` | `f64 = 0.0` | V^0.5 m (µm with `binunit` 1) | Width dependence of k1. | default | none |
| `wk2` | `wk2` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of k2. | default | none |
| `wk3` | `wk3` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of k3. | default | none |
| `wk3b` | `wk3b` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of k3b. | default | none |
| `wvbsa` | `wvbsa` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of vbsa. | default | none |
| `wdelp` | `wdelp` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of delp. | default | none |
| `wkb1` | `wkb1` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of kb1. | default | none |
| `wkb3` | `wkb3` | `f64 = 1.0` | m (µm with `binunit` 1) | Width dependence of kb3. | default | none |
| `wdvbd0` | `wdvbd0` | `f64 = 1.0` | m (µm with `binunit` 1) | Width dependence of dvbd0. | default | none |
| `wdvbd1` | `wdvbd1` | `f64 = 1.0` | m (µm with `binunit` 1) | Width dependence of dvbd1. | default | none |
| `ww0` | `ww0` | `f64 = 0.0` | m m (µm with `binunit` 1) | Width dependence of w0. | default | none |
| `wnlx` | `wnlx` | `f64 = 0.0` | m m (µm with `binunit` 1) | Width dependence of nlx. | default | none |
| `wdvt0` | `wdvt0` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of dvt0. | default | none |
| `wdvt1` | `wdvt1` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of dvt1. | default | none |
| `wdvt2` | `wdvt2` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of dvt2. | default | none |
| `wdvt0w` | `wdvt0w` | `f64 = 0.0` | (1/m) m (µm with `binunit` 1) | Width dependence of dvt0w. | default | none |
| `wdvt1w` | `wdvt1w` | `f64 = 0.0` | (1/m) m (µm with `binunit` 1) | Width dependence of dvt1w. | default | none |
| `wdvt2w` | `wdvt2w` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of dvt2w. | default | none |
| `wu0` | `wu0` | `f64 = 0.0` | (m^2/(V s)) m (µm with `binunit` 1) | Width dependence of u0. | default | none |
| `wua` | `wua` | `f64 = 0.0` | (m/V) m (µm with `binunit` 1) | Width dependence of ua. | default | none |
| `wub` | `wub` | `f64 = 0.0` | ((m/V)^2) m (µm with `binunit` 1) | Width dependence of ub. | default | none |
| `wuc` | `wuc` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of uc. | default | none |
| `wvsat` | `wvsat` | `f64 = 0.0` | (m/s) m (µm with `binunit` 1) | Width dependence of vsat. | default | none |
| `wa0` | `wa0` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of a0. | default | none |
| `wags` | `wags` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of ags. | default | none |
| `wb0` | `wb0` | `f64 = 0.0` | m m (µm with `binunit` 1) | Width dependence of b0. | default | none |
| `wb1` | `wb1` | `f64 = 0.0` | m m (µm with `binunit` 1) | Width dependence of b1. | default | none |
| `wketa` | `wketa` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of keta. | default | none |
| `wabp` | `wabp` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of abp. | default | none |
| `wmxc` | `wmxc` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of mxc. | default | none |
| `wadice0` | `wadice0` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of adice0. | default | none |
| `wa1` | `wa1` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of a1. | default | none |
| `wa2` | `wa2` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of a2. | default | none |
| `wrdsw` | `wrdsw` | `f64 = 0.0` | (Ω μm) m (µm with `binunit` 1) | Width dependence of rdsw. | default | none |
| `wprwb` | `wprwb` | `f64 = 0.0` | (1/V^0.5) m (µm with `binunit` 1) | Width dependence of prwb. | default | none |
| `wprwg` | `wprwg` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of prwg. | default | none |
| `wwr` | `wwr` | `f64 = 0.0` | m | Width dependence of wr. | default | none |
| `wnfactor` | `wnfactor` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of nfactor. | default | none |
| `wdwg` | `wdwg` | `f64 = 0.0` | (m/V) m (µm with `binunit` 1) | Width dependence of dwg. | default | none |
| `wdwb` | `wdwb` | `f64 = 0.0` | (m/V^0.5) m (µm with `binunit` 1) | Width dependence of dwb. | default | none |
| `wvoff` | `wvoff` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of voff. | default | none |
| `weta0` | `weta0` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of eta0. | default | none |
| `wetab` | `wetab` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of etab. | default | none |
| `wdsub` | `wdsub` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of dsub. | default | none |
| `wcit` | `wcit` | `f64 = 0.0` | (F/m^2) m (µm with `binunit` 1) | Width dependence of cit. | default | none |
| `wcdsc` | `wcdsc` | `f64 = 0.0` | (F/m^2) m (µm with `binunit` 1) | Width dependence of cdsc. | default | none |
| `wcdscb` | `wcdscb` | `f64 = 0.0` | (F/(V m^2)) m (µm with `binunit` 1) | Width dependence of cdscb. | default | none |
| `wcdscd` | `wcdscd` | `f64 = 0.0` | (F/(V m^2)) m (µm with `binunit` 1) | Width dependence of cdscd. | default | none |
| `wpclm` | `wpclm` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of pclm. | default | none |
| `wpdiblc1` | `wpdiblc1` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of pdiblc1. | default | none |
| `wpdiblc2` | `wpdiblc2` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of pdiblc2. | default | none |
| `wpdiblcb` | `wpdiblcb` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of pdiblcb. | default | none |
| `wdrout` | `wdrout` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of drout. | default | none |
| `wpvag` | `wpvag` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of pvag. | default | none |
| `wdelta` | `wdelta` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of delta. | default | none |
| `waii` | `waii` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of aii. | default | none |
| `wbii` | `wbii` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of bii. | default | none |
| `wcii` | `wcii` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of cii. | default | none |
| `wdii` | `wdii` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of dii. | default | none |
| `walpha0` | `walpha0` | `f64 = 0.0` | (m/V) m (µm with `binunit` 1) | Width dependence of alpha0. | default | none |
| `walpha1` | `walpha1` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of alpha1. | default | none |
| `wbeta0` | `wbeta0` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of beta0. | default | none |
| `wagidl` | `wagidl` | `f64 = 0.0` | (1/Ω) m (µm with `binunit` 1) | Width dependence of agidl. | default | none |
| `wbgidl` | `wbgidl` | `f64 = 0.0` | (V/m) m (µm with `binunit` 1) | Width dependence of bgidl. | default | none |
| `wngidl` | `wngidl` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of ngidl. | default | none |
| `wntun` | `wntun` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of ntun. | default | none |
| `wndiode` | `wndiode` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of ndiode. | default | none |
| `wisbjt` | `wisbjt` | `f64 = 0.0` | (A/m^2) m (µm with `binunit` 1) | Width dependence of isbjt. | default | none |
| `wisdif` | `wisdif` | `f64 = 0.0` | (A/m^2) m (µm with `binunit` 1) | Width dependence of isdif. | default | none |
| `wisrec` | `wisrec` | `f64 = 0.0` | (A/m^2) m (µm with `binunit` 1) | Width dependence of isrec. | default | none |
| `wistun` | `wistun` | `f64 = 0.0` | (A/m^2) m (µm with `binunit` 1) | Width dependence of istun. | default | none |
| `wedl` | `wedl` | `f64 = 0.0` | m m (µm with `binunit` 1) | Width dependence of edl. | default | none |
| `wkbjt1` | `wkbjt1` | `f64 = 0.0` | (m/V) m (µm with `binunit` 1) | Width dependence of kbjt1. | default | none |
| `wvsdfb` | `wvsdfb` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of vsdfb. | default | none |
| `wvsdth` | `wvsdth` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of vsdth. | default | none |
| `pnch` | `pnch` | `f64 = 0.0` | (1/cm^3) m^2 (µm with `binunit` 1) | Cross-term dependence of nch. | default | `instance_npeak(nch, lnch, wnch, pnch, l, w, lint, ll, lln, lw, lwn, lwl, wint, wl, wln, ww, wwn, wwl, binunit) > 0.0` |
| `pnsub` | `pnsub` | `f64 = 0.0` | (1/cm^3) m^2 (µm with `binunit` 1) | Cross-term dependence of nsub. | default | none |
| `pngate` | `pngate` | `f64 = 0.0` | (1/cm^3) m^2 (µm with `binunit` 1) | Cross-term dependence of ngate. | default | `instance_binned(ngate_scaled(ngate), lngate, wngate, pngate, l, w, lint, ll, lln, lw, lwn, lwl, wint, wl, wln, ww, wwn, wwl, binunit) >= 0.0` |
| `pvth0` | `pvth0` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of vth0. | default | none |
| `pk1` | `pk1` | `f64 = 0.0` | V^0.5 m^2 (µm with `binunit` 1) | Cross-term dependence of k1. | default | none |
| `pk2` | `pk2` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of k2. | default | none |
| `pk3` | `pk3` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of k3. | default | none |
| `pk3b` | `pk3b` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of k3b. | default | none |
| `pvbsa` | `pvbsa` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of vbsa. | default | none |
| `pdelp` | `pdelp` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of delp. | default | none |
| `pkb1` | `pkb1` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of kb1. | default | none |
| `pkb3` | `pkb3` | `f64 = 1.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of kb3. | default | none |
| `pdvbd0` | `pdvbd0` | `f64 = 1.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of dvbd0. | default | none |
| `pdvbd1` | `pdvbd1` | `f64 = 1.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of dvbd1. | default | none |
| `pw0` | `pw0` | `f64 = 0.0` | m m^2 (µm with `binunit` 1) | Cross-term dependence of w0. | default | `instance_binned(w0, lw0, ww0, pw0, l, w, lint, ll, lln, lw, lwn, lwl, wint, wl, wln, ww, wwn, wwl, binunit) != -effective_size(w, wint, wl, ww, wwl, l, w, wln, wwn)` |
| `pnlx` | `pnlx` | `f64 = 0.0` | m m^2 (µm with `binunit` 1) | Cross-term dependence of nlx. | default | `instance_binned(nlx, lnlx, wnlx, pnlx, l, w, lint, ll, lln, lw, lwn, lwl, wint, wl, wln, ww, wwn, wwl, binunit) >= -effective_size(l, lint, ll, lw, lwl, l, w, lln, lwn)` |
| `pdvt0` | `pdvt0` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of dvt0. | default | none |
| `pdvt1` | `pdvt1` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of dvt1. | default | `instance_binned(dvt1, ldvt1, wdvt1, pdvt1, l, w, lint, ll, lln, lw, lwn, lwl, wint, wl, wln, ww, wwn, wwl, binunit) >= 0.0` |
| `pdvt2` | `pdvt2` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of dvt2. | default | none |
| `pdvt0w` | `pdvt0w` | `f64 = 0.0` | (1/m) m^2 (µm with `binunit` 1) | Cross-term dependence of dvt0w. | default | none |
| `pdvt1w` | `pdvt1w` | `f64 = 0.0` | (1/m) m^2 (µm with `binunit` 1) | Cross-term dependence of dvt1w. | default | `instance_binned(dvt1w, ldvt1w, wdvt1w, pdvt1w, l, w, lint, ll, lln, lw, lwn, lwl, wint, wl, wln, ww, wwn, wwl, binunit) >= 0.0` |
| `pdvt2w` | `pdvt2w` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of dvt2w. | default | none |
| `pu0` | `pu0` | `f64 = 0.0` | (m^2/(V s)) m^2 (µm with `binunit` 1) | Cross-term dependence of u0. | default | `instance_binned(default_mobility(u0, polarity), lu0, wu0, pu0, l, w, lint, ll, lln, lw, lwn, lwl, wint, wl, wln, ww, wwn, wwl, binunit) > 0.0` |
| `pua` | `pua` | `f64 = 0.0` | (m/V) m^2 (µm with `binunit` 1) | Cross-term dependence of ua. | default | none |
| `pub_` | `pub` | `f64 = 0.0` | ((m/V)^2) m^2 (µm with `binunit` 1) | Cross-term dependence of ub. | default | none |
| `puc` | `puc` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of uc. | default | none |
| `pvsat` | `pvsat` | `f64 = 0.0` | (m/s) m^2 (µm with `binunit` 1) | Cross-term dependence of vsat. | default | none |
| `pa0` | `pa0` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of a0. | default | none |
| `pags` | `pags` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of ags. | default | none |
| `pb0` | `pb0` | `f64 = 0.0` | m m^2 (µm with `binunit` 1) | Cross-term dependence of b0. | default | none |
| `pb1` | `pb1` | `f64 = 0.0` | m m^2 (µm with `binunit` 1) | Cross-term dependence of b1. | default | `instance_binned(b1, lb1, wb1, pb1, l, w, lint, ll, lln, lw, lwn, lwl, wint, wl, wln, ww, wwn, wwl, binunit) != -effective_size(w, wint, wl, ww, wwl, l, w, wln, wwn)` |
| `pketa` | `pketa` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of keta. | default | none |
| `pabp` | `pabp` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of abp. | default | none |
| `pmxc` | `pmxc` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of mxc. | default | none |
| `padice0` | `padice0` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of adice0. | default | none |
| `pa1` | `pa1` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of a1. | default | none |
| `pa2` | `pa2` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of a2. | default | none |
| `prdsw` | `prdsw` | `f64 = 0.0` | (Ω μm) m^2 (µm with `binunit` 1) | Cross-term dependence of rdsw. | default | none |
| `pprwb` | `pprwb` | `f64 = 0.0` | (1/V^0.5) m^2 (µm with `binunit` 1) | Cross-term dependence of prwb. | default | none |
| `pprwg` | `pprwg` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of prwg. | default | none |
| `pwr` | `pwr` | `f64 = 0.0` | m^2 | Cross-term dependence of wr. | default | none |
| `pnfactor` | `pnfactor` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of nfactor. | default | none |
| `pdwg` | `pdwg` | `f64 = 0.0` | (m/V) m^2 (µm with `binunit` 1) | Cross-term dependence of dwg. | default | none |
| `pdwb` | `pdwb` | `f64 = 0.0` | (m/V^0.5) m^2 (µm with `binunit` 1) | Cross-term dependence of dwb. | default | none |
| `pvoff` | `pvoff` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of voff. | default | none |
| `peta0` | `peta0` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of eta0. | default | none |
| `petab` | `petab` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of etab. | default | none |
| `pdsub` | `pdsub` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of dsub. | default | `instance_binned(dsub.unwrap_or(drout), ldsub, wdsub, pdsub, l, w, lint, ll, lln, lw, lwn, lwl, wint, wl, wln, ww, wwn, wwl, binunit) >= 0.0` |
| `pcit` | `pcit` | `f64 = 0.0` | (F/m^2) m^2 (µm with `binunit` 1) | Cross-term dependence of cit. | default | none |
| `pcdsc` | `pcdsc` | `f64 = 0.0` | (F/m^2) m^2 (µm with `binunit` 1) | Cross-term dependence of cdsc. | default | none |
| `pcdscb` | `pcdscb` | `f64 = 0.0` | (F/(V m^2)) m^2 (µm with `binunit` 1) | Cross-term dependence of cdscb. | default | none |
| `pcdscd` | `pcdscd` | `f64 = 0.0` | (F/(V m^2)) m^2 (µm with `binunit` 1) | Cross-term dependence of cdscd. | default | none |
| `ppclm` | `ppclm` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of pclm. | default | `instance_binned(pclm, lpclm, wpclm, ppclm, l, w, lint, ll, lln, lw, lwn, lwl, wint, wl, wln, ww, wwn, wwl, binunit) > 0.0` |
| `ppdiblc1` | `ppdiblc1` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of pdiblc1. | default | none |
| `ppdiblc2` | `ppdiblc2` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of pdiblc2. | default | none |
| `ppdiblcb` | `ppdiblcb` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of pdiblcb. | default | none |
| `pdrout` | `pdrout` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of drout. | default | `instance_binned(drout, ldrout, wdrout, pdrout, l, w, lint, ll, lln, lw, lwn, lwl, wint, wl, wln, ww, wwn, wwl, binunit) >= 0.0` |
| `ppvag` | `ppvag` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of pvag. | default | none |
| `pdelta` | `pdelta` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of delta. | default | `instance_binned(delta, ldelta, wdelta, pdelta, l, w, lint, ll, lln, lw, lwn, lwl, wint, wl, wln, ww, wwn, wwl, binunit) >= 0.0` |
| `paii` | `paii` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of aii. | default | none |
| `pbii` | `pbii` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of bii. | default | none |
| `pcii` | `pcii` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of cii. | default | none |
| `pdii` | `pdii` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of dii. | default | none |
| `palpha0` | `palpha0` | `f64 = 0.0` | (m/V) m^2 (µm with `binunit` 1) | Cross-term dependence of alpha0. | default | none |
| `palpha1` | `palpha1` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of alpha1. | default | none |
| `pbeta0` | `pbeta0` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of beta0. | default | none |
| `pagidl` | `pagidl` | `f64 = 0.0` | (1/Ω) m^2 (µm with `binunit` 1) | Cross-term dependence of agidl. | default | none |
| `pbgidl` | `pbgidl` | `f64 = 0.0` | (V/m) m^2 (µm with `binunit` 1) | Cross-term dependence of bgidl. | default | none |
| `pngidl` | `pngidl` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of ngidl. | default | none |
| `pntun` | `pntun` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of ntun. | default | none |
| `pndiode` | `pndiode` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of ndiode. | default | none |
| `pisbjt` | `pisbjt` | `f64 = 0.0` | (A/m^2) m^2 (µm with `binunit` 1) | Cross-term dependence of isbjt. | default | none |
| `pisdif` | `pisdif` | `f64 = 0.0` | (A/m^2) m^2 (µm with `binunit` 1) | Cross-term dependence of isdif. | default | none |
| `pisrec` | `pisrec` | `f64 = 0.0` | (A/m^2) m^2 (µm with `binunit` 1) | Cross-term dependence of isrec. | default | none |
| `pistun` | `pistun` | `f64 = 0.0` | (A/m^2) m^2 (µm with `binunit` 1) | Cross-term dependence of istun. | default | none |
| `pedl` | `pedl` | `f64 = 0.0` | m m^2 (µm with `binunit` 1) | Cross-term dependence of edl. | default | none |
| `pkbjt1` | `pkbjt1` | `f64 = 0.0` | (m/V) m^2 (µm with `binunit` 1) | Cross-term dependence of kbjt1. | default | none |
| `pvsdfb` | `pvsdfb` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of vsdfb. | default | none |
| `pvsdth` | `pvsdth` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of vsdth. | default | none |
| `ic` | `ic` | `[Option<f64>; 5] = [None, None, None, None, None]` | V | Initial voltages, in ngspice's order: the D-S, G-S, B-S, E-S, P-S node differences. Each given element holds its branch in the operating point of a transient (section 16 H7); one left out holds nothing. In ngspice a card of k values gives the first k elements. | option, element by element | none |
| `body` | — | `SoiBody = SoiBody::Floating` | — | How the body is reached, bound by the variant module: `Floating` (four terminals, `bodyMod` 0), `Contact` (the contact `p`; `bodyMod` 2 with `rbody` and `rbsh` zero, else 1), `Node` (`p` and `b` both terminals, `bodyMod` 1). A param of the private `...Device` module only. | structural | none |
| `thermal_port` | — | `bool = false` | — | Whether `t` is a terminal (the `...SelfHeating` variants) or the module's own temperature node, bound by the variant module. A param of the private `...Device` module only. | structural | none |

### The terminal lists of `Bsim3SoiDd`

Each list of terminals ngspice accepts is a module (design 3.1 rule 4). Every module below has the params of the table above, row for row, except the structural rows (`body`, `body_port`, `substrate_port`, `thermal_port`), which it binds; it places the private device module with the terminals it lacks as its own internal nodes. `t` is of the nature `Thermal`; the others are `Electrical`.

| Module | Terminals | ngspice's node list |
| --- | --- | --- |
| `Bsim3SoiDd` | `d, g, s, e` | four nodes `d g s e`: the body floats (`Floating`), `t` is the module's own temperature node |
| `Bsim3SoiDdBodyContact` | `d, g, s, e, p` | five nodes `d g s e p`: the fifth is the body itself with `rbody` and `rbsh` zero, else the contact `p` with the body behind the body resistance (`Contact`) |
| `Bsim3SoiDdBodyNode` | `d, g, s, e, p, b` | six nodes `d g s e p b`: ngspice never connects the sixth node, so `b` takes no contribution (`Node`) |
| `Bsim3SoiDdSelfHeating` | `d, g, s, e, t` | four nodes `d g s e`: ngspice keeps the temperature node inside and connects no outside node to it, so `t` matches ngspice when nothing else is connected to it |
| `Bsim3SoiDdBodyContactSelfHeating` | `d, g, s, e, p, t` | five nodes `d g s e p`; `t` as in the four-node list |
| `Bsim3SoiDdBodyNodeSelfHeating` | `d, g, s, e, p, b, t` | six nodes `d g s e p b`; `t` as in the four-node list |

## `Bsim4Soi(d, g, s, e)`

ngspice: element `M`, `.model ... nmos|pmos level=10` or `58` (`bsimsoi/`). BSIMSOI 4.4: the partially, dynamically and fully depleted operation by `soimod` (0, 1, 2; 3 chooses one of them from `vbs0pd`, `vbs0fd`), the gate and body resistance networks (`rgatemod`, `rbodymod`), the gate tunnelling currents (`igbmod`, `igcmod`), self-heating, stress (`sa`, `sb`, `sd`) and noise. The equations are written once in the private module `Bsim4SoiDevice(d, g, s, e, p, b, t)`; the six terminal lists are the public modules below.

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `polarity` | `nmos`, `pmos` | `MosfetPolarity = MosfetPolarity::Nmos` | — | The type keyword of the model card: `nmos`, `pmos`. | default (ngspice has no default: the card names one) | none |
| `l` | `l` | `f64 = 5e-06` | m | Length. | default | none |
| `w` | `w` | `f64 = 5e-06` | m | Width. | default | none |
| `m` | `m` | `Option<f64>` | — | Parallel Multiplier. | option | none |
| `nf` | `nf` | `f64 = 1.0` | — | Number of fingers. | default | `nf >= 1.0` |
| `sa` | `sa` | `f64 = 0.0` | m | Distance between OD edge to poly of one side. | default | none |
| `sb` | `sb` | `f64 = 0.0` | m | Distance between OD edge to poly of the other side. | default | none |
| `sd` | `sd` | `f64 = 0.0` | m | Distance between neighbour fingers. | default | none |
| `ad` | `ad` | `f64 = 0.0` | m^2 | Drain area. | default | none |
| `as_` | `as` | `f64 = 0.0` | m^2 | Source area. | default | none |
| `pd` | `pd` | `f64 = 0.0` | m | Drain perimeter. | default | none |
| `ps` | `ps` | `f64 = 0.0` | m | Source perimeter. | default | none |
| `nrd` | `nrd` | `f64 = 1.0` | — | Number of squares in drain. | default | none |
| `nrs` | `nrs` | `f64 = 1.0` | — | Number of squares in source. | default | none |
| `off` | `off` | `bool = false` | — | Device is initially off. | flag; the first iteration starts every voltage at 0 instead of the guess vgs = type vth0 + 0.1 (`b4soild.c` 581-631) | none |
| `bjtoff` | `bjtoff` | `i32 = 0` | — | BJT on/off flag. | default | none |
| `debug` | `debug` | `i32 = 0` | — | DEBUG on/off flag. | default | none |
| `rth0` | `rth0` | `Option<f64>` | K m/W | Instance Thermal Resistance. | option | none |
| `cth0` | `cth0` | `Option<f64>` | J/K | Instance Thermal Capacitance. | option | none |
| `nrb` | `nrb` | `f64 = 1.0` | — | Number of squares in body. | default | none |
| `frbody` | `frbody` | `Option<f64>` | — | Layout dependent body-resistance coefficient. | option | none |
| `rbdb` | `rbdb` | `Option<f64>` | Ω | Body resistance. | option | none |
| `rbsb` | `rbsb` | `Option<f64>` | Ω | Body resistance. | option | none |
| `delvto` | `delvto` | `f64 = 0.0` | V | Zero bias threshold voltage variation. | default | none |
| `soimod` | `soimod` | `i32 = 0` | — | Instance model selector for PD/FD operation. | default (the instance value overrides the model's when it is in range, one param: design 3.2 rule 3; out of range ngspice keeps the model's value for an instance value, `b4soiset.c` 2243-2249, and sets 0 for a model value, 155-160, with the warning "has been set to its default value: 0": the module sets 0) | none |
| `nbc` | `nbc` | `f64 = 0.0` | — | Number of body contact isolation edge. | default | none |
| `nseg` | `nseg` | `f64 = 1.0` | — | Number segments for width partitioning. | default | none |
| `pdbcp` | `pdbcp` | `f64 = 0.0` | m | Perimeter length for bc parasitics at drain side. | default | none |
| `psbcp` | `psbcp` | `f64 = 0.0` | m | Perimeter length for bc parasitics at source side. | default | none |
| `agbcp` | `agbcp` | `f64 = 0.0` | m^2 | Gate to body overlap area for bc parasitics. | default | none |
| `agbcp2` | `agbcp2` | `f64 = 0.0` | m^2 | Parasitic Gate to body overlap area for bc parasitics. | default | none |
| `agbcpd` | `agbcpd` | `Option<f64>` | m^2 | Gate to body overlap area for bc parasitics in DC. | computed | none |
| `aebcp` | `aebcp` | `f64 = 0.0` | m^2 | Substrate to body overlap area for bc prasitics. | default | none |
| `vbsusr` | `vbsusr` | `Option<f64>` | V | Vbs specified by user. | option | none |
| `rgatemod` | `rgatemod` | `i32 = 0` | — | Gate resistance model selector. | default (the instance value overrides the model's when it is in range, one param: design 3.2 rule 3; out of range ngspice keeps the model's value for an instance value, `b4soiset.c` 2369-2375, and sets 0 for a model value, 164-170, with the warning "has been set to its default value: 0": the module sets 0) | none |
| `rbodymod` | `rbodymod` | `i32 = 0` | — | Body R model selector. | default (the instance value overrides the model's when it is in range, one param: design 3.2 rule 3; out of range ngspice keeps the model's value for an instance value, `b4soiset.c` 2411-2416, and sets 0 for a model value, 208-213, with the warning "has been set to its default value: 0": the module sets 0) | none |
| `mtrlmod` | `mtrlmod` | `i32 = 0` | — | Parameter for non-silicon substrate or metal gate selector. | default | none |
| `vgstcvmod` | `vgstcvmod` | `i32 = 1` | — | Improved VgsteffCV selector. | default | none |
| `gidlmod` | `gidlmod` | `i32 = 0` | — | Parameter for GIDL selector. | default | none |
| `iiimod` | `iiimod` | `i32 = 0` | — | Parameter for III selector. | default | none |
| `eot` | `eot` | `f64 = 1e-08` | m | Effective SiO2 thickness. | default | none |
| `epsrox` | `epsrox` | `f64 = 3.9` | — | Dielectric constant of the gate oxide relative to vacuum. | default | none |
| `epsrsub` | `epsrsub` | `f64 = 11.7` | — | Dielectric constant of substrate relative to vacuum. | default | none |
| `ni0sub` | `ni0sub` | `f64 = 14500000000.0` | 1/cm^3 | Intrinsic carrier concentration of substrate at Tnom. | default | none |
| `bg0sub` | `bg0sub` | `f64 = 1.16` | eV | Band-gap of substrate at T=0K. | default | none |
| `tbgasub` | `tbgasub` | `f64 = 0.000702` | eV/K | First parameter of band-gap change due to temperature. | default | none |
| `tbgbsub` | `tbgbsub` | `f64 = 1108.0` | K | Second parameter of band-gap change due to temperature. | default | none |
| `phig` | `phig` | `f64 = 4.05` | eV | Work function of gate. | default | none |
| `easub` | `easub` | `f64 = 4.05` | eV | Electron affinity of substrate. | default | none |
| `leffeot` | `leffeot` | `f64 = 1.0` | m | Effective length for extraction of EOT. | default | `leffeot > 0.0` |
| `weffeot` | `weffeot` | `f64 = 10.0` | m | Effective width for extraction of EOT. | default | `weffeot > 0.0` |
| `vddeot` | `vddeot` | `Option<f64>` | V | Voltage for extraction of EOT. | computed | none |
| `tempeot` | `tempeot` | `f64 = 300.15` | °C | Temperature for extraction of EOT. | default | none |
| `ados` | `ados` | `f64 = 1.0` | — | Charge centroid parameter. | default | none |
| `bdos` | `bdos` | `f64 = 1.0` | — | Charge centroid parameter. | default | none |
| `epsrgate` | `epsrgate` | `f64 = 11.7` | — | Dielectric constant of gate relative to vacuum. | default | `epsrgate >= 0.0` |
| `capmod` | `capmod` | `i32 = 2` | — | Capacitance model selector. | default | none |
| `mobmod` | `mobmod` | `i32 = 1` | — | Mobility model selector. | default | none |
| `paramchk` | `paramchk` | `i32 = 0` | — | Model parameter checking selector. | default | none |
| `binunit` | `binunit` | `i32 = 1` | — | Bin unit selector. | default | none |
| `tox` | `tox` | `f64 = 1e-08` | m | Gate oxide thickness in meters. | default | `tox > 0.0` |
| `toxp` | `toxp` | `Option<f64>` | m | Physical gate oxide thickness. | computed | none |
| `toxm` | `toxm` | `Option<f64>` | m | Gate oxide thickness used in extraction. | computed | `toxm.is_none() \|\| toxm.unwrap_or(1.0) > 0.0` |
| `dtoxcv` | `dtoxcv` | `f64 = 0.0` | m | Delta oxide thickness in meters in CapMod3. | default | none |
| `cdsc` | `cdsc` | `f64 = 0.00024` | F/m^2 | Drain/Source and channel coupling capacitance. | default | none |
| `cdscb` | `cdscb` | `f64 = 0.0` | F/(V m^2) | Body-bias dependence of cdsc. | default | none |
| `cdscd` | `cdscd` | `f64 = 0.0` | F/(V m^2) | Drain-bias dependence of cdsc. | default | none |
| `cit` | `cit` | `f64 = 0.0` | F/m^2 | Interface state capacitance. | default | none |
| `nfactor` | `nfactor` | `f64 = 1.0` | — | Subthreshold swing Coefficient. | default | none |
| `vsat` | `vsat` | `f64 = 80000.0` | m/s | Saturation velocity at tnom. | default | none |
| `at` | `at` | `f64 = 33000.0` | m/s | Temperature coefficient of vsat. | default | none |
| `a0` | `a0` | `f64 = 1.0` | — | Non-uniform depletion width effect coefficient. | default | none |
| `ags` | `ags` | `f64 = 0.0` | 1/V | Gate bias coefficient of Abulk. | default | none |
| `a1` | `a1` | `f64 = 0.0` | 1/V | Non-saturation effect coefficient. | default | none |
| `a2` | `a2` | `f64 = 1.0` | — | Non-saturation effect coefficient. | default | none |
| `keta` | `keta` | `f64 = -0.6` | 1/V | Body-bias coefficient of non-uniform depletion width effect. | default | none |
| `nsub` | `nsub` | `f64 = 6e16` | 1/cm^3 | Substrate doping concentration with polarity. | default | none |
| `nch` | `nch` | `Option<f64>` | 1/cm^3 | Channel doping concentration. | option | none |
| `ngate` | `ngate` | `f64 = 0.0` | 1/cm^3 | Poly-gate doping concentration. | default | none |
| `nsd` | `nsd` | `f64 = 1e20` | 1/cm^3 | S/D doping concentration. | default | none |
| `gamma1` | `gamma1` | `Option<f64>` | V^0.5 | Vth body coefficient. | option | none |
| `gamma2` | `gamma2` | `Option<f64>` | V^0.5 | Vth body coefficient. | option | none |
| `vbx` | `vbx` | `Option<f64>` | V | Vth transition body Voltage. | option | none |
| `vbm` | `vbm` | `Option<f64>` | V | Maximum body voltage. | option | none |
| `xt` | `xt` | `Option<f64>` | m | Doping depth. | option | none |
| `k1` | `k1` | `Option<f64>` | V^0.5 | Bulk effect coefficient 1. | option | none |
| `kt1` | `kt1` | `f64 = -0.11` | V | Temperature coefficient of Vth. | default | none |
| `kt1l` | `kt1l` | `f64 = 0.0` | V m | Temperature coefficient of Vth. | default | none |
| `kt2` | `kt2` | `f64 = 0.022` | — | Body-coefficient of kt1. | default | none |
| `k2` | `k2` | `Option<f64>` | — | Bulk effect coefficient 2. | option | none |
| `k3` | `k3` | `f64 = 0.0` | — | Narrow width effect coefficient. | default | none |
| `k3b` | `k3b` | `f64 = 0.0` | 1/V | Body effect coefficient of k3. | default | none |
| `w0` | `w0` | `f64 = 2.5e-06` | m | Narrow width effect parameter. | default | none |
| `lpe0` | `lpe0` | `Option<f64>` | m | Lateral non-uniform doping effect. | option | none |
| `lpeb` | `lpeb` | `f64 = 0.0` | m | Lateral non-uniform doping effect for body bias. | default | none |
| `dvt0` | `dvt0` | `f64 = 2.2` | — | Short channel effect coeff. 0. | default | none |
| `dvt1` | `dvt1` | `f64 = 0.53` | — | Short channel effect coeff. 1. | default | none |
| `dvt2` | `dvt2` | `f64 = -0.032` | 1/V | Short channel effect coeff. 2. | default | none |
| `dvt0w` | `dvt0w` | `f64 = 0.0` | 1/m | Narrow Width coeff. 0. | default | none |
| `dvt1w` | `dvt1w` | `f64 = 5300000.0` | 1/m | Narrow Width effect coeff. 1. | default | none |
| `dvt2w` | `dvt2w` | `f64 = -0.032` | 1/V | Narrow Width effect coeff. 2. | default | none |
| `drout` | `drout` | `f64 = 0.56` | — | DIBL coefficient of output resistance. | default | none |
| `dsub` | `dsub` | `Option<f64>` | — | DIBL coefficient in the subthreshold region. | computed | none |
| `vth0` | `vth0` | `Option<f64>` | V | Threshold voltage. | option | none |
| `vfb` | `vfb` | `Option<f64>` | V | Flat Band Voltage. | option | none |
| `ua` | `ua` | `f64 = 2.25e-09` | m/V | Linear gate dependence of mobility. | default | none |
| `ua1` | `ua1` | `f64 = 4.31e-09` | m/(V K) | Temperature coefficient of ua. | default | none |
| `ub` | `ub` | `f64 = 5.87e-19` | (m/V)^2 | Quadratic gate dependence of mobility. | default | none |
| `ub1` | `ub1` | `f64 = -7.61e-18` | (m/V)^2/K | Temperature coefficient of ub. | default | none |
| `uc` | `uc` | `Option<f64>` | 1/V | Body-bias dependence of mobility. | computed | none |
| `uc1` | `uc1` | `Option<f64>` | 1/(V K) | Temperature coefficient of uc. | computed | none |
| `u0` | `u0` | `Option<f64>` | m^2/(V s) | Low-field mobility at Tnom. | computed | none |
| `eu` | `eu` | `Option<f64>` | — | Mobility exponent. | computed | none |
| `ute` | `ute` | `f64 = -1.5` | — | Temperature coefficient of mobility. | default | none |
| `ucs` | `ucs` | `Option<f64>` | — | Mobility exponent. | computed | none |
| `ucste` | `ucste` | `f64 = -0.004775` | 1/K | Temperature coefficient of UCS. | default | none |
| `ud` | `ud` | `f64 = 0.0` | — | Coulomb scattering factor of mobility. | default | none |
| `ud1` | `ud1` | `f64 = 0.0` | — | Temperature coefficient of ud. | default | none |
| `voff` | `voff` | `f64 = -0.08` | V | Threshold voltage offset. | default | none |
| `tnom` | `tnom` | `f64 = 27.0` | °C | Parameter measurement temperature. | computed (ngspice: the run's nominal temperature, design 3.4 rule 6) | none |
| `cgso` | `cgso` | `Option<f64>` | F/m | Gate-source overlap capacitance per width. | option | none |
| `cgdo` | `cgdo` | `Option<f64>` | F/m | Gate-drain overlap capacitance per width. | option | none |
| `xpart` | `xpart` | `f64 = 0.0` | — | Channel charge partitioning. | default | none |
| `delta` | `delta` | `f64 = 0.01` | V | Effective Vds parameter. | default | none |
| `rsh` | `rsh` | `f64 = 0.0` | Ω/□ | Source-drain sheet resistance. | default | none |
| `rdsw` | `rdsw` | `f64 = 100.0` | Ω μm | Source-drain resistance per width. | default | none |
| `rsw` | `rsw` | `f64 = 50.0` | Ω μm | Source resistance per width. | default | none |
| `rdw` | `rdw` | `f64 = 50.0` | Ω μm | Drain resistance per width. | default | none |
| `rswmin` | `rswmin` | `f64 = 0.0` | Ω μm | Source resistance per width at high Vg. | default | none |
| `rdwmin` | `rdwmin` | `f64 = 0.0` | Ω μm | Drain resistance per width at hight Vg. | default | none |
| `prwg` | `prwg` | `f64 = 0.0` | 1/V | Gate-bias effect on parasitic resistance. | default | none |
| `prwb` | `prwb` | `f64 = 0.0` | 1/V^0.5 | Body-effect on parasitic resistance. | default | none |
| `prt` | `prt` | `f64 = 0.0` | Ω μm | Temperature coefficient of parasitic resistance. | default | none |
| `eta0` | `eta0` | `f64 = 0.08` | — | Subthreshold region DIBL coefficient. | default | none |
| `etab` | `etab` | `f64 = -0.07` | 1/V | Subthreshold region DIBL coefficient. | default | none |
| `pclm` | `pclm` | `f64 = 1.3` | — | Channel length modulation Coefficient. | default | none |
| `pdiblc1` | `pdiblc1` | `f64 = 0.39` | — | Drain-induced barrier lowering coefficient. | default | none |
| `pdiblc2` | `pdiblc2` | `f64 = 0.0086` | — | Drain-induced barrier lowering coefficient. | default | none |
| `pdiblcb` | `pdiblcb` | `f64 = 0.0` | 1/V | Body-effect on drain-induced barrier lowering. | default | none |
| `pvag` | `pvag` | `f64 = 0.0` | — | Gate dependence of output resistance parameter. | default | none |
| `shmod` | `shmod` | `i32 = 0` | — | Self heating mode selector. | default | none |
| `tbox` | `tbox` | `f64 = 3e-07` | m | Back gate oxide thickness in meters. | default | `tbox > 0.0` |
| `tsi` | `tsi` | `f64 = 1e-07` | m | Silicon-on-insulator thickness in meters. | default | none |
| `etsi` | `etsi` | `f64 = 1e-07` | m | Effective Silicon-on-insulator thickness in meters. | default | none |
| `xj` | `xj` | `Option<f64>` | m | Junction Depth. | computed | none |
| `cfrcoeff` | `cfrcoeff` | `f64 = 1.0` | — | Fringe Cap parameter. | default | none |
| `egidl` | `egidl` | `Option<f64>` | V | GIDL first parameter. | option | none |
| `agidl` | `agidl` | `f64 = 0.0` | 1/Ω | GIDL second parameter. | default | none |
| `bgidl` | `bgidl` | `f64 = 2300000000.0` | V/m | GIDL third parameter. | default | none |
| `cgidl` | `cgidl` | `f64 = 0.5` | V^3 | GIDL vb parameter. | default | none |
| `rgidl` | `rgidl` | `f64 = 1.0` | 1/V | GIDL vg parameter. | default | none |
| `kgidl` | `kgidl` | `f64 = 0.0` | V | GIDL vb parameter. | default | none |
| `fgidl` | `fgidl` | `f64 = 0.0` | V | GIDL vb parameter. | default | none |
| `egisl` | `egisl` | `Option<f64>` | V | GISL first parameter. | computed | none |
| `agisl` | `agisl` | `Option<f64>` | 1/Ω | GISL second parameter. | computed | none |
| `bgisl` | `bgisl` | `Option<f64>` | V/m | GISL third parameter. | computed | none |
| `cgisl` | `cgisl` | `Option<f64>` | V^3 | GISL vb parameter. | computed | none |
| `rgisl` | `rgisl` | `Option<f64>` | 1/V | GISL vg parameter. | computed | none |
| `kgisl` | `kgisl` | `Option<f64>` | V | GISL vb parameter. | computed | none |
| `fgisl` | `fgisl` | `Option<f64>` | V | GISL vb parameter. | computed | none |
| `ndiode` | `ndiode` | `f64 = 1.0` | — | Diode non-ideality factor. | default | none |
| `ndioded` | `ndioded` | `Option<f64>` | — | Diode non-ideality factor. | computed | none |
| `xbjt` | `xbjt` | `f64 = 1.0` | — | Temperature coefficient for Isbjt. | default | none |
| `xdif` | `xdif` | `Option<f64>` | — | Temperature coefficient for Isdif. | computed | none |
| `xrec` | `xrec` | `f64 = 1.0` | — | Temperature coefficient for Isrec. | default | none |
| `xtun` | `xtun` | `f64 = 0.0` | — | Temperature coefficient for Istun. | default | none |
| `xdifd` | `xdifd` | `Option<f64>` | — | Temperature coefficient for Iddif. | computed | none |
| `xrecd` | `xrecd` | `Option<f64>` | — | Temperature coefficient for Idrec. | computed | none |
| `xtund` | `xtund` | `Option<f64>` | — | Temperature coefficient for Idtun. | computed | none |
| `pbswg` | `pbswg` | `f64 = 0.7` | V | Source(gate side) sidewall junction capacitance built in potential. | default | none |
| `pbswgd` | `pbswgd` | `Option<f64>` | V | Drain(gate side) sidewall junction capacitance built in potential. | computed | none |
| `mjswg` | `mjswg` | `f64 = 0.5` | — | Source (gate side) sidewall junction capacitance grading coefficient. | default | none |
| `mjswgd` | `mjswgd` | `Option<f64>` | — | Drain (gate side) sidewall junction capacitance grading coefficient. | computed | none |
| `cjswg` | `cjswg` | `f64 = 1e-10` | F/m | Source(gate side) sidewall junction capacitance per unit width. | default | none |
| `cjswgd` | `cjswgd` | `Option<f64>` | F/m | Drain (gate side) sidewall junction capacitance per unit width. | computed | none |
| `lint` | `lint` | `f64 = 0.0` | m | Length reduction parameter. | default | none |
| `ll` | `ll` | `f64 = 0.0` | m^lln | Length reduction parameter. | default | none |
| `llc` | `llc` | `f64 = 0.0` | m^lln | Length reduction parameter. | default | none |
| `lln` | `lln` | `f64 = 1.0` | — | Length reduction parameter. | default | none |
| `lw` | `lw` | `f64 = 0.0` | m^lwn | Length reduction parameter. | default | none |
| `lwc` | `lwc` | `f64 = 0.0` | m^lwn | Length reduction parameter. | default | none |
| `lwn` | `lwn` | `f64 = 1.0` | — | Length reduction parameter. | default | none |
| `lwl` | `lwl` | `f64 = 0.0` | m^(lwn+lln) | Length reduction parameter. | default | none |
| `lwlc` | `lwlc` | `f64 = 0.0` | m^(lwn+lln) | Length reduction parameter. | default | none |
| `wr` | `wr` | `f64 = 1.0` | — | Width dependence of rds. | default | none |
| `wint` | `wint` | `f64 = 0.0` | m | Width reduction parameter. | default | none |
| `dwg` | `dwg` | `f64 = 0.0` | m/V | Width reduction parameter. | default | none |
| `dwb` | `dwb` | `f64 = 0.0` | m/V^0.5 | Width reduction parameter. | default | none |
| `wl` | `wl` | `f64 = 0.0` | m^wln | Width reduction parameter. | default | none |
| `wlc` | `wlc` | `f64 = 0.0` | m^wln | Width reduction parameter. | default | none |
| `wln` | `wln` | `f64 = 1.0` | — | Width reduction parameter. | default | none |
| `ww` | `ww` | `f64 = 0.0` | m^wwn | Width reduction parameter. | default | none |
| `wwc` | `wwc` | `f64 = 0.0` | m^wwn | Width reduction parameter. | default | none |
| `wwn` | `wwn` | `f64 = 1.0` | — | Width reduction parameter. | default | none |
| `wwl` | `wwl` | `f64 = 0.0` | m^(wwn+wln) | Width reduction parameter. | default | none |
| `wwlc` | `wwlc` | `f64 = 0.0` | m^(wwn+wln) | Width reduction parameter. | default | none |
| `b0` | `b0` | `f64 = 0.0` | m | Abulk narrow width parameter. | default | none |
| `b1` | `b1` | `f64 = 0.0` | m | Abulk narrow width parameter. | default | none |
| `cgsl` | `cgsl` | `f64 = 0.0` | F/m | New C-V model parameter. | default | none |
| `cgdl` | `cgdl` | `f64 = 0.0` | F/m | New C-V model parameter. | default | none |
| `ckappa` | `ckappa` | `f64 = 0.6` | V | New C-V model parameter. | default | none |
| `cf` | `cf` | `Option<f64>` | F/m | Fringe capacitance parameter. | computed | none |
| `clc` | `clc` | `f64 = 1e-08` | m | Vdsat parameter for C-V model. | default | none |
| `cle` | `cle` | `f64 = 0.0` | — | Vdsat parameter for C-V model. | default | none |
| `dwc` | `dwc` | `Option<f64>` | m | Delta W for C-V model. | computed | none |
| `dlc` | `dlc` | `Option<f64>` | m | Delta L for C-V model. | option | none |
| `alpha0` | `alpha0` | `f64 = 0.0` | m/V | Substrate current model parameter. | default | none |
| `noia` | `noia` | `Option<f64>` | — | Flicker noise parameter. | option | none |
| `noib` | `noib` | `Option<f64>` | — | Flicker noise parameter. | option | none |
| `noic` | `noic` | `f64 = 8750000000.0` | — | Flicker noise parameter. | default | none |
| `fnoimod` | `fnoimod` | `i32 = 1` | — | Flicker noise model selector. | default | none |
| `tnoimod` | `tnoimod` | `i32 = 0` | — | Thermal noise model selector. | default | none |
| `tnoia` | `tnoia` | `f64 = 1.5` | — | Thermal noise parameter. | default | none |
| `tnoib` | `tnoib` | `f64 = 3.5` | — | Thermal noise parameter. | default | none |
| `rnoia` | `rnoia` | `f64 = 0.577` | — | Thermal noise coefficient. | default | none |
| `rnoib` | `rnoib` | `f64 = 0.37` | — | Thermal noise coefficient. | default | none |
| `ntnoi` | `ntnoi` | `f64 = 1.0` | — | Thermal noise parameter. | default | none |
| `saref` | `saref` | `f64 = 1e-06` | m | Reference distance between OD edge to poly of one side. | default | none |
| `sbref` | `sbref` | `f64 = 1e-06` | m | Reference distance between OD edge to poly of the other side. | default | none |
| `wlod` | `wlod` | `f64 = 0.0` | m | Width parameter for stress effect. | default | none |
| `ku0` | `ku0` | `f64 = 0.0` | m | Mobility degradation/enhancement coefficient for LOD. | default | none |
| `kvsat` | `kvsat` | `f64 = 0.0` | m | Saturation velocity degradation/enhancement parameter for LOD. | default | none |
| `kvth0` | `kvth0` | `f64 = 0.0` | V m | Threshold degradation/enhancement parameter for LOD. | default | none |
| `tku0` | `tku0` | `f64 = 0.0` | — | Temperature coefficient of KU0. | default | none |
| `llodku0` | `llodku0` | `f64 = 0.0` | — | Length parameter for u0 LOD effect. | default | none |
| `wlodku0` | `wlodku0` | `f64 = 0.0` | — | Width parameter for u0 LOD effect. | default | none |
| `llodvth` | `llodvth` | `f64 = 0.0` | — | Length parameter for vth LOD effect. | default | none |
| `wlodvth` | `wlodvth` | `f64 = 0.0` | — | Width parameter for vth LOD effect. | default | none |
| `lku0` | `lku0` | `f64 = 0.0` | m m (µm with `binunit` 1) | Length dependence of ku0. | default | none |
| `wku0` | `wku0` | `f64 = 0.0` | m m (µm with `binunit` 1) | Width dependence of ku0. | default | none |
| `pku0` | `pku0` | `f64 = 0.0` | m m^2 (µm with `binunit` 1) | Cross-term dependence of ku0. | default | none |
| `lkvth0` | `lkvth0` | `f64 = 0.0` | (V m) m (µm with `binunit` 1) | Length dependence of kvth0. | default | none |
| `wkvth0` | `wkvth0` | `f64 = 0.0` | (V m) m (µm with `binunit` 1) | Width dependence of kvth0. | default | none |
| `pkvth0` | `pkvth0` | `f64 = 0.0` | (V m) m^2 (µm with `binunit` 1) | Cross-term dependence of kvth0. | default | none |
| `stk2` | `stk2` | `f64 = 0.0` | m | K2 shift factor related to stress effect on vth. | default | none |
| `lodk2` | `lodk2` | `f64 = 1.0` | — | K2 shift modification factor for stress effect. | default | none |
| `steta0` | `steta0` | `f64 = 0.0` | m | Eta0 shift factor related to stress effect on vth. | default | none |
| `lodeta0` | `lodeta0` | `f64 = 1.0` | — | Eta0 shift modification factor for stress effect. | default | none |
| `gbmin` | `gbmin` | `f64 = 1e-12` | S | Minimum body conductance. | default | none |
| `bf` | `bf` | `f64 = 2.0` | — | Flicker noise length dependence exponent. | default | none |
| `w0flk` | `w0flk` | `f64 = 1e-05` | m | Flicker noise width dependence. | default | none |
| `dvtp0` | `dvtp0` | `f64 = 0.0` | m | First parameter for Vth shift due to pocket. | default | none |
| `ldvtp0` | `ldvtp0` | `f64 = 0.0` | m m (µm with `binunit` 1) | Length dependence of dvtp0. | default | none |
| `wdvtp0` | `wdvtp0` | `f64 = 0.0` | m m (µm with `binunit` 1) | Width dependence of dvtp0. | default | none |
| `pdvtp0` | `pdvtp0` | `f64 = 0.0` | m m^2 (µm with `binunit` 1) | Cross-term dependence of dvtp0. | default | none |
| `dvtp1` | `dvtp1` | `f64 = 0.0` | 1/V | Second parameter for Vth shift due to pocket. | default | none |
| `ldvtp1` | `ldvtp1` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of dvtp1. | default | none |
| `wdvtp1` | `wdvtp1` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of dvtp1. | default | none |
| `pdvtp1` | `pdvtp1` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of dvtp1. | default | none |
| `dvtp2` | `dvtp2` | `f64 = 0.0` | m^dvtp3 | Third parameter for Vth shift due to pocket. | default | none |
| `ldvtp2` | `ldvtp2` | `f64 = 0.0` | m^dvtp3 m (µm with `binunit` 1) | Length dependence of dvtp2. | default | none |
| `wdvtp2` | `wdvtp2` | `f64 = 0.0` | m^dvtp3 m (µm with `binunit` 1) | Width dependence of dvtp2. | default | none |
| `pdvtp2` | `pdvtp2` | `f64 = 0.0` | m^dvtp3 m^2 (µm with `binunit` 1) | Cross-term dependence of dvtp2. | default | none |
| `dvtp3` | `dvtp3` | `f64 = 0.0` | — | Third parameter for Vth shift due to pocket. | default | none |
| `ldvtp3` | `ldvtp3` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of dvtp3. | default | none |
| `wdvtp3` | `wdvtp3` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of dvtp3. | default | none |
| `pdvtp3` | `pdvtp3` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of dvtp3. | default | none |
| `dvtp4` | `dvtp4` | `f64 = 0.0` | 1/V | Forth parameter for Vth shift due to pocket. | default | none |
| `ldvtp4` | `ldvtp4` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of dvtp4. | default | none |
| `wdvtp4` | `wdvtp4` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of dvtp4. | default | none |
| `pdvtp4` | `pdvtp4` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of dvtp4. | default | none |
| `minv` | `minv` | `f64 = 0.0` | — | For moderate invversion in Vgsteff. | default | none |
| `lminv` | `lminv` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of minv. | default | none |
| `wminv` | `wminv` | `f64 = 0.0` | m | Width dependence of minv. | default | none |
| `pminv` | `pminv` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of minv. | default | none |
| `pdits` | `pdits` | `f64 = 1e-20` | 1/V | Coefficient for drain-induced Vth shifts. | default | none |
| `pditsl` | `pditsl` | `f64 = 0.0` | 1/m | Length dependence of drain-induced Vth shifts. | default | `pditsl >= 0.0` |
| `pditsd` | `pditsd` | `f64 = 0.0` | 1/V | Vds dependence of drain-induced Vth shifts. | default | none |
| `fprout` | `fprout` | `f64 = 0.0` | V/m^0.5 | Rout degradation coefficient for pocket devices. | default | none |
| `lfprout` | `lfprout` | `f64 = 0.0` | (V/m^0.5) m (µm with `binunit` 1) | Length dependence of pdiblcb. | default | none |
| `lpdits` | `lpdits` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of pdits. | default | none |
| `lpditsd` | `lpditsd` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of pditsd. | default | none |
| `wfprout` | `wfprout` | `f64 = 0.0` | (V/m^0.5) m (µm with `binunit` 1) | Width dependence of pdiblcb. | default | none |
| `wpdits` | `wpdits` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of pdits. | default | none |
| `wpditsd` | `wpditsd` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of pditsd. | default | none |
| `pfprout` | `pfprout` | `f64 = 0.0` | (V/m^0.5) m^2 (µm with `binunit` 1) | Cross-term dependence of pdiblcb. | default | none |
| `ppdits` | `ppdits` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of pdits. | default | none |
| `ppditsd` | `ppditsd` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of pditsd. | default | none |
| `em` | `em` | `f64 = 41000000.0` | V/m | Flicker noise parameter. | default | none |
| `ef` | `ef` | `f64 = 1.0` | — | Flicker noise frequency exponent. | default | none |
| `af` | `af` | `f64 = 1.0` | — | Flicker noise exponent. | default | none |
| `kf` | `kf` | `f64 = 0.0` | — | Flicker noise coefficient. | default | none |
| `noif` | `noif` | `f64 = 1.0` | — | Floating body excess noise ideality factor. | default | none |
| `k1w1` | `k1w1` | `f64 = 0.0` | m | First Body effect width dependent parameter. | default | none |
| `k1w2` | `k1w2` | `f64 = 0.0` | m | Second Boby effect width dependent parameter. | default | none |
| `ketas` | `ketas` | `f64 = 0.0` | V | Surface potential adjustment for bulk charge effect. | default | none |
| `dwbc` | `dwbc` | `f64 = 0.0` | m | Width offset for body contact isolation edge. | default | none |
| `beta0` | `beta0` | `f64 = 0.0` | V | First Vds dependent parameter of impact ionizition current. | default | none |
| `beta1` | `beta1` | `f64 = 0.0` | — | Second Vds dependent parameter of impact ionizition current. | default | none |
| `beta2` | `beta2` | `f64 = 0.1` | V | Third Vds dependent parameter of impact ionizition current. | default | none |
| `vdsatii0` | `vdsatii0` | `f64 = 0.9` | V | Nominal drain saturation voltage at threshold for impact ionizition current. | default | none |
| `tii` | `tii` | `f64 = 0.0` | — | Temperature dependent parameter for impact ionizition. | default | none |
| `lii` | `lii` | `f64 = 0.0` | — | Channel length dependent parameter at threshold for impact ionizition current. | default | none |
| `sii0` | `sii0` | `f64 = 0.5` | 1/V | First Vgs dependent parameter for impact ionizition current. | default | none |
| `sii1` | `sii1` | `f64 = 0.1` | 1/V | Second Vgs dependent parameter for impact ionizition current. | default | none |
| `sii2` | `sii2` | `f64 = 0.0` | — | Third Vgs dependent parameter for impact ionizition current. | default | none |
| `siid` | `siid` | `f64 = 0.0` | 1/V | Vds dependent parameter of drain saturation voltage for impact ionizition current. | default | none |
| `fbjtii` | `fbjtii` | `f64 = 0.0` | — | Fraction of bipolar current affecting the impact ionization. | default | none |
| `ebjtii` | `ebjtii` | `f64 = 0.0` | 1/V | Impact ionization parameter for BJT part. | default | none |
| `cbjtii` | `cbjtii` | `f64 = 0.0` | m^2/V | Length scaling parameter for II BJT part. | default | none |
| `vbci` | `vbci` | `f64 = 0.0` | V | Internal B-C built-in potential. | default | none |
| `abjtii` | `abjtii` | `f64 = 0.0` | — | Exponent factor for avalanche current. | default | none |
| `mbjtii` | `mbjtii` | `f64 = 0.4` | — | Internal B-C grading coefficient. | default | none |
| `tvbci` | `tvbci` | `f64 = 0.0` | — | Temperature coefficient for VBCI. | default | none |
| `esatii` | `esatii` | `f64 = 10000000.0` | V/m | Saturation electric field for impact ionization. | default | none |
| `ntun` | `ntun` | `f64 = 10.0` | — | Reverse tunneling non-ideality factor. | default | none |
| `ntund` | `ntund` | `Option<f64>` | — | Reverse tunneling non-ideality factor. | computed | none |
| `nrecf0` | `nrecf0` | `f64 = 2.0` | — | Recombination non-ideality factor at forward bias. | default | none |
| `nrecf0d` | `nrecf0d` | `Option<f64>` | — | Recombination non-ideality factor at forward bias. | computed | none |
| `nrecr0` | `nrecr0` | `f64 = 10.0` | — | Recombination non-ideality factor at reversed bias. | default | none |
| `nrecr0d` | `nrecr0d` | `Option<f64>` | — | Recombination non-ideality factor at reversed bias. | computed | none |
| `isbjt` | `isbjt` | `f64 = 1e-06` | A/m^2 | BJT injection saturation current. | default | none |
| `idbjt` | `idbjt` | `Option<f64>` | A/m^2 | BJT injection saturation current. | computed | none |
| `isdif` | `isdif` | `f64 = 0.0` | A/m^2 | Body to source/drain injection saturation current. | default | none |
| `iddif` | `iddif` | `Option<f64>` | A/m^2 | Body to source/drain injection saturation current. | computed | none |
| `isrec` | `isrec` | `f64 = 1e-05` | A/m^2 | Recombination in depletion saturation current. | default | none |
| `idrec` | `idrec` | `Option<f64>` | A/m^2 | Recombination in depletion saturation current. | computed | none |
| `istun` | `istun` | `f64 = 0.0` | A/m^2 | Reverse tunneling saturation current. | default | none |
| `idtun` | `idtun` | `Option<f64>` | A/m^2 | Reverse tunneling saturation current. | computed | none |
| `ln` | `ln` | `f64 = 2e-06` | m | Electron/hole diffusion length. | default | none |
| `vrec0` | `vrec0` | `f64 = 0.0` | V | Voltage dependent parameter for recombination current. | default | none |
| `vrec0d` | `vrec0d` | `Option<f64>` | V | Voltage dependent parameter for recombination current. | computed | none |
| `vtun0` | `vtun0` | `f64 = 0.0` | V | Voltage dependent parameter for tunneling current. | default | none |
| `vtun0d` | `vtun0d` | `Option<f64>` | V | Voltage dependent parameter for tunneling current. | computed | none |
| `nbjt` | `nbjt` | `f64 = 1.0` | — | Power coefficient of channel length dependency for bipolar current. | default | none |
| `lbjt0` | `lbjt0` | `f64 = 2e-07` | m | Refferenc channel length for bipolar cuurent. | default | none |
| `ldif0` | `ldif0` | `f64 = 1.0` | — | Channel-length dependency coefficient of diffusion cap. | default | none |
| `vabjt` | `vabjt` | `f64 = 10.0` | V | Early voltage for bipolar current. | default | none |
| `aely` | `aely` | `f64 = 0.0` | V/m | Channel length dependency of early voltage for bipolar cuurent. | default | none |
| `ahli` | `ahli` | `f64 = 0.0` | — | High level injection parameter for bipolar current. | default | none |
| `ahlid` | `ahlid` | `Option<f64>` | — | High level injection parameter for bipolar current. | computed | none |
| `rbody` | `rbody` | `Option<f64>` | Ω/□ | Intrinsic body contact sheet resistance. | option | none |
| `rbsh` | `rbsh` | `Option<f64>` | Ω/□ | Extrinsic body contact sheet resistance. | option | none |
| `cgeo` | `cgeo` | `f64 = 0.0` | F/m | Gate substrate overlap capacitance per unit channel length. | default | none |
| `tt` | `tt` | `f64 = 1e-12` | s | Diffusion capacitance transit time coefficient. | default | none |
| `ndif` | `ndif` | `f64 = -1.0` | — | Power coefficient of channel length dependency for diffusion capacitance. | default | none |
| `vsdfb` | `vsdfb` | `Option<f64>` | V | Source/drain bottom diffusion capacitance flatband voltage. | option | none |
| `vsdth` | `vsdth` | `Option<f64>` | V | Source/drain bottom diffusion capacitance threshold voltage. | option | none |
| `csdmin` | `csdmin` | `Option<f64>` | F/m^2 | Source/drain bottom diffusion minimum capacitance. | option | none |
| `asd` | `asd` | `f64 = 0.3` | — | Source/drain bottom diffusion smoothing parameter. | default | none |
| `csdesw` | `csdesw` | `f64 = 0.0` | F/m | Source/drain sidewall fringing capacitance per unit length. | default | none |
| `ntrecf` | `ntrecf` | `f64 = 0.0` | — | Temperature coefficient for Nrecf. | default | none |
| `ntrecr` | `ntrecr` | `f64 = 0.0` | — | Temperature coefficient for Nrecr. | default | none |
| `dlcb` | `dlcb` | `f64 = 0.0` | m | Length offset fitting parameter for body charge. | default | none |
| `fbody` | `fbody` | `f64 = 1.0` | — | Scaling factor for body charge. | default | none |
| `tcjswg` | `tcjswg` | `f64 = 0.0` | 1/K | Temperature coefficient of Cjswgs. | default | none |
| `tpbswg` | `tpbswg` | `f64 = 0.0` | V/K | Temperature coefficient of Pbswgs. | default | none |
| `tcjswgd` | `tcjswgd` | `Option<f64>` | 1/K | Temperature coefficient of Cjswgd. | computed | none |
| `tpbswgd` | `tpbswgd` | `Option<f64>` | V/K | Temperature coefficient of Pbswgd. | computed | none |
| `acde` | `acde` | `f64 = 1.0` | m/V | Exponential coefficient for charge thickness in capMod=3 for accumulation and depletion regions. | default | none |
| `moin` | `moin` | `f64 = 15.0` | — | Coefficient for the gate-bias dependent surface potential. | default | none |
| `noff` | `noff` | `f64 = 1.0` | — | C-V turn-on/off parameter. | default | none |
| `delvt` | `delvt` | `f64 = 0.0` | V | Threshold voltage adjust for CV. | default | none |
| `kb1` | `kb1` | `f64 = 1.0` | — | Scaling factor for backgate charge. | default | none |
| `dlbg` | `dlbg` | `f64 = 0.0` | m | Length offset fitting parameter for backgate charge. | default | none |
| `igmod` | `igmod` | `i32 = 0` | — | Gate-body tunneling current model selector. | default | none |
| `igcmod` | `igcmod` | `i32 = 0` | — | Gate-channel tunneling current model selector. | default | none |
| `toxqm` | `toxqm` | `Option<f64>` | m | Effective oxide thickness considering quantum effect. | computed | `toxqm.is_none() \|\| toxqm.unwrap_or(1.0) > 0.0` |
| `wth0` | `wth0` | `f64 = 0.0` | m | Minimum width for thermal resistance calculation. | default | none |
| `rhalo` | `rhalo` | `f64 = 1000000000000000.0` | Ω/□ | Body halo sheet resistance. | default | none |
| `ntox` | `ntox` | `f64 = 1.0` | — | Power term of gate current. | default | none |
| `toxref` | `toxref` | `f64 = 2.5e-09` | m | Target oxide thickness. | default | none |
| `ebg` | `ebg` | `f64 = 1.2` | eV | Effective bandgap in gate current calcula. | default | none |
| `vevb` | `vevb` | `f64 = 0.075` | V | Vaux parameter for valence-band electron tunneling. | default | none |
| `alphagb1` | `alphagb1` | `f64 = 0.35` | 1/V | First Vox dependent parameter for gate current in inversion. | default | none |
| `betagb1` | `betagb1` | `f64 = 0.03` | 1/V^2 | Second Vox dependent parameter for gate current in inversion. | default | none |
| `vgb1` | `vgb1` | `f64 = 300.0` | V | Third Vox dependent parameter for gate current in inversion. | default | none |
| `vecb` | `vecb` | `f64 = 0.026` | V | Vaux parameter for conduction-band electron tunneling. | default | none |
| `alphagb2` | `alphagb2` | `f64 = 0.43` | 1/V | First Vox dependent parameter for gate current in accumulation. | default | none |
| `betagb2` | `betagb2` | `f64 = 0.05` | 1/V^2 | Second Vox dependent parameter for gate current in accumulation. | default | none |
| `vgb2` | `vgb2` | `f64 = 17.0` | V | Third Vox dependent parameter for gate current in accumulation. | default | none |
| `aigbcp2` | `aigbcp2` | `f64 = 0.043` | (F s^2/g)^0.5/m | First Vgp dependent parameter for gate current in accumulation in AGBCP2 region. | default | none |
| `bigbcp2` | `bigbcp2` | `f64 = 0.0054` | (F s^2/g)^0.5/(m V) | Second Vgp dependent parameter for gate current in accumulation in AGBCP2 region. | default | none |
| `cigbcp2` | `cigbcp2` | `f64 = 0.0075` | 1/V | Third Vgp dependent parameter for gate current in accumulation in AGBCP2 region. | default | none |
| `voxh` | `voxh` | `f64 = 5.0` | V | The limit of Vox in gate current calculation. | default | none |
| `deltavox` | `deltavox` | `f64 = 0.005` | V | The smoothing parameter in the Vox smoothing function. | default | none |
| `aigc` | `aigc` | `Option<f64>` | (F s^2/g)^0.5/m | Parameter for Igc. | computed | none |
| `bigc` | `bigc` | `Option<f64>` | (F s^2/g)^0.5/(m V) | Parameter for Igc. | computed | none |
| `cigc` | `cigc` | `Option<f64>` | 1/V | Parameter for Igc. | computed | none |
| `aigsd` | `aigsd` | `Option<f64>` | (F s^2/g)^0.5/m | Parameter for Igs,d. | computed | none |
| `bigsd` | `bigsd` | `Option<f64>` | (F s^2/g)^0.5/(m V) | Parameter for Igs,d. | computed | none |
| `cigsd` | `cigsd` | `Option<f64>` | 1/V | Parameter for Igs,d. | computed | none |
| `nigc` | `nigc` | `f64 = 1.0` | — | Parameter for Igc slope. | default | none |
| `pigcd` | `pigcd` | `f64 = 1.0` | — | Parameter for Igc partition. | default | none |
| `poxedge` | `poxedge` | `f64 = 1.0` | — | Factor for the gate edge Tox. | default | none |
| `dlcig` | `dlcig` | `Option<f64>` | m | Delta L for Ig model. | computed | none |
| `vbs0pd` | `vbs0pd` | `f64 = 0.0` | V | Upper bound of built-in potential lowering for PD operation. | default | none |
| `vbs0fd` | `vbs0fd` | `f64 = 0.5` | V | Lower bound of built-in potential lowering for FD operation. | default | none |
| `vbsa` | `vbsa` | `f64 = 0.0` | V | Vbs0t offset voltage. | default | none |
| `nofffd` | `nofffd` | `f64 = 1.0` | — | Smoothing parameter in FD module. | default | none |
| `vofffd` | `vofffd` | `f64 = 0.0` | V | Smoothing parameter in FD module. | default | none |
| `k1b` | `k1b` | `f64 = 1.0` | — | First backgate body effect parameter. | default | none |
| `k2b` | `k2b` | `f64 = 0.0` | — | Second backgate body effect parameter for short channel effect. | default | none |
| `dk2b` | `dk2b` | `f64 = 0.0` | 1/m | Third backgate body effect parameter for short channel effect. | default | none |
| `dvbd0` | `dvbd0` | `f64 = 0.0` | — | First short-channel effect parameter in FD module. | default | none |
| `dvbd1` | `dvbd1` | `f64 = 0.0` | — | Second short-channel effect parameter in FD module. | default | none |
| `moinfd` | `moinfd` | `f64 = 1000.0` | — | Coefficient for the gate-bias dependent surface potential in FD. | default | none |
| `xrcrg1` | `xrcrg1` | `f64 = 12.0` | — | First fitting parameter the bias-dependent Rg. | default | none |
| `xrcrg2` | `xrcrg2` | `f64 = 1.0` | — | Second fitting parameter the bias-dependent Rg. | default | none |
| `rshg` | `rshg` | `f64 = 0.1` | Ω/□ | Gate sheet resistance. | default | none |
| `ngcon` | `ngcon` | `f64 = 1.0` | — | Number of gate contacts. | default | none |
| `xgw` | `xgw` | `f64 = 0.0` | m | Distance from gate contact center to device edge. | default | none |
| `xgl` | `xgl` | `f64 = 0.0` | m | Variation in Ldrawn. | default | none |
| `rdsmod` | `rdsmod` | `i32 = 0` | — | Bias-dependent S/D resistance model selector. | default | none |
| `fdmod` | `fdmod` | `i32 = 0` | — | Improved dVbi model selector. | default | none |
| `vsce` | `vsce` | `f64 = 0.0` | V | SCE parameter for improved dVbi model. | default | none |
| `cdsbs` | `cdsbs` | `f64 = 0.0` | — | Coupling from Vd to Vbs for improved dVbi model. | default | none |
| `minvcv` | `minvcv` | `f64 = 0.0` | — | For moderate invversion in VgsteffCV. | default | none |
| `lminvcv` | `lminvcv` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of minvcv. | default | none |
| `wminvcv` | `wminvcv` | `f64 = 0.0` | m | Width dependence of minvcv. | default | none |
| `pminvcv` | `pminvcv` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of minvcv. | default | none |
| `voffcv` | `voffcv` | `f64 = 0.0` | V | CV Threshold voltage offset. | default | none |
| `lvoffcv` | `lvoffcv` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of voffcv. | default | none |
| `wvoffcv` | `wvoffcv` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of voffcv. | default | none |
| `pvoffcv` | `pvoffcv` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of voffcv. | default | none |
| `lxj` | `lxj` | `f64 = 0.0` | m m (µm with `binunit` 1) | Length dependence of xj. | default | none |
| `lalphagb1` | `lalphagb1` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of alphagb1. | default | none |
| `lbetagb1` | `lbetagb1` | `f64 = 0.0` | (1/V^2) m (µm with `binunit` 1) | Length dependence of betagb1. | default | none |
| `lalphagb2` | `lalphagb2` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of alphagb2. | default | none |
| `lbetagb2` | `lbetagb2` | `f64 = 0.0` | (1/V^2) m (µm with `binunit` 1) | Length dependence of betagb2. | default | none |
| `laigbcp2` | `laigbcp2` | `f64 = 0.0` | ((F s^2/g)^0.5/m) m (µm with `binunit` 1) | Length dependence of aigbcp2. | default | none |
| `lbigbcp2` | `lbigbcp2` | `f64 = 0.0` | ((F s^2/g)^0.5/(m V)) m (µm with `binunit` 1) | Length dependence of bigbcp2. | default | none |
| `lcigbcp2` | `lcigbcp2` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of cigbcp2. | default | none |
| `lcgsl` | `lcgsl` | `f64 = 0.0` | (F/m) m (µm with `binunit` 1) | Length dependence of cgsl. | default | none |
| `lcgdl` | `lcgdl` | `f64 = 0.0` | (F/m) m (µm with `binunit` 1) | Length dependence of cgdl. | default | none |
| `lckappa` | `lckappa` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of ckappa. | default | none |
| `lndif` | `lndif` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of ndif. | default | none |
| `lute` | `lute` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of ute. | default | none |
| `lkt1` | `lkt1` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of kt1. | default | none |
| `lkt1l` | `lkt1l` | `f64 = 0.0` | (V m) m (µm with `binunit` 1) | Length dependence of kt1l. | default | none |
| `lkt2` | `lkt2` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of kt2. | default | none |
| `lua1` | `lua1` | `f64 = 0.0` | (m/(V K)) m (µm with `binunit` 1) | Length dependence of ua1. | default | none |
| `lub1` | `lub1` | `f64 = 0.0` | ((m/V)^2/K) m (µm with `binunit` 1) | Length dependence of ub1. | default | none |
| `luc1` | `luc1` | `f64 = 0.0` | (1/(V K)) m (µm with `binunit` 1) | Length dependence of uc1. | default | none |
| `lat` | `lat` | `f64 = 0.0` | (m/s) m (µm with `binunit` 1) | Length dependence of at. | default | none |
| `lprt` | `lprt` | `f64 = 0.0` | (Ω μm) m (µm with `binunit` 1) | Length dependence of prt. | default | none |
| `lntrecf` | `lntrecf` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of ntrecf. | default | none |
| `lntrecr` | `lntrecr` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of ntrecr. | default | none |
| `lxbjt` | `lxbjt` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of xbjt. | default | none |
| `lxdif` | `lxdif` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of xdif. | default | none |
| `lxrec` | `lxrec` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of xrec. | default | none |
| `lxtun` | `lxtun` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of xtun. | default | none |
| `lxdifd` | `lxdifd` | `Option<f64>` | m (µm with `binunit` 1) | Length dependence of xdifd. | computed | none |
| `lxrecd` | `lxrecd` | `Option<f64>` | m (µm with `binunit` 1) | Length dependence of xrecd. | computed | none |
| `lxtund` | `lxtund` | `Option<f64>` | m (µm with `binunit` 1) | Length dependence of xtund. | computed | none |
| `laigc` | `laigc` | `f64 = 0.0` | ((F s^2/g)^0.5/m) m (µm with `binunit` 1) | Length dependence of aigc. | default | none |
| `lbigc` | `lbigc` | `f64 = 0.0` | ((F s^2/g)^0.5/(m V)) m (µm with `binunit` 1) | Length dependence of bigc. | default | none |
| `lcigc` | `lcigc` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of cigc. | default | none |
| `laigsd` | `laigsd` | `f64 = 0.0` | ((F s^2/g)^0.5/m) m (µm with `binunit` 1) | Length dependence of aigsd. | default | none |
| `lbigsd` | `lbigsd` | `f64 = 0.0` | ((F s^2/g)^0.5/(m V)) m (µm with `binunit` 1) | Length dependence of bigsd. | default | none |
| `lcigsd` | `lcigsd` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of cigsd. | default | none |
| `lnigc` | `lnigc` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of nigc. | default | none |
| `lpigcd` | `lpigcd` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence for pigcd. | default | none |
| `lpoxedge` | `lpoxedge` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence for poxedge. | default | none |
| `lnch` | `lnch` | `f64 = 0.0` | (1/cm^3) m (µm with `binunit` 1) | Length dependence of nch. | default | none |
| `lnsub` | `lnsub` | `f64 = 0.0` | (1/cm^3) m (µm with `binunit` 1) | Length dependence of nsub. | default | none |
| `lngate` | `lngate` | `f64 = 0.0` | (1/cm^3) m (µm with `binunit` 1) | Length dependence of ngate. | default | none |
| `lnsd` | `lnsd` | `f64 = 0.0` | (1/cm^3) m (µm with `binunit` 1) | Length dependence of nsd. | default | none |
| `lvth0` | `lvth0` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of vth0. | default | none |
| `lvfb` | `lvfb` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of vfb. | default | none |
| `lk1` | `lk1` | `f64 = 0.0` | V^0.5 m (µm with `binunit` 1) | Length dependence of k1. | default | none |
| `lk1w1` | `lk1w1` | `f64 = 0.0` | m m (µm with `binunit` 1) | Length dependence of k1w1. | default | none |
| `lk1w2` | `lk1w2` | `f64 = 0.0` | m m (µm with `binunit` 1) | Length dependence of k1w2. | default | none |
| `lk2` | `lk2` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of k2. | default | none |
| `lk3` | `lk3` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of k3. | default | none |
| `lk3b` | `lk3b` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of k3b. | default | none |
| `lkb1` | `lkb1` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of kb1. | default | none |
| `lw0` | `lw0` | `f64 = 0.0` | m m (µm with `binunit` 1) | Length dependence of w0. | default | none |
| `llpe0` | `llpe0` | `Option<f64>` | m m (µm with `binunit` 1) | Length dependence of lpe0. | option | none |
| `llpeb` | `llpeb` | `f64 = 0.0` | m m (µm with `binunit` 1) | Length dependence of lpeb. | default | none |
| `ldvt0` | `ldvt0` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of dvt0. | default | none |
| `ldvt1` | `ldvt1` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of dvt1. | default | none |
| `ldvt2` | `ldvt2` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of dvt2. | default | none |
| `ldvt0w` | `ldvt0w` | `f64 = 0.0` | (1/m) m (µm with `binunit` 1) | Length dependence of dvt0w. | default | none |
| `ldvt1w` | `ldvt1w` | `f64 = 0.0` | (1/m) m (µm with `binunit` 1) | Length dependence of dvt1w. | default | none |
| `ldvt2w` | `ldvt2w` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of dvt2w. | default | none |
| `lu0` | `lu0` | `f64 = 0.0` | (m^2/(V s)) m (µm with `binunit` 1) | Length dependence of u0. | default | none |
| `leu` | `leu` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of eu. | default | none |
| `lua` | `lua` | `f64 = 0.0` | (m/V) m (µm with `binunit` 1) | Length dependence of ua. | default | none |
| `lub` | `lub` | `f64 = 0.0` | ((m/V)^2) m (µm with `binunit` 1) | Length dependence of ub. | default | none |
| `luc` | `luc` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of uc. | default | none |
| `lud` | `lud` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of ud. | default | none |
| `lud1` | `lud1` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of ud1. | default | none |
| `lucste` | `lucste` | `f64 = 0.0` | (1/K) m (µm with `binunit` 1) | Length dependence of ucste. | default | none |
| `lucs` | `lucs` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of lucs. | default | none |
| `lvsat` | `lvsat` | `f64 = 0.0` | (m/s) m (µm with `binunit` 1) | Length dependence of vsat. | default | none |
| `la0` | `la0` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of a0. | default | none |
| `lags` | `lags` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of ags. | default | none |
| `lb0` | `lb0` | `f64 = 0.0` | m m (µm with `binunit` 1) | Length dependence of b0. | default | none |
| `lb1` | `lb1` | `f64 = 0.0` | m m (µm with `binunit` 1) | Length dependence of b1. | default | none |
| `lketa` | `lketa` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of keta. | default | none |
| `lketas` | `lketas` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of ketas. | default | none |
| `la1` | `la1` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of a1. | default | none |
| `la2` | `la2` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of a2. | default | none |
| `lrdsw` | `lrdsw` | `f64 = 0.0` | (Ω μm) m (µm with `binunit` 1) | Length dependence of rdsw. | default | none |
| `lrsw` | `lrsw` | `f64 = 0.0` | (Ω μm) m (µm with `binunit` 1) | Length dependence of rsw. | default | none |
| `lrdw` | `lrdw` | `f64 = 0.0` | (Ω μm) m (µm with `binunit` 1) | Length dependence of rdw. | default | none |
| `lprwb` | `lprwb` | `f64 = 0.0` | (1/V^0.5) m (µm with `binunit` 1) | Length dependence of prwb. | default | none |
| `lprwg` | `lprwg` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of prwg. | default | none |
| `lwr` | `lwr` | `f64 = 0.0` | m | Length dependence of wr. | default | none |
| `lnfactor` | `lnfactor` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of nfactor. | default | none |
| `ldwg` | `ldwg` | `f64 = 0.0` | (m/V) m (µm with `binunit` 1) | Length dependence of dwg. | default | none |
| `ldwb` | `ldwb` | `f64 = 0.0` | (m/V^0.5) m (µm with `binunit` 1) | Length dependence of dwb. | default | none |
| `lvoff` | `lvoff` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of voff. | default | none |
| `leta0` | `leta0` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of eta0. | default | none |
| `letab` | `letab` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of etab. | default | none |
| `ldsub` | `ldsub` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of dsub. | default | none |
| `lcit` | `lcit` | `f64 = 0.0` | (F/m^2) m (µm with `binunit` 1) | Length dependence of cit. | default | none |
| `lcdsc` | `lcdsc` | `f64 = 0.0` | (F/m^2) m (µm with `binunit` 1) | Length dependence of cdsc. | default | none |
| `lcdscb` | `lcdscb` | `f64 = 0.0` | (F/(V m^2)) m (µm with `binunit` 1) | Length dependence of cdscb. | default | none |
| `lcdscd` | `lcdscd` | `f64 = 0.0` | (F/(V m^2)) m (µm with `binunit` 1) | Length dependence of cdscd. | default | none |
| `lpclm` | `lpclm` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of pclm. | default | none |
| `lpdiblc1` | `lpdiblc1` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of pdiblc1. | default | none |
| `lpdiblc2` | `lpdiblc2` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of pdiblc2. | default | none |
| `lpdiblcb` | `lpdiblcb` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of pdiblcb. | default | none |
| `ldrout` | `ldrout` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of drout. | default | none |
| `lpvag` | `lpvag` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of pvag. | default | none |
| `ldelta` | `ldelta` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of delta. | default | none |
| `lalpha0` | `lalpha0` | `f64 = 0.0` | (m/V) m (µm with `binunit` 1) | Length dependence of alpha0. | default | none |
| `lfbjtii` | `lfbjtii` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of fbjtii. | default | none |
| `labjtii` | `labjtii` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of abjtii. | default | none |
| `lcbjtii` | `lcbjtii` | `f64 = 0.0` | (m^2/V) m (µm with `binunit` 1) | Length dependence of cbjtii. | default | none |
| `lebjtii` | `lebjtii` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of ebjtii. | default | none |
| `lmbjtii` | `lmbjtii` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of mbjtii. | default | none |
| `lvbci` | `lvbci` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of vbci. | default | none |
| `lbeta0` | `lbeta0` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of beta0. | default | none |
| `lbeta1` | `lbeta1` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of beta1. | default | none |
| `lbeta2` | `lbeta2` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of beta2. | default | none |
| `lvdsatii0` | `lvdsatii0` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of vdsatii0. | default | none |
| `llii` | `llii` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of lii. | default | none |
| `lesatii` | `lesatii` | `f64 = 0.0` | (V/m) m (µm with `binunit` 1) | Length dependence of esatii. | default | none |
| `lsii0` | `lsii0` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of sii0. | default | none |
| `lsii1` | `lsii1` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of sii1. | default | none |
| `lsii2` | `lsii2` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of sii2. | default | none |
| `lsiid` | `lsiid` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of siid. | default | none |
| `lagidl` | `lagidl` | `f64 = 0.0` | (1/Ω) m (µm with `binunit` 1) | Length dependence of agidl. | default | none |
| `lbgidl` | `lbgidl` | `f64 = 0.0` | (V/m) m (µm with `binunit` 1) | Length dependence of bgidl. | default | none |
| `lcgidl` | `lcgidl` | `f64 = 0.0` | V^3 m (µm with `binunit` 1) | Length dependence of cgidl. | default | none |
| `legidl` | `legidl` | `Option<f64>` | V m (µm with `binunit` 1) | Length dependence of egidl. | option | none |
| `lrgidl` | `lrgidl` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of rgidl. | default | none |
| `lkgidl` | `lkgidl` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of kgidl. | default | none |
| `lfgidl` | `lfgidl` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of fgidl. | default | none |
| `lagisl` | `lagisl` | `f64 = 0.0` | (1/Ω) m (µm with `binunit` 1) | Length dependence of agisl. | default | none |
| `lbgisl` | `lbgisl` | `f64 = 0.0` | (V/m) m (µm with `binunit` 1) | Length dependence of bgisl. | default | none |
| `lcgisl` | `lcgisl` | `f64 = 0.0` | V^3 m (µm with `binunit` 1) | Length dependence of cgisl. | default | none |
| `legisl` | `legisl` | `Option<f64>` | V m (µm with `binunit` 1) | Length dependence of egisl. | computed | none |
| `lrgisl` | `lrgisl` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Length dependence of rgisl. | default | none |
| `lkgisl` | `lkgisl` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of kgisl. | default | none |
| `lfgisl` | `lfgisl` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of fgisl. | default | none |
| `lntun` | `lntun` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of ntun. | default | none |
| `lntund` | `lntund` | `Option<f64>` | m (µm with `binunit` 1) | Length dependence of ntund. | computed | none |
| `lndiode` | `lndiode` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of ndiode. | default | none |
| `lndioded` | `lndioded` | `Option<f64>` | m (µm with `binunit` 1) | Length dependence of ndioded. | computed | none |
| `lnrecf0` | `lnrecf0` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of nrecf0. | default | none |
| `lnrecf0d` | `lnrecf0d` | `Option<f64>` | m (µm with `binunit` 1) | Length dependence of nrecf0d. | computed | none |
| `lnrecr0` | `lnrecr0` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of nrecr0. | default | none |
| `lnrecr0d` | `lnrecr0d` | `Option<f64>` | m (µm with `binunit` 1) | Length dependence of nrecr0d. | computed | none |
| `lisbjt` | `lisbjt` | `f64 = 0.0` | (A/m^2) m (µm with `binunit` 1) | Length dependence of isbjt. | default | none |
| `lidbjt` | `lidbjt` | `Option<f64>` | (A/m^2) m (µm with `binunit` 1) | Length dependence of idbjt. | computed | none |
| `lisdif` | `lisdif` | `f64 = 0.0` | (A/m^2) m (µm with `binunit` 1) | Length dependence of isdif. | default | none |
| `liddif` | `liddif` | `Option<f64>` | (A/m^2) m (µm with `binunit` 1) | Length dependence of iddif. | computed | none |
| `lisrec` | `lisrec` | `f64 = 0.0` | (A/m^2) m (µm with `binunit` 1) | Length dependence of isrec. | default | none |
| `lidrec` | `lidrec` | `Option<f64>` | (A/m^2) m (µm with `binunit` 1) | Length dependence of idrec. | computed | none |
| `listun` | `listun` | `f64 = 0.0` | (A/m^2) m (µm with `binunit` 1) | Length dependence of istun. | default | none |
| `lidtun` | `lidtun` | `Option<f64>` | (A/m^2) m (µm with `binunit` 1) | Length dependence of idtun. | computed | none |
| `lvrec0` | `lvrec0` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of vrec0. | default | none |
| `lvrec0d` | `lvrec0d` | `Option<f64>` | V m (µm with `binunit` 1) | Length dependence of vrec0d. | computed | none |
| `lvtun0` | `lvtun0` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of vtun0. | default | none |
| `lvtun0d` | `lvtun0d` | `Option<f64>` | V m (µm with `binunit` 1) | Length dependence of vtun0d. | computed | none |
| `lnbjt` | `lnbjt` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of nbjt. | default | none |
| `llbjt0` | `llbjt0` | `f64 = 0.0` | m m (µm with `binunit` 1) | Length dependence of lbjt0. | default | none |
| `lvabjt` | `lvabjt` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of vabjt. | default | none |
| `laely` | `laely` | `f64 = 0.0` | (V/m) m (µm with `binunit` 1) | Length dependence of aely. | default | none |
| `lahli` | `lahli` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of ahli. | default | none |
| `lahlid` | `lahlid` | `Option<f64>` | m (µm with `binunit` 1) | Length dependence of ahlid. | computed | none |
| `lvsdfb` | `lvsdfb` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of vsdfb. | default | none |
| `lvsdth` | `lvsdth` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of vsdth. | default | none |
| `ldelvt` | `ldelvt` | `f64 = 0.0` | V m (µm with `binunit` 1) | Length dependence of delvt. | default | none |
| `lacde` | `lacde` | `f64 = 0.0` | (m/V) m (µm with `binunit` 1) | Length dependence of acde. | default | none |
| `lmoin` | `lmoin` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of moin. | default | none |
| `lnoff` | `lnoff` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of noff. | default | none |
| `lxrcrg1` | `lxrcrg1` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of xrcrg1. | default | none |
| `lxrcrg2` | `lxrcrg2` | `f64 = 0.0` | m (µm with `binunit` 1) | Length dependence of xrcrg2. | default | none |
| `wxj` | `wxj` | `f64 = 0.0` | m m (µm with `binunit` 1) | Width dependence of xj. | default | none |
| `walphagb1` | `walphagb1` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of alphagb1. | default | none |
| `wbetagb1` | `wbetagb1` | `f64 = 0.0` | (1/V^2) m (µm with `binunit` 1) | Width dependence of betagb1. | default | none |
| `walphagb2` | `walphagb2` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of alphagb2. | default | none |
| `wbetagb2` | `wbetagb2` | `f64 = 0.0` | (1/V^2) m (µm with `binunit` 1) | Width dependence of betagb2. | default | none |
| `waigbcp2` | `waigbcp2` | `f64 = 0.0` | ((F s^2/g)^0.5/m) m (µm with `binunit` 1) | Width dependence of aigbcp2. | default | none |
| `wbigbcp2` | `wbigbcp2` | `f64 = 0.0` | ((F s^2/g)^0.5/(m V)) m (µm with `binunit` 1) | Width dependence of bigbcp2. | default | none |
| `wcigbcp2` | `wcigbcp2` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of cigbcp2. | default | none |
| `wcgsl` | `wcgsl` | `f64 = 0.0` | (F/m) m (µm with `binunit` 1) | Width dependence of cgsl. | default | none |
| `wcgdl` | `wcgdl` | `f64 = 0.0` | (F/m) m (µm with `binunit` 1) | Width dependence of cgdl. | default | none |
| `wckappa` | `wckappa` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of ckappa. | default | none |
| `wndif` | `wndif` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of ndif. | default | none |
| `wute` | `wute` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of ute. | default | none |
| `wkt1` | `wkt1` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of kt1. | default | none |
| `wkt1l` | `wkt1l` | `f64 = 0.0` | (V m) m (µm with `binunit` 1) | Width dependence of kt1l. | default | none |
| `wkt2` | `wkt2` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of kt2. | default | none |
| `wua1` | `wua1` | `f64 = 0.0` | (m/(V K)) m (µm with `binunit` 1) | Width dependence of ua1. | default | none |
| `wub1` | `wub1` | `f64 = 0.0` | ((m/V)^2/K) m (µm with `binunit` 1) | Width dependence of ub1. | default | none |
| `wuc1` | `wuc1` | `f64 = 0.0` | (1/(V K)) m (µm with `binunit` 1) | Width dependence of uc1. | default | none |
| `wat` | `wat` | `f64 = 0.0` | (m/s) m (µm with `binunit` 1) | Width dependence of at. | default | none |
| `wprt` | `wprt` | `f64 = 0.0` | (Ω μm) m (µm with `binunit` 1) | Width dependence of prt. | default | none |
| `wntrecf` | `wntrecf` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of ntrecf. | default | none |
| `wntrecr` | `wntrecr` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of ntrecr. | default | none |
| `wxbjt` | `wxbjt` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of xbjt. | default | none |
| `wxdif` | `wxdif` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of xdif. | default | none |
| `wxrec` | `wxrec` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of xrec. | default | none |
| `wxtun` | `wxtun` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of xtun. | default | none |
| `wxdifd` | `wxdifd` | `Option<f64>` | m (µm with `binunit` 1) | Width dependence of xdifd. | computed | none |
| `wxrecd` | `wxrecd` | `Option<f64>` | m (µm with `binunit` 1) | Width dependence of xrecd. | computed | none |
| `wxtund` | `wxtund` | `Option<f64>` | m (µm with `binunit` 1) | Width dependence of xtund. | computed | none |
| `waigc` | `waigc` | `f64 = 0.0` | ((F s^2/g)^0.5/m) m (µm with `binunit` 1) | Width dependence of aigc. | default | none |
| `wbigc` | `wbigc` | `f64 = 0.0` | ((F s^2/g)^0.5/(m V)) m (µm with `binunit` 1) | Width dependence of bigc. | default | none |
| `wcigc` | `wcigc` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of cigc. | default | none |
| `waigsd` | `waigsd` | `f64 = 0.0` | ((F s^2/g)^0.5/m) m (µm with `binunit` 1) | Width dependence of aigsd. | default | none |
| `wbigsd` | `wbigsd` | `f64 = 0.0` | ((F s^2/g)^0.5/(m V)) m (µm with `binunit` 1) | Width dependence of bigsd. | default | none |
| `wcigsd` | `wcigsd` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of cigsd. | default | none |
| `wnigc` | `wnigc` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of nigc. | default | none |
| `wpigcd` | `wpigcd` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence for pigcd. | default | none |
| `wpoxedge` | `wpoxedge` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence for poxedge. | default | none |
| `wnch` | `wnch` | `f64 = 0.0` | (1/cm^3) m (µm with `binunit` 1) | Width dependence of nch. | default | none |
| `wnsub` | `wnsub` | `f64 = 0.0` | (1/cm^3) m (µm with `binunit` 1) | Width dependence of nsub. | default | none |
| `wngate` | `wngate` | `f64 = 0.0` | (1/cm^3) m (µm with `binunit` 1) | Width dependence of ngate. | default | none |
| `wnsd` | `wnsd` | `f64 = 0.0` | (1/cm^3) m (µm with `binunit` 1) | Width dependence of nsd. | default | none |
| `wvth0` | `wvth0` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of vth0. | default | none |
| `wvfb` | `wvfb` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of vfb. | default | none |
| `wk1` | `wk1` | `f64 = 0.0` | V^0.5 m (µm with `binunit` 1) | Width dependence of k1. | default | none |
| `wk1w1` | `wk1w1` | `f64 = 0.0` | m m (µm with `binunit` 1) | Width dependence of k1w1. | default | none |
| `wk1w2` | `wk1w2` | `f64 = 0.0` | m m (µm with `binunit` 1) | Width dependence of k1w2. | default | none |
| `wk2` | `wk2` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of k2. | default | none |
| `wk3` | `wk3` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of k3. | default | none |
| `wk3b` | `wk3b` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of k3b. | default | none |
| `wkb1` | `wkb1` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of kb1. | default | none |
| `ww0` | `ww0` | `f64 = 0.0` | m m (µm with `binunit` 1) | Width dependence of w0. | default | none |
| `wlpe0` | `wlpe0` | `Option<f64>` | m m (µm with `binunit` 1) | Width dependence of lpe0. | option | none |
| `wlpeb` | `wlpeb` | `f64 = 0.0` | m m (µm with `binunit` 1) | Width dependence of lpeb. | default | none |
| `wdvt0` | `wdvt0` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of dvt0. | default | none |
| `wdvt1` | `wdvt1` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of dvt1. | default | none |
| `wdvt2` | `wdvt2` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of dvt2. | default | none |
| `wdvt0w` | `wdvt0w` | `f64 = 0.0` | (1/m) m (µm with `binunit` 1) | Width dependence of dvt0w. | default | none |
| `wdvt1w` | `wdvt1w` | `f64 = 0.0` | (1/m) m (µm with `binunit` 1) | Width dependence of dvt1w. | default | none |
| `wdvt2w` | `wdvt2w` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of dvt2w. | default | none |
| `wu0` | `wu0` | `f64 = 0.0` | (m^2/(V s)) m (µm with `binunit` 1) | Width dependence of u0. | default | none |
| `weu` | `weu` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of eu. | default | none |
| `wua` | `wua` | `f64 = 0.0` | (m/V) m (µm with `binunit` 1) | Width dependence of ua. | default | none |
| `wub` | `wub` | `f64 = 0.0` | ((m/V)^2) m (µm with `binunit` 1) | Width dependence of ub. | default | none |
| `wuc` | `wuc` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of uc. | default | none |
| `wud` | `wud` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of ud. | default | none |
| `wud1` | `wud1` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of ud1. | default | none |
| `wucste` | `wucste` | `f64 = 0.0` | (1/K) m (µm with `binunit` 1) | Width dependence of ucste. | default | none |
| `wucs` | `wucs` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of ucs. | default | none |
| `wvsat` | `wvsat` | `f64 = 0.0` | (m/s) m (µm with `binunit` 1) | Width dependence of vsat. | default | none |
| `wa0` | `wa0` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of a0. | default | none |
| `wags` | `wags` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of ags. | default | none |
| `wb0` | `wb0` | `f64 = 0.0` | m m (µm with `binunit` 1) | Width dependence of b0. | default | none |
| `wb1` | `wb1` | `f64 = 0.0` | m m (µm with `binunit` 1) | Width dependence of b1. | default | none |
| `wketa` | `wketa` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of keta. | default | none |
| `wketas` | `wketas` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of ketas. | default | none |
| `wa1` | `wa1` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of a1. | default | none |
| `wa2` | `wa2` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of a2. | default | none |
| `wrdsw` | `wrdsw` | `f64 = 0.0` | (Ω μm) m (µm with `binunit` 1) | Width dependence of rdsw. | default | none |
| `wrsw` | `wrsw` | `f64 = 0.0` | (Ω μm) m (µm with `binunit` 1) | Width dependence of rsw. | default | none |
| `wrdw` | `wrdw` | `f64 = 0.0` | (Ω μm) m (µm with `binunit` 1) | Width dependence of rdw. | default | none |
| `wprwb` | `wprwb` | `f64 = 0.0` | (1/V^0.5) m (µm with `binunit` 1) | Width dependence of prwb. | default | none |
| `wprwg` | `wprwg` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of prwg. | default | none |
| `wwr` | `wwr` | `f64 = 0.0` | m | Width dependence of wr. | default | none |
| `wnfactor` | `wnfactor` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of nfactor. | default | none |
| `wdwg` | `wdwg` | `f64 = 0.0` | (m/V) m (µm with `binunit` 1) | Width dependence of dwg. | default | none |
| `wdwb` | `wdwb` | `f64 = 0.0` | (m/V^0.5) m (µm with `binunit` 1) | Width dependence of dwb. | default | none |
| `wvoff` | `wvoff` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of voff. | default | none |
| `weta0` | `weta0` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of eta0. | default | none |
| `wetab` | `wetab` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of etab. | default | none |
| `wdsub` | `wdsub` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of dsub. | default | none |
| `wcit` | `wcit` | `f64 = 0.0` | (F/m^2) m (µm with `binunit` 1) | Width dependence of cit. | default | none |
| `wcdsc` | `wcdsc` | `f64 = 0.0` | (F/m^2) m (µm with `binunit` 1) | Width dependence of cdsc. | default | none |
| `wcdscb` | `wcdscb` | `f64 = 0.0` | (F/(V m^2)) m (µm with `binunit` 1) | Width dependence of cdscb. | default | none |
| `wcdscd` | `wcdscd` | `f64 = 0.0` | (F/(V m^2)) m (µm with `binunit` 1) | Width dependence of cdscd. | default | none |
| `wpclm` | `wpclm` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of pclm. | default | none |
| `wpdiblc1` | `wpdiblc1` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of pdiblc1. | default | none |
| `wpdiblc2` | `wpdiblc2` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of pdiblc2. | default | none |
| `wpdiblcb` | `wpdiblcb` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of pdiblcb. | default | none |
| `wdrout` | `wdrout` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of drout. | default | none |
| `wpvag` | `wpvag` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of pvag. | default | none |
| `wdelta` | `wdelta` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of delta. | default | none |
| `walpha0` | `walpha0` | `f64 = 0.0` | (m/V) m (µm with `binunit` 1) | Width dependence of alpha0. | default | none |
| `wfbjtii` | `wfbjtii` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of fbjtii. | default | none |
| `wabjtii` | `wabjtii` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of abjtii. | default | none |
| `wcbjtii` | `wcbjtii` | `f64 = 0.0` | (m^2/V) m (µm with `binunit` 1) | Width dependence of cbjtii. | default | none |
| `webjtii` | `webjtii` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of ebjtii. | default | none |
| `wmbjtii` | `wmbjtii` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of mbjtii. | default | none |
| `wvbci` | `wvbci` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of vbci. | default | none |
| `wbeta0` | `wbeta0` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of beta0. | default | none |
| `wbeta1` | `wbeta1` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of beta1. | default | none |
| `wbeta2` | `wbeta2` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of beta2. | default | none |
| `wvdsatii0` | `wvdsatii0` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of vdsatii0. | default | none |
| `wlii` | `wlii` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of lii. | default | none |
| `wesatii` | `wesatii` | `f64 = 0.0` | (V/m) m (µm with `binunit` 1) | Width dependence of esatii. | default | none |
| `wsii0` | `wsii0` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of sii0. | default | none |
| `wsii1` | `wsii1` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of sii1. | default | none |
| `wsii2` | `wsii2` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of sii2. | default | none |
| `wsiid` | `wsiid` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of siid. | default | none |
| `wagidl` | `wagidl` | `f64 = 0.0` | (1/Ω) m (µm with `binunit` 1) | Width dependence of agidl. | default | none |
| `wbgidl` | `wbgidl` | `f64 = 0.0` | (V/m) m (µm with `binunit` 1) | Width dependence of bgidl. | default | none |
| `wcgidl` | `wcgidl` | `f64 = 0.0` | V^3 m (µm with `binunit` 1) | Width dependence of cgidl. | default | none |
| `wegidl` | `wegidl` | `Option<f64>` | V m (µm with `binunit` 1) | Width dependence of egidl. | option | none |
| `wrgidl` | `wrgidl` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of rgidl. | default | none |
| `wkgidl` | `wkgidl` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of kgidl. | default | none |
| `wfgidl` | `wfgidl` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of fgidl. | default | none |
| `wagisl` | `wagisl` | `f64 = 0.0` | (1/Ω) m (µm with `binunit` 1) | Width dependence of agisl. | default | none |
| `wbgisl` | `wbgisl` | `f64 = 0.0` | (V/m) m (µm with `binunit` 1) | Width dependence of bgisl. | default | none |
| `wcgisl` | `wcgisl` | `f64 = 0.0` | V^3 m (µm with `binunit` 1) | Width dependence of cgisl. | default | none |
| `wegisl` | `wegisl` | `Option<f64>` | V m (µm with `binunit` 1) | Width dependence of egisl. | computed | none |
| `wrgisl` | `wrgisl` | `f64 = 0.0` | (1/V) m (µm with `binunit` 1) | Width dependence of rgisl. | default | none |
| `wkgisl` | `wkgisl` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of kgisl. | default | none |
| `wfgisl` | `wfgisl` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of fgisl. | default | none |
| `wntun` | `wntun` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of ntun. | default | none |
| `wntund` | `wntund` | `Option<f64>` | m (µm with `binunit` 1) | Width dependence of ntund. | computed | none |
| `wndiode` | `wndiode` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of ndiode. | default | none |
| `wndioded` | `wndioded` | `Option<f64>` | m (µm with `binunit` 1) | Width dependence of ndioded. | computed | none |
| `wnrecf0` | `wnrecf0` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of nrecf0. | default | none |
| `wnrecf0d` | `wnrecf0d` | `Option<f64>` | m (µm with `binunit` 1) | Width dependence of nrecf0d. | computed | none |
| `wnrecr0` | `wnrecr0` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of nrecr0. | default | none |
| `wnrecr0d` | `wnrecr0d` | `Option<f64>` | m (µm with `binunit` 1) | Width dependence of nrecr0d. | computed | none |
| `wisbjt` | `wisbjt` | `f64 = 0.0` | (A/m^2) m (µm with `binunit` 1) | Width dependence of isbjt. | default | none |
| `widbjt` | `widbjt` | `Option<f64>` | (A/m^2) m (µm with `binunit` 1) | Width dependence of idbjt. | computed | none |
| `wisdif` | `wisdif` | `f64 = 0.0` | (A/m^2) m (µm with `binunit` 1) | Width dependence of isdif. | default | none |
| `widdif` | `widdif` | `Option<f64>` | (A/m^2) m (µm with `binunit` 1) | Width dependence of iddif. | computed | none |
| `wisrec` | `wisrec` | `f64 = 0.0` | (A/m^2) m (µm with `binunit` 1) | Width dependence of isrec. | default | none |
| `widrec` | `widrec` | `Option<f64>` | (A/m^2) m (µm with `binunit` 1) | Width dependence of idrec. | computed | none |
| `wistun` | `wistun` | `f64 = 0.0` | (A/m^2) m (µm with `binunit` 1) | Width dependence of istun. | default | none |
| `widtun` | `widtun` | `Option<f64>` | (A/m^2) m (µm with `binunit` 1) | Width dependence of idtun. | computed | none |
| `wvrec0` | `wvrec0` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of vrec0. | default | none |
| `wvrec0d` | `wvrec0d` | `Option<f64>` | V m (µm with `binunit` 1) | Width dependence of vrec0d. | computed | none |
| `wvtun0` | `wvtun0` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of vtun0. | default | none |
| `wvtun0d` | `wvtun0d` | `Option<f64>` | V m (µm with `binunit` 1) | Width dependence of vtun0d. | computed | none |
| `wnbjt` | `wnbjt` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of nbjt. | default | none |
| `wlbjt0` | `wlbjt0` | `f64 = 0.0` | m m (µm with `binunit` 1) | Width dependence of lbjt0. | default | none |
| `wvabjt` | `wvabjt` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of vabjt. | default | none |
| `waely` | `waely` | `f64 = 0.0` | (V/m) m (µm with `binunit` 1) | Width dependence of aely. | default | none |
| `wahli` | `wahli` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of ahli. | default | none |
| `wahlid` | `wahlid` | `Option<f64>` | m (µm with `binunit` 1) | Width dependence of ahlid. | computed | none |
| `wvsdfb` | `wvsdfb` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of vsdfb. | default | none |
| `wvsdth` | `wvsdth` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of vsdth. | default | none |
| `wdelvt` | `wdelvt` | `f64 = 0.0` | V m (µm with `binunit` 1) | Width dependence of delvt. | default | none |
| `wacde` | `wacde` | `f64 = 0.0` | (m/V) m (µm with `binunit` 1) | Width dependence of acde. | default | none |
| `wmoin` | `wmoin` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of moin. | default | none |
| `wnoff` | `wnoff` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of noff. | default | none |
| `wxrcrg1` | `wxrcrg1` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of xrcrg1. | default | none |
| `wxrcrg2` | `wxrcrg2` | `f64 = 0.0` | m (µm with `binunit` 1) | Width dependence of xrcrg2. | default | none |
| `pxj` | `pxj` | `f64 = 0.0` | m m^2 (µm with `binunit` 1) | Cross-term dependence of xj. | default | none |
| `palphagb1` | `palphagb1` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of alphagb1. | default | none |
| `pbetagb1` | `pbetagb1` | `f64 = 0.0` | (1/V^2) m^2 (µm with `binunit` 1) | Cross-term dependence of betagb1. | default | none |
| `palphagb2` | `palphagb2` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of alphagb2. | default | none |
| `pbetagb2` | `pbetagb2` | `f64 = 0.0` | (1/V^2) m^2 (µm with `binunit` 1) | Cross-term dependence of betagb2. | default | none |
| `paigbcp2` | `paigbcp2` | `f64 = 0.0` | ((F s^2/g)^0.5/m) m^2 (µm with `binunit` 1) | Cross-term dependence of aigbcp2. | default | none |
| `pbigbcp2` | `pbigbcp2` | `f64 = 0.0` | ((F s^2/g)^0.5/(m V)) m^2 (µm with `binunit` 1) | Cross-term dependence of bigbcp2. | default | none |
| `pcigbcp2` | `pcigbcp2` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of cigbcp2. | default | none |
| `pcgsl` | `pcgsl` | `f64 = 0.0` | (F/m) m^2 (µm with `binunit` 1) | Cross-term dependence of cgsl. | default | none |
| `pcgdl` | `pcgdl` | `f64 = 0.0` | (F/m) m^2 (µm with `binunit` 1) | Cross-term dependence of cgdl. | default | none |
| `pckappa` | `pckappa` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of ckappa. | default | none |
| `pndif` | `pndif` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of ndif. | default | none |
| `pute` | `pute` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of ute. | default | none |
| `pkt1` | `pkt1` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of kt1. | default | none |
| `pkt1l` | `pkt1l` | `f64 = 0.0` | (V m) m^2 (µm with `binunit` 1) | Cross-term dependence of kt1l. | default | none |
| `pkt2` | `pkt2` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of kt2. | default | none |
| `pua1` | `pua1` | `f64 = 0.0` | (m/(V K)) m^2 (µm with `binunit` 1) | Cross-term dependence of ua1. | default | none |
| `pub1` | `pub1` | `f64 = 0.0` | ((m/V)^2/K) m^2 (µm with `binunit` 1) | Cross-term dependence of ub1. | default | none |
| `puc1` | `puc1` | `f64 = 0.0` | (1/(V K)) m^2 (µm with `binunit` 1) | Cross-term dependence of uc1. | default | none |
| `pat` | `pat` | `f64 = 0.0` | (m/s) m^2 (µm with `binunit` 1) | Cross-term dependence of at. | default | none |
| `pprt` | `pprt` | `f64 = 0.0` | (Ω μm) m^2 (µm with `binunit` 1) | Cross-term dependence of prt. | default | none |
| `pntrecf` | `pntrecf` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of ntrecf. | default | none |
| `pntrecr` | `pntrecr` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of ntrecr. | default | none |
| `pxbjt` | `pxbjt` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of xbjt. | default | none |
| `pxdif` | `pxdif` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of xdif. | default | none |
| `pxrec` | `pxrec` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of xrec. | default | none |
| `pxtun` | `pxtun` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of xtun. | default | none |
| `pxdifd` | `pxdifd` | `Option<f64>` | m^2 (µm with `binunit` 1) | Cross-term dependence of xdifd. | computed | none |
| `pxrecd` | `pxrecd` | `Option<f64>` | m^2 (µm with `binunit` 1) | Cross-term dependence of xrecd. | computed | none |
| `pxtund` | `pxtund` | `Option<f64>` | m^2 (µm with `binunit` 1) | Cross-term dependence of xtund. | computed | none |
| `paigc` | `paigc` | `f64 = 0.0` | ((F s^2/g)^0.5/m) m^2 (µm with `binunit` 1) | Cross-term dependence of aigc. | default | none |
| `pbigc` | `pbigc` | `f64 = 0.0` | ((F s^2/g)^0.5/(m V)) m^2 (µm with `binunit` 1) | Cross-term dependence of bigc. | default | none |
| `pcigc` | `pcigc` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of cigc. | default | none |
| `paigsd` | `paigsd` | `f64 = 0.0` | ((F s^2/g)^0.5/m) m^2 (µm with `binunit` 1) | Cross-term dependence of aigsd. | default | none |
| `pbigsd` | `pbigsd` | `f64 = 0.0` | ((F s^2/g)^0.5/(m V)) m^2 (µm with `binunit` 1) | Cross-term dependence of bigsd. | default | none |
| `pcigsd` | `pcigsd` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of cigsd. | default | none |
| `pnigc` | `pnigc` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of nigc. | default | none |
| `ppigcd` | `ppigcd` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence for pigcd. | default | none |
| `ppoxedge` | `ppoxedge` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence for poxedge. | default | none |
| `pnch` | `pnch` | `f64 = 0.0` | (1/cm^3) m^2 (µm with `binunit` 1) | Cross-term dependence of nch. | default | none |
| `pnsub` | `pnsub` | `f64 = 0.0` | (1/cm^3) m^2 (µm with `binunit` 1) | Cross-term dependence of nsub. | default | none |
| `pnsd` | `pnsd` | `f64 = 0.0` | (1/cm^3) m^2 (µm with `binunit` 1) | Cross-term dependence of nsd. | default | none |
| `pngate` | `pngate` | `f64 = 0.0` | (1/cm^3) m^2 (µm with `binunit` 1) | Cross-term dependence of ngate. | default | none |
| `pvth0` | `pvth0` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of vth0. | default | none |
| `pvfb` | `pvfb` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of vfb. | default | none |
| `pk1` | `pk1` | `f64 = 0.0` | V^0.5 m^2 (µm with `binunit` 1) | Cross-term dependence of k1. | default | none |
| `pk1w1` | `pk1w1` | `f64 = 0.0` | m m^2 (µm with `binunit` 1) | Cross-term dependence of k1w1. | default | none |
| `pk1w2` | `pk1w2` | `f64 = 0.0` | m m^2 (µm with `binunit` 1) | Cross-term dependence of k1w2. | default | none |
| `pk2` | `pk2` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of k2. | default | none |
| `pk3` | `pk3` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of k3. | default | none |
| `pk3b` | `pk3b` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of k3b. | default | none |
| `pkb1` | `pkb1` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of kb1. | default | none |
| `pw0` | `pw0` | `f64 = 0.0` | m m^2 (µm with `binunit` 1) | Cross-term dependence of w0. | default | none |
| `plpe0` | `plpe0` | `Option<f64>` | m m^2 (µm with `binunit` 1) | Cross-term dependence of lpe0. | option | none |
| `plpeb` | `plpeb` | `f64 = 0.0` | m m^2 (µm with `binunit` 1) | Cross-term dependence of lpeb. | default | none |
| `pdvt0` | `pdvt0` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of dvt0. | default | none |
| `pdvt1` | `pdvt1` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of dvt1. | default | none |
| `pdvt2` | `pdvt2` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of dvt2. | default | none |
| `pdvt0w` | `pdvt0w` | `f64 = 0.0` | (1/m) m^2 (µm with `binunit` 1) | Cross-term dependence of dvt0w. | default | none |
| `pdvt1w` | `pdvt1w` | `f64 = 0.0` | (1/m) m^2 (µm with `binunit` 1) | Cross-term dependence of dvt1w. | default | none |
| `pdvt2w` | `pdvt2w` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of dvt2w. | default | none |
| `pu0` | `pu0` | `f64 = 0.0` | (m^2/(V s)) m^2 (µm with `binunit` 1) | Cross-term dependence of u0. | default | none |
| `peu` | `peu` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of eu. | default | none |
| `pua` | `pua` | `f64 = 0.0` | (m/V) m^2 (µm with `binunit` 1) | Cross-term dependence of ua. | default | none |
| `pub_` | `pub` | `f64 = 0.0` | ((m/V)^2) m^2 (µm with `binunit` 1) | Cross-term dependence of ub. | default | none |
| `puc` | `puc` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of uc. | default | none |
| `pud` | `pud` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of ud. | default | none |
| `pud1` | `pud1` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of ud1. | default | none |
| `pucste` | `pucste` | `f64 = 0.0` | (1/K) m^2 (µm with `binunit` 1) | Cross-term dependence of ucste. | default | none |
| `pucs` | `pucs` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of ucs. | default | none |
| `pvsat` | `pvsat` | `f64 = 0.0` | (m/s) m^2 (µm with `binunit` 1) | Cross-term dependence of vsat. | default | none |
| `pa0` | `pa0` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of a0. | default | none |
| `pags` | `pags` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of ags. | default | none |
| `pb0` | `pb0` | `f64 = 0.0` | m m^2 (µm with `binunit` 1) | Cross-term dependence of b0. | default | none |
| `pb1` | `pb1` | `f64 = 0.0` | m m^2 (µm with `binunit` 1) | Cross-term dependence of b1. | default | none |
| `pketa` | `pketa` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of keta. | default | none |
| `pketas` | `pketas` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of ketas. | default | none |
| `pa1` | `pa1` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of a1. | default | none |
| `pa2` | `pa2` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of a2. | default | none |
| `prdsw` | `prdsw` | `f64 = 0.0` | (Ω μm) m^2 (µm with `binunit` 1) | Cross-term dependence of rdsw. | default | none |
| `prsw` | `prsw` | `f64 = 0.0` | (Ω μm) m^2 (µm with `binunit` 1) | Cross-term dependence of rsw. | default | none |
| `prdw` | `prdw` | `f64 = 0.0` | (Ω μm) m^2 (µm with `binunit` 1) | Cross-term dependence of rdw. | default | none |
| `pprwb` | `pprwb` | `f64 = 0.0` | (1/V^0.5) m^2 (µm with `binunit` 1) | Cross-term dependence of prwb. | default | none |
| `pprwg` | `pprwg` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of prwg. | default | none |
| `pwr` | `pwr` | `f64 = 0.0` | m^2 | Cross-term dependence of wr. | default | none |
| `pnfactor` | `pnfactor` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of nfactor. | default | none |
| `pdwg` | `pdwg` | `f64 = 0.0` | (m/V) m^2 (µm with `binunit` 1) | Cross-term dependence of dwg. | default | none |
| `pdwb` | `pdwb` | `f64 = 0.0` | (m/V^0.5) m^2 (µm with `binunit` 1) | Cross-term dependence of dwb. | default | none |
| `pvoff` | `pvoff` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of voff. | default | none |
| `peta0` | `peta0` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of eta0. | default | none |
| `petab` | `petab` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of etab. | default | none |
| `pdsub` | `pdsub` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of dsub. | default | none |
| `pcit` | `pcit` | `f64 = 0.0` | (F/m^2) m^2 (µm with `binunit` 1) | Cross-term dependence of cit. | default | none |
| `pcdsc` | `pcdsc` | `f64 = 0.0` | (F/m^2) m^2 (µm with `binunit` 1) | Cross-term dependence of cdsc. | default | none |
| `pcdscb` | `pcdscb` | `f64 = 0.0` | (F/(V m^2)) m^2 (µm with `binunit` 1) | Cross-term dependence of cdscb. | default | none |
| `pcdscd` | `pcdscd` | `f64 = 0.0` | (F/(V m^2)) m^2 (µm with `binunit` 1) | Cross-term dependence of cdscd. | default | none |
| `ppclm` | `ppclm` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of pclm. | default | none |
| `ppdiblc1` | `ppdiblc1` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of pdiblc1. | default | none |
| `ppdiblc2` | `ppdiblc2` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of pdiblc2. | default | none |
| `ppdiblcb` | `ppdiblcb` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of pdiblcb. | default | none |
| `pdrout` | `pdrout` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of drout. | default | none |
| `ppvag` | `ppvag` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of pvag. | default | none |
| `pdelta` | `pdelta` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of delta. | default | none |
| `palpha0` | `palpha0` | `f64 = 0.0` | (m/V) m^2 (µm with `binunit` 1) | Cross-term dependence of alpha0. | default | none |
| `pfbjtii` | `pfbjtii` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of fbjtii. | default | none |
| `pabjtii` | `pabjtii` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of abjtii. | default | none |
| `pcbjtii` | `pcbjtii` | `f64 = 0.0` | (m^2/V) m^2 (µm with `binunit` 1) | Cross-term dependence of cbjtii. | default | none |
| `pebjtii` | `pebjtii` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of ebjtii. | default | none |
| `pmbjtii` | `pmbjtii` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of mbjtii. | default | none |
| `pvbci` | `pvbci` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of vbci. | default | none |
| `pbeta0` | `pbeta0` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of beta0. | default | none |
| `pbeta1` | `pbeta1` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of beta1. | default | none |
| `pbeta2` | `pbeta2` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of beta2. | default | none |
| `pvdsatii0` | `pvdsatii0` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of vdsatii0. | default | none |
| `plii` | `plii` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of lii. | default | none |
| `pesatii` | `pesatii` | `f64 = 0.0` | (V/m) m^2 (µm with `binunit` 1) | Cross-term dependence of esatii. | default | none |
| `psii0` | `psii0` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of sii0. | default | none |
| `psii1` | `psii1` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of sii1. | default | none |
| `psii2` | `psii2` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of sii2. | default | none |
| `psiid` | `psiid` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of siid. | default | none |
| `pagidl` | `pagidl` | `f64 = 0.0` | (1/Ω) m^2 (µm with `binunit` 1) | Cross-term dependence of agidl. | default | none |
| `pbgidl` | `pbgidl` | `f64 = 0.0` | (V/m) m^2 (µm with `binunit` 1) | Cross-term dependence of bgidl. | default | none |
| `pcgidl` | `pcgidl` | `f64 = 0.0` | V^3 m^2 (µm with `binunit` 1) | Cross-term dependence of cgidl. | default | none |
| `pegidl` | `pegidl` | `Option<f64>` | V m^2 (µm with `binunit` 1) | Cross-term dependence of egidl. | option | none |
| `prgidl` | `prgidl` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of rgidl. | default | none |
| `pkgidl` | `pkgidl` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of kgidl. | default | none |
| `pfgidl` | `pfgidl` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of fgidl. | default | none |
| `pagisl` | `pagisl` | `f64 = 0.0` | (1/Ω) m^2 (µm with `binunit` 1) | Cross-term dependence of agisl. | default | none |
| `pbgisl` | `pbgisl` | `f64 = 0.0` | (V/m) m^2 (µm with `binunit` 1) | Cross-term dependence of bgisl. | default | none |
| `pcgisl` | `pcgisl` | `f64 = 0.0` | V^3 m^2 (µm with `binunit` 1) | Cross-term dependence of cgisl. | default | none |
| `pegisl` | `pegisl` | `Option<f64>` | V m^2 (µm with `binunit` 1) | Cross-term dependence of egisl. | computed | none |
| `prgisl` | `prgisl` | `f64 = 0.0` | (1/V) m^2 (µm with `binunit` 1) | Cross-term dependence of rgisl. | default | none |
| `pkgisl` | `pkgisl` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of kgisl. | default | none |
| `pfgisl` | `pfgisl` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of fgisl. | default | none |
| `pntun` | `pntun` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of ntun. | default | none |
| `pntund` | `pntund` | `Option<f64>` | m^2 (µm with `binunit` 1) | Cross-term dependence of ntund. | computed | none |
| `pndiode` | `pndiode` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of ndiode. | default | none |
| `pndioded` | `pndioded` | `Option<f64>` | m^2 (µm with `binunit` 1) | Cross-term dependence of ndiode. | computed | none |
| `pnrecf0` | `pnrecf0` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of nrecf0. | default | none |
| `pnrecf0d` | `pnrecf0d` | `Option<f64>` | m^2 (µm with `binunit` 1) | Cross-term dependence of nrecf0. | computed | none |
| `pnrecr0` | `pnrecr0` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of nrecr0. | default | none |
| `pnrecr0d` | `pnrecr0d` | `Option<f64>` | m^2 (µm with `binunit` 1) | Cross-term dependence of nrecr0. | computed | none |
| `pisbjt` | `pisbjt` | `f64 = 0.0` | (A/m^2) m^2 (µm with `binunit` 1) | Cross-term dependence of isbjt. | default | none |
| `pidbjt` | `pidbjt` | `Option<f64>` | (A/m^2) m^2 (µm with `binunit` 1) | Cross-term dependence of idbjt. | computed | none |
| `pisdif` | `pisdif` | `f64 = 0.0` | (A/m^2) m^2 (µm with `binunit` 1) | Cross-term dependence of isdif. | default | none |
| `piddif` | `piddif` | `Option<f64>` | (A/m^2) m^2 (µm with `binunit` 1) | Cross-term dependence of iddif. | computed | none |
| `pisrec` | `pisrec` | `f64 = 0.0` | (A/m^2) m^2 (µm with `binunit` 1) | Cross-term dependence of isrec. | default | none |
| `pidrec` | `pidrec` | `Option<f64>` | (A/m^2) m^2 (µm with `binunit` 1) | Cross-term dependence of idrec. | computed | none |
| `pistun` | `pistun` | `f64 = 0.0` | (A/m^2) m^2 (µm with `binunit` 1) | Cross-term dependence of istun. | default | none |
| `pidtun` | `pidtun` | `Option<f64>` | (A/m^2) m^2 (µm with `binunit` 1) | Cross-term dependence of idtun. | computed | none |
| `pvrec0` | `pvrec0` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of vrec0. | default | none |
| `pvrec0d` | `pvrec0d` | `Option<f64>` | V m^2 (µm with `binunit` 1) | Cross-term dependence of vrec0d. | computed | none |
| `pvtun0` | `pvtun0` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of vtun0. | default | none |
| `pvtun0d` | `pvtun0d` | `Option<f64>` | V m^2 (µm with `binunit` 1) | Cross-term dependence of vtun0d. | computed | none |
| `pnbjt` | `pnbjt` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of nbjt. | default | none |
| `plbjt0` | `plbjt0` | `f64 = 0.0` | m m^2 (µm with `binunit` 1) | Cross-term dependence of lbjt0. | default | none |
| `pvabjt` | `pvabjt` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of vabjt. | default | none |
| `paely` | `paely` | `f64 = 0.0` | (V/m) m^2 (µm with `binunit` 1) | Cross-term dependence of aely. | default | none |
| `pahli` | `pahli` | `f64 = 0.0` | — | X-term dependence of ahli. | default | none |
| `pahlid` | `pahlid` | `Option<f64>` | — | X-term dependence of ahlid. | computed | none |
| `pvsdfb` | `pvsdfb` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of vsdfb. | default | none |
| `pvsdth` | `pvsdth` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of vsdth. | default | none |
| `pdelvt` | `pdelvt` | `f64 = 0.0` | V m^2 (µm with `binunit` 1) | Cross-term dependence of delvt. | default | none |
| `pacde` | `pacde` | `f64 = 0.0` | (m/V) m^2 (µm with `binunit` 1) | Cross-term dependence of acde. | default | none |
| `pmoin` | `pmoin` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of moin. | default | none |
| `pnoff` | `pnoff` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of noff. | default | none |
| `pxrcrg1` | `pxrcrg1` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of xrcrg1. | default | none |
| `pxrcrg2` | `pxrcrg2` | `f64 = 0.0` | m^2 (µm with `binunit` 1) | Cross-term dependence of xrcrg2. | default | none |
| `nlx` | `nlx` | `Option<f64>` | m | Lateral non-uniform doping effect. | option | none |
| `lnlx` | `lnlx` | `Option<f64>` | m m (µm with `binunit` 1) | Length dependence of nlx. | option | none |
| `wnlx` | `wnlx` | `Option<f64>` | m m (µm with `binunit` 1) | Width dependence of nlx. | option | none |
| `pnlx` | `pnlx` | `Option<f64>` | m m^2 (µm with `binunit` 1) | Cross-term dependence of nlx. | option | none |
| `ngidl` | `ngidl` | `Option<f64>` | V | GIDL first parameter. | option | none |
| `lngidl` | `lngidl` | `Option<f64>` | V m (µm with `binunit` 1) | Length dependence of ngidl. | option | none |
| `wngidl` | `wngidl` | `Option<f64>` | V m (µm with `binunit` 1) | Width dependence of ngidl. | option | none |
| `pngidl` | `pngidl` | `Option<f64>` | V m^2 (µm with `binunit` 1) | Cross-term dependence of ngidl. | option | none |
| `vgs_max` | `vgs_max` | `f64 = 1e99` | V | Maximum voltage G-S branch. | default | none |
| `vgd_max` | `vgd_max` | `f64 = 1e99` | V | Maximum voltage G-D branch. | default | none |
| `vgb_max` | `vgb_max` | `Option<f64>` | V | Maximum voltage G-B branch. | option | none |
| `vds_max` | `vds_max` | `f64 = 1e99` | V | Maximum voltage D-S branch. | default | none |
| `vbs_max` | `vbs_max` | `Option<f64>` | V | Maximum voltage B-S branch. | option | none |
| `vbd_max` | `vbd_max` | `f64 = 1e99` | V | Maximum voltage B-D branch. | default | none |
| `vgsr_max` | `vgsr_max` | `Option<f64>` | V | Maximum voltage G-S branch. | option | none |
| `vgdr_max` | `vgdr_max` | `Option<f64>` | V | Maximum voltage G-D branch. | option | none |
| `vgbr_max` | `vgbr_max` | `Option<f64>` | V | Maximum voltage G-B branch. | option | none |
| `vbsr_max` | `vbsr_max` | `Option<f64>` | V | Maximum voltage B-S branch. | option | none |
| `vbdr_max` | `vbdr_max` | `Option<f64>` | V | Maximum voltage B-D branch. | option | none |
| `ic` | `ic` | `[Option<f64>; 5] = [None, None, None, None, None]` | V | Initial voltages, in ngspice's order: the D-S, G-S, B-S, E-S, P-S node differences. Each given element holds its branch in the operating point of a transient (section 16 H7); one left out holds nothing. In ngspice a card of k values gives the k-th element alone, because each case of `b4soipar.c` ends in `break` (deviations.md B4SOI-5). | option, element by element | none |
| `body` | — | `SoiBody = SoiBody::Floating` | — | How the body is reached, bound by the variant module: `Floating` (four terminals, `bodyMod` 0), `Contact` (the contact `p`; `bodyMod` 2 with `rbody` and `rbsh` zero, else 1), `Node` (`p` and `b` both terminals, `bodyMod` 1). A param of the private `...Device` module only. | structural | none |
| `thermal_port` | — | `bool = false` | — | Whether `t` is a terminal (the `...SelfHeating` variants) or the module's own temperature node, bound by the variant module. A param of the private `...Device` module only. | structural | none |
| `vbsusr_evaluation` | — | `bool = false` | — | Whether the placement is the evaluation of the device at vbs = `vbsusr` that ngspice makes with every other voltage of the operating point: the load after an operating point, whose values it reports, and the first load of a transient, whose charges are the first step's history (`b4soild.c` 506-575, `b3soipdld.c` 305-348). Bound only by the private module's own placement `vbsusr_load`, made when `vbsusr` is given; that placement contributes nothing. A param of the private `...Device` module only. | structural | none |

### The terminal lists of `Bsim4Soi`

Each list of terminals ngspice accepts is a module (design 3.1 rule 4). Every module below has the params of the table above, row for row, except the structural rows (`body`, `body_port`, `substrate_port`, `thermal_port`), which it binds; it places the private device module with the terminals it lacks as its own internal nodes. `t` is of the nature `Thermal`; the others are `Electrical`.

| Module | Terminals | ngspice's node list |
| --- | --- | --- |
| `Bsim4Soi` | `d, g, s, e` | four nodes: the body floats (`Floating`), `t` is the module's own temperature node |
| `Bsim4SoiBodyContact` | `d, g, s, e, p` | five nodes: the body contact `p` (`Contact`) |
| `Bsim4SoiBodyNode` | `d, g, s, e, p, b` | six nodes: the contact `p` and the body `b` (`Node`) |
| `Bsim4SoiSelfHeating` | `d, g, s, e, t` | four nodes and the temperature node (`tnodeout`): the body floats |
| `Bsim4SoiBodyContactSelfHeating` | `d, g, s, e, p, t` | five nodes and the temperature node |
| `Bsim4SoiBodyNodeSelfHeating` | `d, g, s, e, p, b, t` | six nodes and the temperature node |

## Ngspice parameters with no param

| ngspice | Device | Row of design section 3.9 |
| --- | --- | --- |
| `ic` (the vector of initial conditions) | soi3 | `ic-vector`: the scalar params `icvds`, `icvgfs`, `icvgbs`, `icvbs` |
| `nsoi`, `psoi` | soi3 | `type-keyword`: the param `polarity` |
| `sens_*` | soi3 | `sens` |
| `version` | bsim3soi_pd | `level-version`: the module |
| `nmos`, `pmos` | bsim3soi_pd | `type-keyword`: the param `polarity` |
| `sens_*` | bsim3soi_pd | `sens` |
| `version` | bsim3soi_fd | `level-version`: the module |
| `nmos`, `pmos` | bsim3soi_fd | `type-keyword`: the param `polarity` |
| `sens_*` | bsim3soi_fd | `sens` |
| `version` | bsim3soi_dd | `level-version`: the module |
| `nmos`, `pmos` | bsim3soi_dd | `type-keyword`: the param `polarity` |
| `sens_*` | bsim3soi_dd | `sens` |
| `version` | bsimsoi | `level-version`: the module |
| `nmos`, `pmos` | bsimsoi | `type-keyword`: the param `polarity` |
| `sens_*` | bsimsoi | `sens` |
| `tnodeout` | bsim3soi_pd | `thermal-flag`: the `...SelfHeating` modules: the flag says the last node is the temperature node, which is the variant module's port `t` |
| `ddmod` | bsim3soi_pd | `table-only`: not settable: the table of `b3soipd.c` 148 names it but `b3soipdmpar.c` has no case for it, so ngspice refuses it on a card |
| `tnodeout` | bsimsoi | `thermal-flag`: the `...SelfHeating` modules: the flag says the last node is the temperature node, which is the variant module's port `t` |

## Decisions taken

1. **A real whose default is a constant and whose given-ness the setup does not read is `f64 = default`** (design 3.4 rule 1). **A real whose "given" flag the setup reads, whose default ngspice computes, or that has no default is `Option<f64>`** (rules 2 to 4): BSIMSOI's `vth0` is 0.7 V or -0.7 V by the polarity, and its `k1`, `k2`, `vbx`, `gamma1` are computed from the doping when left out (`b4soitemp.c`), so none is a constant; the model task narrows an `Option` to `f64` where the read changes no value, and writes that in its notes.
2. **Selectors and counts are `i32`**, with the range the model accepts written by the model task as a `where` (design 3.3); flags are `bool`.
3. **`polarity`** is the enum of ngspice's type keywords, default the first (the n-type); ngspice has no default, the model card always names one (spec 22.13 rule 9).
4. **`tnom`** is `f64 = 27.0` degrees Celsius, ngspice's built-in nominal temperature (design 3.4 rule 6); `temp` and `dtemp` are as in the passive page (design 3.7 rule 1); `m` is `Option<f64>`, left out `multiplicity()`, else 1 (rule 4).
5. **`ic` and its vectors** are the scalar params `icvds`, `icvgfs`, `icvgbs`, `icvbs` of the table: given, the branch is held at the value in the operating point of a transient (section 16 H7).
6. **The `where` column is `none` where ngspice's setup and temperature functions return no error for the parameter**; the model task adds the `where`s of the errors it finds when it reads the setup (design 3.5 rule 1) and lists them in its notes.
7. **Units** come from ngspice's manual and the load function: where ngspice's parameter table gives no description, the row says so and the unit is the one the quantity has in the equation that reads it.
8. **`ic`** of `bsim3soi_pd`, `bsim3soi_fd`, `bsim3soi_dd`, `bsimsoi` is the param `ic: [Option<f64>; N]`, each element `None` left out, under ngspice's own name, its elements in ngspice's order (ngspice's table has no scalar initial condition for them; design 3.9 `ic-vector`, ruling 2026-12-22): each given element holds its branch in the operating point of a transient (section 16 H7), so a card that gives a part of the vector is written as it is.
9. **The terminal lists are modules, and the equations are written once** (T128, 2026-12-22). ngspice accepts four to seven nodes on a BSIMSOI instance (`inp2m.c` `model_numnodes`) and reads their number to set `bodyMod` (`b4soiset.c` 2262-2366, `b3soipdset.c` 1171-1262): four nodes float the body, five tie it through the contact `p` (ideally when `rbody` and `rbsh` are zero), six make the body `b` a terminal too, and `tnodeout` makes the last node the temperature node. A carrier port is never optional (spec 8.1.8), so each list is a public module (six per BSIMSOI device, the table under each section). The equations are written once, in a private module per device with every terminal (`...Device(d, g, s, e, p, b, t)`; BSIMSOI and B3SOIPD add the internal nodes of their load, `drain`, `source` and, for BSIMSOI, `gate`, `midgate`, `dbody`, `sbody`, which the public module declares), which takes the structural params `body: SoiBody` and `thermal_port: bool`; each public module declares the device's params (the rows of the table, generated from the private module's block by `tools/variants.py`, so the two cannot drift) and places the private module with the terminals it lacks as internal nodes. Sharing by functions alone (design 3.1 rule 4) cannot share an `analog` block with `ddt`, `limit` and noise; placing the one module is the form that does.
10. **`SoiBody`** is the enum of `std::spice::soi::terminals` (`Floating`, `Contact`, `Node`): ngspice's `bodyMod` as the node count sets it. With BSIMSOI's `soimod` 2 (ideal full depletion) ngspice removes the body (`bNode = pNode = 0`): the module grounds its internal body and leaves the terminals `p` and `b` without contribution.
11. **The temperature node** exists when ngspice creates it: BSIMSOI with `shmod` 1 and `rth0` not zero, BSIM3SOI likewise with its `shmod`; `Soi3` always has its thermal network. A module without the terminal `t` keeps the node as its own; with the terminal and no self-heating, the terminal gets no contribution.
12. **`polarity`** of the BSIM SOI models is `MosfetPolarity` of `std::spice::mosfet` (the keywords `nmos`, `pmos`); `Soi3`'s is `Soi3Polarity` (`nsoi`, `psoi`).
13. **Units of the binned params** (`l<name>`, `w<name>`, `p<name>`): the unit of `<name>` times m (m^2 for `p`), and times µm (µm^2) when `binunit` is 1, ngspice's default for the BSIMSOI models (`b4soitemp.c` 328-336). The units of the other rows come from the BSIM3SOI 2.x and BSIMSOI 4.4 manuals and, where a manual gives none, from the equation that reads the name; `u0` above 1 is read in cm^2/(V s), as `b4soitemp.c` converts it.
14. **The temperature params are those of the ngspice model** (spec §22.13 rule 10, read model by model; note 4 above is the passive page's): `Soi3` has `temp` and `tnom` and no `dtemp` (`soi3.c` 54, 188), and ignores `temp` while it heats itself (`rt` not zero, `soi3temp.c`); `Bsim3SoiPd`, `Bsim3SoiFd` and `Bsim3SoiDd` have `tnom` only (`b3soipd.c` 126, `b3soifd.c` 108, `b3soidd.c` 108: ngspice refuses `temp` on the instance, measured on B3SOIPD) and run at the run's temperature, `device_kelvin(None, 0.0)`; `Bsim4Soi` likewise has `tnom` only.
15. **`vtho` is not a name**: the parameter tables of `b3soipd.c` 116, `b3soifd.c` 98 and `b3soidd.c` 98 list it as ngspice's redundant spelling of `vth0` (`IOPR`), and a redundant entry is not a name (design §3.2 rule 1): `Bsim3SoiPd`, `Bsim3SoiFd` and `Bsim3SoiDd` take `vth0`.
16. **`ddmod` of `Bsim3SoiPd` is not a param**: the parameter table of `b3soipd.c` names it but `b3soipdmpar.c` has no case for it, so a card that sets it is refused by ngspice itself.
17. **Selectors** (`capmod`, `mobmod`, `soimod`, `rgatemod`, `rbodymod`, `igbmod`, `igcmod`, `shmod`, `fnoimod`, `tnoimod`, `binunit`, `paramchk`, ...) are `i32` with ngspice's default; the BSIMSOI setups replace a value out of range by the default and warn (`b4soiset.c` 155-212), so they take no `where` and the module makes the same replacement (design 3.5 rule 2). `paramchk`, `debug` and the like change no equation and are params all the same (every settable parameter is one).
18. **`vbsusr` is a second placement of the private module** (spice-models fix round sm-f r2, 2026-12-22). With `vbsusr` given, ngspice evaluates BSIMSOI and B3SOIPD a second time at vbs = `vbsusr`, every other voltage that of the operating point, the internal nodes included: the load after an operating point, whose values it reports (`dcop.c` 87, 113), and the first iteration of a transient, whose charges become the first step's history (`b4soild.c` 545-575, 9797-9815; `b3soipdld.c` 327-348, 3779-3790). The private module places itself once more under a generation `if` on whether `vbsusr` is given (`vbsusr_load`, with the structural param `vbsusr_evaluation`), on its own nodes, its body on a node held at the source plus `vbsusr`; that placement contributes nothing. The device reads its charges as the arguments of its `ddt`s at the operating point (`is_static()`) and reports its values at an operating point (`is_operating_point()`, SC28), through `vbsusr_load.analog.<name>` (SC29). The internal nodes are therefore terminals of the private module, so that the two placements share them.

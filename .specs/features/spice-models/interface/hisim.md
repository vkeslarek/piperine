# Interface page: hisim (`std::spice::hisim`)

The page of the family `hisim`: one section per module, one row per param. Written by T137 from design 3, `interface-review.md`, `models/hisim.md` and `models/parameters.tsv`, and the ngspice-47 setup, temperature and parameter files of each device, by `tools/interface.py` (the rules it applies are the list under "Decisions taken"). Columns as in `passive.md`: *Param* is the MSL name, *ngspice* the ngspice name, *Unit* is `—` for a pure number.

## `Hisim2(d, g, s, b)`

ngspice: element `M`, `.model ... nmos|pmos level=68` (`hisim2/`). HiSIM 2.8.0: the surface potentials solved by ngspice's own iteration, the drain, substrate, GIDL and gate currents, the junctions, the charges with NQS and the noise with induced gate noise; the `co...` selectors switch the parts. Four terminals only.

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `polarity` | `nmos`, `pmos` | `MosfetPolarity = MosfetPolarity::Nmos` | — | The type keyword of the model card: `nmos`, `pmos`. | default (ngspice has no default: the card names one) | none |
| `l` | `l` | `f64 = 5e-06` | m | Length. | default | none |
| `w` | `w` | `f64 = 5e-06` | m | Width. | default | none |
| `ad` | `ad` | `f64 = 0.0` | m^2 | Drain area. | default | none |
| `as_` | `as` | `f64 = 0.0` | m^2 | Source area. | default | none |
| `pd` | `pd` | `f64 = 0.0` | m | Drain perimeter. | default | none |
| `ps` | `ps` | `f64 = 0.0` | m | Source perimeter. | default | none |
| `nrd` | `nrd` | `f64 = 0.0` | — | Number of squares in drain. | default | none |
| `nrs` | `nrs` | `f64 = 0.0` | — | Number of squares in source. | default | none |
| `temp` | `temp` | `Option<f64>` | °C | Instance temperature, in degrees Celsius (spec 22.13 rule 10): ngspice's table says [K], but `hsm2set.c` 1010 adds 273.15 to it; read only when given (`hsm2temp.c` 539-544), else the circuit temperature plus `dtemp`. | option | none |
| `dtemp` | `dtemp` | `f64 = 0.0` | K | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `off` | `off` | `bool = false` | — | Device is initially off. | flag | none |
| `corbnet` | `corbnet` | `i32 = 0` | — | Activate body resistance (1) or not (0). | default (the instance value overrides the model's, one param: design 3.2 rule 3) | none |
| `rbpb` | `rbpb` | `f64 = 50.0` | Ω | No description in ngspice's parameter table; the quantity the load function reads under this name. | default (`hsm2set.c` 445-449 sets the model's 50.0 when not given; the instance value overrides the model's, `hsm2set.c` 854-858, one param: design 3.2 rule 3) | none |
| `rbpd` | `rbpd` | `f64 = 50.0` | Ω | No description in ngspice's parameter table; the quantity the load function reads under this name. | default (`hsm2set.c` 445-449 sets the model's 50.0 when not given; the instance value overrides the model's, `hsm2set.c` 854-858, one param: design 3.2 rule 3) | none |
| `rbps` | `rbps` | `f64 = 50.0` | Ω | No description in ngspice's parameter table; the quantity the load function reads under this name. | default (`hsm2set.c` 445-449 sets the model's 50.0 when not given; the instance value overrides the model's, `hsm2set.c` 854-858, one param: design 3.2 rule 3) | none |
| `rbdb` | `rbdb` | `f64 = 50.0` | Ω | No description in ngspice's parameter table; the quantity the load function reads under this name. | default (`hsm2set.c` 445-449 sets the model's 50.0 when not given; the instance value overrides the model's, `hsm2set.c` 854-858, one param: design 3.2 rule 3) | none |
| `rbsb` | `rbsb` | `f64 = 50.0` | Ω | No description in ngspice's parameter table; the quantity the load function reads under this name. | default (`hsm2set.c` 445-449 sets the model's 50.0 when not given; the instance value overrides the model's, `hsm2set.c` 854-858, one param: design 3.2 rule 3) | none |
| `corg` | `corg` | `i32 = 0` | — | Activate gate resistance (1) or not (0). | default (the instance value overrides the model's, one param: design 3.2 rule 3) | none |
| `ngcon` | `ngcon` | `f64 = 1.0` | — | Number of gate contacts. | default | none |
| `xgw` | `xgw` | `f64 = 0.0` | m | Distance from gate contact to channel edge. | default | none |
| `xgl` | `xgl` | `f64 = 0.0` | m | Offset of gate length due to variation in patterning. | default | none |
| `nf` | `nf` | `f64 = 1.0` | — | Number of fingers. | default | none |
| `sa` | `sa` | `f64 = 0.0` | m | Distance from STI edge to Gate edge [m]. | default | none |
| `sb` | `sb` | `f64 = 0.0` | m | Distance from STI edge to Gate edge [m]. | default | none |
| `sd` | `sd` | `f64 = 0.0` | m | Distance from Gate edge to Gate edge [m]. | default | none |
| `nsubcdfm` | `nsubcdfm` | `Option<f64>` | 1/cm^3 | Constant part of Nsub for DFM [1/cm^3]. | option | none |
| `mphdfm` | `mphdfm` | `f64 = -0.3` | — | NSUBCDFM dependence of phonon scattering for DFM. | default (`hsm2set.c` 454 sets the model's -0.3 when not given; the instance value overrides the model's, `hsm2set.c` 868, one param: design 3.2 rule 3) | none |
| `m` | `m` | `Option<f64>` | - | Multiplication factor [-]. | option | none |
| `sca` | `sca` | `f64 = 0.0` | — | WPE sca. | default | none |
| `scb` | `scb` | `f64 = 0.0` | — | WPE scb. | default | none |
| `scc` | `scc` | `f64 = 0.0` | — | WPE scc. | default | none |
| `info` | `info` | `i32 = 0` | — | Information level (for debug, etc.). | default | none |
| `noise` | `noise` | `i32 = 1` | — | Noise model selector. | default (`hsm2set.c` 130 sets it to 1 whatever the card says: it changes nothing) | none |
| `show` | `show` | `i32 = 0` | — | Show physical value. | default (ngspice zero-allocates the model; `hsm2ld.c` 117 prints the physical values for the values it names: no equation reads it) | none |
| `corsrd` | `corsrd` | `i32 = 0` | — | Solve equations accounting Rs and Rd. | default | none |
| `coiprv` | `coiprv` | `i32 = 1` | — | Use ids_prv as initial guess of Ids (internal flag). | default | none |
| `copprv` | `copprv` | `i32 = 1` | — | Use ps{0/l}_prv as initial guess of Ps{0/l} (internal flag). | default (`hsm2set.c` 149; with `codep` 1 the setup sets it to 0 whether given or not, 524 and 782-785, so its given-ness changes nothing) | none |
| `coadov` | `coadov` | `i32 = 1` | — | Add overlap to intrisic. | default | none |
| `coisub` | `coisub` | `i32 = 0` | — | Calculate isub. | default | none |
| `coiigs` | `coiigs` | `i32 = 0` | — | Calculate igate. | default | none |
| `cogidl` | `cogidl` | `i32 = 0` | — | Calculate igidl. | default | none |
| `coovlp` | `coovlp` | `i32 = 1` | — | Calculate overlap charge. | default | none |
| `coflick` | `coflick` | `i32 = 0` | — | Calculate 1/f noise. | default | none |
| `coisti` | `coisti` | `i32 = 0` | — | Calculate STI. | default | none |
| `conqs` | `conqs` | `i32 = 0` | — | Calculate in nqs mode or qs mode. | default | none |
| `cothrml` | `cothrml` | `i32 = 0` | — | Calculate thermal noise. | default | none |
| `coign` | `coign` | `i32 = 0` | — | Calculate induced gate noise. | default | none |
| `codfm` | `codfm` | `i32 = 0` | — | Calculation of model for DFM. | default | none |
| `corecip` | `corecip` | `i32 = 1` | — | Capacitance reciprocity takes first priority. | default (`hsm2set.c` 166; with `codep` 1 the setup sets it to 0 whether given or not, 523 and 778-781, so its given-ness changes nothing) | none |
| `coqy` | `coqy` | `i32 = 0` | — | Calculate lateral-field-induced charge/capacitance. | default | none |
| `coqovsm` | `coqovsm` | `i32 = 1` | — | Select smoothing method of Qover. | default | none |
| `coerrrep` | `coerrrep` | `i32 = 1` | — | Selector for error report. | default | none |
| `codep` | `codep` | `i32 = 0` | — | Selector for depletion device. | default | none |
| `coddlt` | `coddlt` | `i32 = 1` | — | Selector for ddlt model. | default | none |
| `vmax` | `vmax` | `f64 = 10000000.0` | cm/s | Saturation velocity [cm/s]. | default | none |
| `bgtmp1` | `bgtmp1` | `f64 = 9.025e-05` | V/K | First order temp. coeff. for band gap [V/K]. | default | none |
| `bgtmp2` | `bgtmp2` | `f64 = 1e-07` | V/K^2 | Second order temp. coeff. for band gap [V/K^2]. | default | none |
| `eg0` | `eg0` | `f64 = 1.1785` | eV | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `tox` | `tox` | `f64 = 3e-09` | m | Oxide thickness [m]. | default | none |
| `xld` | `xld` | `f64 = 0.0` | m | Lateral diffusion of S/D under the gate [m]. | default | none |
| `lover` | `lover` | `f64 = 3e-08` | m | Overlap length. | default | none |
| `ddltmax` | `ddltmax` | `f64 = 10.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `ddltslp` | `ddltslp` | `Option<f64>` | 1/μm | No description in ngspice's parameter table; the quantity the load function reads under this name. | option | none |
| `ddltict` | `ddltict` | `Option<f64>` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | option | none |
| `vfbover` | `vfbover` | `f64 = 0.0` | V | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `nover` | `nover` | `f64 = 1e19` | 1/cm^3 | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `xwd` | `xwd` | `f64 = 0.0` | m | Lateral diffusion along the width dir. [m]. | default | none |
| `xl` | `xl` | `f64 = 0.0` | m | Gate length offset due to mask/etch effect [m]. | default | none |
| `xw` | `xw` | `f64 = 0.0` | m | Gate width offset due to mask/etch effect [m]. | default | none |
| `saref` | `saref` | `f64 = 1e-06` | m | Reference distance from STI edge to Gate edge [m]. | default | none |
| `sbref` | `sbref` | `f64 = 1e-06` | m | Reference distance from STI edge to Gate edge [m]. | default | none |
| `ll` | `ll` | `f64 = 0.0` | — | Gate length parameter. | default | none |
| `lld` | `lld` | `f64 = 0.0` | m | Gate length parameter. | default | none |
| `lln` | `lln` | `f64 = 0.0` | — | Gate length parameter. | default | none |
| `wl` | `wl` | `f64 = 0.0` | — | Gate width parameter. | default | none |
| `wl1` | `wl1` | `f64 = 0.0` | — | Gate width parameter. | default | none |
| `wl1p` | `wl1p` | `f64 = 1.0` | — | Gate width parameter. | default | none |
| `wl2` | `wl2` | `f64 = 0.0` | — | Gate width parameter. | default | none |
| `wl2p` | `wl2p` | `f64 = 1.0` | — | Gate width parameter. | default | none |
| `wld` | `wld` | `f64 = 0.0` | m | Gate width parameter. | default | none |
| `wln` | `wln` | `f64 = 0.0` | — | Gate width parameter. | default | none |
| `xqy` | `xqy` | `f64 = 1e-08` | m | [m]. | default | none |
| `xqy1` | `xqy1` | `f64 = 0.0` | F m^{XQY2} | [F m^{XQY2}]. | default | none |
| `xqy2` | `xqy2` | `f64 = 2.0` | - | [-]. | default | none |
| `qyrat` | `qyrat` | `f64 = 0.5` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rs` | `rs` | `f64 = 0.0` | ohm m | Source contact resistance [ohm m]. | default | none |
| `rd` | `rd` | `f64 = 0.0` | ohm m | Drain contact resistance [ohm m]. | default | none |
| `rsh` | `rsh` | `f64 = 0.0` | ohm | Source/drain diffusion sheet resistance [ohm]. | default | none |
| `rshg` | `rshg` | `f64 = 0.0` | Ω/□ | Gate-elecrode sheet resistance. | default | none |
| `vfbc` | `vfbc` | `Option<f64>` | V | Constant part of Vfb [V]. | option | none |
| `vbi` | `vbi` | `f64 = 1.1` | V | Built-in potential [V]. | default | none |
| `nsubc` | `nsubc` | `Option<f64>` | 1/cm^3 | Constant part of Nsub [1/cm^3]. | option | none |
| `vfbcl` | `vfbcl` | `f64 = 0.0` | um | Gate-length dependence of VFBC [um]. | default | none |
| `vfbclp` | `vfbclp` | `f64 = 1.0` | - | Gate-length dependence of VFBC [-]. | default | none |
| `parl2` | `parl2` | `f64 = 1e-08` | m | Under diffusion [m]. | default | none |
| `lp` | `lp` | `Option<f64>` | m | Length of pocket potential [m]. | option | none |
| `nsubp` | `nsubp` | `Option<f64>` | 1/cm^3 | [1/cm^3]. | option | none |
| `nsubpl` | `nsubpl` | `f64 = 0.001` | μm | Gate-length dependence of NSUBP. | default | none |
| `nsubpfac` | `nsubpfac` | `f64 = 1.0` | — | Gate-length dependence of NSUBP. | default | none |
| `nsubpdlt` | `nsubpdlt` | `f64 = 0.01` | - | Delta for nsubp smoothing [-]. | default | none |
| `nsubpw` | `nsubpw` | `f64 = 0.0` | — | Pocket implant parameter. | default | none |
| `nsubpwp` | `nsubpwp` | `f64 = 1.0` | — | Pocket implant parameter. | default | none |
| `scp1` | `scp1` | `f64 = 1.0` | - | Parameter for pocket [-]. | default | none |
| `scp2` | `scp2` | `f64 = 0.0` | 1/V | Parameter for pocket [1/V]. | default | none |
| `scp3` | `scp3` | `f64 = 0.0` | m/V | Parameter for pocket [m/V]. | default | none |
| `sc1` | `sc1` | `f64 = 1.0` | - | Parameter for SCE [-]. | default | none |
| `sc2` | `sc2` | `f64 = 0.0` | 1/V | Parameter for SCE [1/V]. | default | none |
| `sc3` | `sc3` | `f64 = 0.0` | m/V | Parameter for SCE [m/V]. | default | none |
| `sc4` | `sc4` | `f64 = 0.0` | — | Parameter for SCE []. | default | none |
| `pgd1` | `pgd1` | `f64 = 0.0` | V | Parameter for gate-poly depletion [V]. | default | none |
| `pgd2` | `pgd2` | `f64 = 0.3` | V | Parameter for gate-poly depletion [V]. | default | none |
| `pgd4` | `pgd4` | `f64 = 0.0` | - | Parameter for gate-poly depletion [-]. | default | none |
| `ndep` | `ndep` | `f64 = 1.0` | - | Coeff. of Qbm for Eeff [-]. | default | none |
| `ndepl` | `ndepl` | `f64 = 0.0` | - | Coeff. of Qbm for Eeff [-]. | default | none |
| `ndeplp` | `ndeplp` | `f64 = 1.0` | - | Coeff. of Qbm for Eeff [-]. | default | none |
| `ndepw` | `ndepw` | `f64 = 0.0` | - | Coeff. of Qbm for Eeff [-]. | default | none |
| `ndepwp` | `ndepwp` | `f64 = 1.0` | - | Coeff. of Qbm for Eeff [-]. | default | none |
| `ninv` | `ninv` | `f64 = 0.5` | - | Coeff. of Qnm for Eeff [-]. | default | none |
| `ninvd` | `ninvd` | `f64 = 0.0` | 1/V | Modification of Vdse dependence on Eeff [1/V]. | default | none |
| `ninvdl` | `ninvdl` | `f64 = 0.0` | — | LG dependence of NINVD. | default | none |
| `ninvdlp` | `ninvdlp` | `f64 = 1.0` | — | LG dependence of NINVD. | default | none |
| `muecb0` | `muecb0` | `f64 = 1000.0` | cm^2/Vs | Const. part of coulomb scattering [cm^2/Vs]. | default | none |
| `muecb1` | `muecb1` | `f64 = 100.0` | cm^2/Vs | Coeff. for coulomb scattering [cm^2/Vs]. | default | none |
| `mueph0` | `mueph0` | `f64 = 0.3` | - | Power of Eeff for phonon scattering [-]. | default | none |
| `mueph1` | `mueph1` | `Option<f64>` | cm^2/(V s) | No description in ngspice's parameter table; the quantity the load function reads under this name. | option | none |
| `muephw` | `muephw` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `muepwp` | `muepwp` | `f64 = 1.0` | — | Phonon scattering parameter. | default | none |
| `muepwd` | `muepwd` | `f64 = 0.0` | μm | Phonon scattering parameter. | default | none |
| `muephl` | `muephl` | `f64 = 0.0` | — | Phonon scattering parameter. | default | none |
| `mueplp` | `mueplp` | `f64 = 1.0` | — | Phonon scattering parameter. | default | none |
| `muepld` | `muepld` | `f64 = 0.0` | μm | Phonon scattering parameter. | default | none |
| `muephs` | `muephs` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `muepsp` | `muepsp` | `f64 = 1.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `vtmp` | `vtmp` | `f64 = 0.0` | V | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `wvth0` | `wvth0` | `f64 = 0.0` | V μm | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `muesr0` | `muesr0` | `f64 = 2.0` | - | Power of Eeff for S.R. scattering [-]. | default | none |
| `muesr1` | `muesr1` | `Option<f64>` | - | Coeff. for S.R. scattering [-]. | option | none |
| `muesrl` | `muesrl` | `f64 = 0.0` | — | Surface roughness parameter. | default | none |
| `muesrw` | `muesrw` | `f64 = 0.0` | — | Change of surface roughness related mobility. | default | none |
| `mueswp` | `mueswp` | `f64 = 1.0` | — | Change of surface roughness related mobility. | default | none |
| `mueslp` | `mueslp` | `f64 = 1.0` | — | Surface roughness parameter. | default | none |
| `muetmp` | `muetmp` | `f64 = 1.5` | - | Parameter for mobility [-]. | default | none |
| `bb` | `bb` | `Option<f64>` | - | Empirical mobility model coefficient [-]. | option | none |
| `sub1` | `sub1` | `f64 = 10.0` | 1/V | Parameter for Isub [1/V]. | default | none |
| `sub2` | `sub2` | `f64 = 25.0` | V | Parameter for Isub [V]. | default | none |
| `svgs` | `svgs` | `f64 = 0.8` | — | Coefficient for Vg of Psislsat. | default | none |
| `svbs` | `svbs` | `f64 = 0.5` | — | Coefficient for Vbs of Psislsat. | default | none |
| `svbsl` | `svbsl` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `svds` | `svds` | `f64 = 0.8` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `slg` | `slg` | `f64 = 3e-08` | m | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `sub1l` | `sub1l` | `f64 = 0.0025` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `sub2l` | `sub2l` | `f64 = 2e-06` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `svgsl` | `svgsl` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `svgslp` | `svgslp` | `f64 = 1.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `svgswp` | `svgswp` | `f64 = 1.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `svgsw` | `svgsw` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `svbslp` | `svbslp` | `f64 = 1.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `slgl` | `slgl` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `slglp` | `slglp` | `f64 = 1.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `sub1lp` | `sub1lp` | `f64 = 1.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `nsti` | `nsti` | `f64 = 5e17` | 1/cm^3 | Parameter for STI [1/cm^3]. | default | none |
| `wsti` | `wsti` | `f64 = 0.0` | m | Parameter for STI [m]. | default | none |
| `wstil` | `wstil` | `f64 = 0.0` | ? | Parameter for STI [?]. | default | none |
| `wstilp` | `wstilp` | `f64 = 1.0` | ? | Parameter for STI [?]. | default | none |
| `wstiw` | `wstiw` | `f64 = 0.0` | ? | Parameter for STI [?]. | default | none |
| `wstiwp` | `wstiwp` | `f64 = 1.0` | ? | Parameter for STI [?]. | default | none |
| `scsti1` | `scsti1` | `f64 = 0.0` | - | Parameter for STI [-]. | default | none |
| `scsti2` | `scsti2` | `f64 = 0.0` | 1/V | Parameter for STI [1/V]. | default | none |
| `vthsti` | `vthsti` | `f64 = 0.0` | V | Parameter for STI. | default | none |
| `vdsti` | `vdsti` | `f64 = 0.0` | - | Parameter for STI [-]. | default | none |
| `muesti1` | `muesti1` | `f64 = 0.0` | — | STI Stress mobility parameter. | default | none |
| `muesti2` | `muesti2` | `f64 = 0.0` | — | STI Stress mobility parameter. | default | none |
| `muesti3` | `muesti3` | `f64 = 1.0` | — | STI Stress mobility parameter. | default | none |
| `nsubpsti1` | `nsubpsti1` | `f64 = 0.0` | — | STI Stress pocket impla parameter. | default | none |
| `nsubpsti2` | `nsubpsti2` | `f64 = 0.0` | m | STI Stress pocket impla parameter. | default | none |
| `nsubpsti3` | `nsubpsti3` | `f64 = 1.0` | — | STI Stress pocket impla parameter. | default | none |
| `nsubcsti1` | `nsubcsti1` | `f64 = 0.0` | - | STI Stress Parameter for Nsubc [-]. | default | none |
| `nsubcsti2` | `nsubcsti2` | `f64 = 0.0` | - | STI Stress Parameter for Nsubc [-]. | default | none |
| `nsubcsti3` | `nsubcsti3` | `f64 = 1.0` | - | STI Stress Parameter for Nsubc [-]. | default | none |
| `lpext` | `lpext` | `f64 = 1e-50` | m | Pocket extension. | default | none |
| `npext` | `npext` | `f64 = 5e17` | 1/cm^3 | Pocket extension. | default | none |
| `npextw` | `npextw` | `f64 = 0.0` | — | New model parameter NPEXTW. | default | none |
| `npextwp` | `npextwp` | `f64 = 1.0` | — | New model parameter NPEXTWP. | default | none |
| `scp22` | `scp22` | `f64 = 0.0` | V^-1/4 | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `scp21` | `scp21` | `f64 = 0.0` | V | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `bs1` | `bs1` | `f64 = 0.0` | A m/V^2 | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `bs2` | `bs2` | `f64 = 0.9` | V | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `cgso` | `cgso` | `Option<f64>` | F/m | G-S overlap capacitance per unit W [F/m]. | option | none |
| `cgdo` | `cgdo` | `Option<f64>` | F/m | G-D overlap capacitance per unit W [F/m]. | option | none |
| `cgbo` | `cgbo` | `f64 = 0.0` | F/m | G-B overlap capacitance per unit L [F/m]. | default | none |
| `tpoly` | `tpoly` | `f64 = 2e-07` | m | Hight of poly gate [m]. | default | none |
| `js0` | `js0` | `f64 = 5e-07` | A/m^2 | Saturation current density [A/m^2]. | default | none |
| `js0sw` | `js0sw` | `f64 = 0.0` | A/m | Side wall saturation current density [A/m]. | default | none |
| `nj` | `nj` | `f64 = 1.0` | - | Emission coefficient [-]. | default | none |
| `njsw` | `njsw` | `f64 = 1.0` | — | Sidewall emission coefficient. | default | none |
| `xti` | `xti` | `f64 = 2.0` | - | Junction current temparature exponent coefficient [-]. | default | none |
| `cj` | `cj` | `f64 = 0.0005` | F/m^2 | Bottom junction capacitance per unit area at zero bias [F/m^2]. | default | none |
| `cjsw` | `cjsw` | `f64 = 5e-10` | F/m | Source/drain sidewall junction capacitance grading coefficient per unit length at zero bias [F/m]. | default | none |
| `cjswg` | `cjswg` | `f64 = 5e-10` | F/m | Source/drain gate sidewall junction capacitance per unit length at zero bias [F/m]. | default | none |
| `mj` | `mj` | `f64 = 0.5` | — | Bottom junction capacitance grading coefficient. | default | none |
| `mjsw` | `mjsw` | `f64 = 0.33` | — | Source/drain sidewall junction capacitance grading coefficient. | default | none |
| `mjswg` | `mjswg` | `f64 = 0.33` | — | Source/drain gate sidewall junction capacitance grading coefficient. | default | none |
| `pb` | `pb` | `f64 = 1.0` | V | Bottom junction build-in potential [V]. | default | none |
| `pbsw` | `pbsw` | `f64 = 1.0` | V | Source/drain sidewall junction build-in potential [V]. | default | none |
| `pbswg` | `pbswg` | `f64 = 1.0` | V | Source/drain gate sidewall junction build-in potential [V]. | default | none |
| `tcjbd` | `tcjbd` | `f64 = 0.0` | 1/K | Temperature dependence of czbd. | default | none |
| `tcjbs` | `tcjbs` | `f64 = 0.0` | 1/K | Temperature dependence of czbs. | default | none |
| `tcjbdsw` | `tcjbdsw` | `f64 = 0.0` | 1/K | Temperature dependence of czbdsw. | default | none |
| `tcjbssw` | `tcjbssw` | `f64 = 0.0` | 1/K | Temperature dependence of czbssw. | default | none |
| `tcjbdswg` | `tcjbdswg` | `f64 = 0.0` | 1/K | Temperature dependence of czbdswg. | default | none |
| `tcjbsswg` | `tcjbsswg` | `f64 = 0.0` | 1/K | Temperature dependence of czbsswg. | default | none |
| `xti2` | `xti2` | `f64 = 0.0` | - | Temperature coefficient [-]. | default | none |
| `cisb` | `cisb` | `f64 = 0.0` | - | Reverse bias saturation current [-]. | default | none |
| `cvb` | `cvb` | `f64 = 0.0` | - | Bias dependence coefficient of cisb [-]. | default | none |
| `ctemp` | `ctemp` | `f64 = 0.0` | - | Temperature coefficient [-]. | default | none |
| `cisbk` | `cisbk` | `f64 = 0.0` | A | Reverse bias saturation current [A]. | default | none |
| `cvbk` | `cvbk` | `f64 = 0.0` | - | Bias dependence coefficient of cisb [-]. | default | none |
| `divx` | `divx` | `f64 = 0.0` | 1/V | [1/V]. | default | none |
| `clm1` | `clm1` | `f64 = 0.7` | - | Parameter for CLM [-]. | default | none |
| `clm2` | `clm2` | `f64 = 2.0` | 1/m | Parameter for CLM [1/m]. | default | none |
| `clm3` | `clm3` | `f64 = 1.0` | - | Parameter for CLM [-]. | default | none |
| `clm5` | `clm5` | `f64 = 1.0` | - | Parameter for CLM [-]. | default | none |
| `clm6` | `clm6` | `f64 = 0.0` | um^{-clm5} | Parameter for CLM [um^{-clm5}]. | default | none |
| `vover` | `vover` | `f64 = 0.3` | m^{voverp} | Parameter for overshoot [m^{voverp}]. | default | none |
| `voverp` | `voverp` | `f64 = 0.3` | - | Parameter for overshoot [-]. | default | none |
| `vovers` | `vovers` | `f64 = 0.0` | - | Parameter for overshoot [-]. | default | none |
| `voversp` | `voversp` | `f64 = 0.0` | - | Parameter for overshoot [-]. | default | none |
| `wfc` | `wfc` | `f64 = 0.0` | m*F/(cm^2) | Parameter for narrow channel effect [m*F/(cm^2)]. | default | none |
| `nsubcw` | `nsubcw` | `f64 = 0.0` | — | Parameter for narrow channel effect. | default | none |
| `nsubcwp` | `nsubcwp` | `f64 = 1.0` | — | Parameter for narrow channel effect. | default | none |
| `nsubcmax` | `nsubcmax` | `f64 = 5e18` | 1/cm^3 | Parameter for narrow channel effect. | default | none |
| `qme1` | `qme1` | `f64 = 0.0` | mV | Parameter for quantum effect [mV]. | default | none |
| `qme2` | `qme2` | `f64 = 2.0` | V | Parameter for quantum effect [V]. | default | none |
| `qme3` | `qme3` | `f64 = 0.0` | m | Parameter for quantum effect [m]. | default | none |
| `gidl1` | `gidl1` | `f64 = 2.0` | ? | Parameter for GIDL [?]. | default | none |
| `gidl2` | `gidl2` | `f64 = 30000000.0` | ? | Parameter for GIDL [?]. | default | none |
| `gidl3` | `gidl3` | `f64 = 0.9` | ? | Parameter for GIDL [?]. | default | none |
| `gidl4` | `gidl4` | `f64 = 0.0` | ? | Parameter for GIDL [?]. | default | none |
| `gidl5` | `gidl5` | `f64 = 0.2` | ? | Parameter for GIDL [?]. | default | none |
| `gidl6` | `gidl6` | `f64 = 0.0` | - | Parameter for GIDL [-]. | default | none |
| `gidl7` | `gidl7` | `f64 = 1.0` | - | Parameter for GIDL [-]. | default | none |
| `gleak1` | `gleak1` | `f64 = 50.0` | A*V^(-3/2)/C | Parameter for gate current [A*V^(-3/2)/C]. | default | none |
| `gleak2` | `gleak2` | `f64 = 10000000.0` | V^(-1/2)/m | Parameter for gate current [V^(-1/2)/m ]. | default | none |
| `gleak3` | `gleak3` | `f64 = 0.06` | - | Parameter for gate current [-]. | default | none |
| `gleak4` | `gleak4` | `f64 = 4.0` | 1/m | Parameter for gate current [1/m]. | default | none |
| `gleak5` | `gleak5` | `f64 = 7500.0` | V/m | Parameter for gate current [V/m]. | default | none |
| `gleak6` | `gleak6` | `f64 = 0.25` | V | Parameter for gate current [V]. | default | none |
| `gleak7` | `gleak7` | `f64 = 1e-06` | m^2 | Parameter for gate current [m^2]. | default | none |
| `glksd1` | `glksd1` | `f64 = 1e-15` | A*m/V^2 | Parameter for gate current [A*m/V^2]. | default | none |
| `glksd2` | `glksd2` | `f64 = 5000000.0` | 1/(V*m) | Parameter for gate current [1/(V*m)]. | default | none |
| `glksd3` | `glksd3` | `f64 = -5000000.0` | 1/m | Parameter for gate current [1/m]. | default | none |
| `glkb1` | `glkb1` | `f64 = 5e-16` | A/V^2 | Parameter for gate current [A/V^2]. | default | none |
| `glkb2` | `glkb2` | `f64 = 1.0` | m/V | Parameter for gate current [m/V]. | default | none |
| `glkb3` | `glkb3` | `f64 = 0.0` | V | Parameter for gate current [V]. | default | none |
| `egig` | `egig` | `f64 = 0.0` | V | Parameter for gate current [V]. | default | none |
| `igtemp2` | `igtemp2` | `f64 = 0.0` | V*k | Parameter for gate current [V*k]. | default | none |
| `igtemp3` | `igtemp3` | `f64 = 0.0` | V*k^2 | Parameter for gate current [V*k^2]. | default | none |
| `vzadd0` | `vzadd0` | `f64 = 0.02` | V | Vzadd at Vds=0 [V]. | default | none |
| `pzadd0` | `pzadd0` | `f64 = 0.02` | V | Pzadd at Vds=0 [V]. | default | none |
| `nftrp` | `nftrp` | `f64 = 10000000000.0` | 1/(eV cm^3) | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `nfalp` | `nfalp` | `f64 = 1e-19` | cm s | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `falph` | `falph` | `f64 = 1.0` | — | Parameter for 1/f noise. | default | none |
| `cit` | `cit` | `f64 = 0.0` | F/(cm^2) | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `kappa` | `kappa` | `f64 = 3.9` | — | Dielectric constant for high-k stacked gate. | default | none |
| `vdiffj` | `vdiffj` | `f64 = 0.0006` | V | Threshold voltage for S/D junction diode [V]. | default | none |
| `dly1` | `dly1` | `f64 = 1e-10` | - | Parameter for transit time [-]. | default | none |
| `dly2` | `dly2` | `f64 = 0.7` | - | Parameter for transit time [-]. | default | none |
| `dly3` | `dly3` | `f64 = 8e-07` | s/F | Parameter for trandforming bulk charge [s/F]. | default | none |
| `tnom` | `tnom` | `f64 = 27.0` | °C | Nominal temperature, in degrees Celsius (spec 22.13 rule 10): ngspice's table says [K], but `hsm2set.c` 1246 adds 273.15 to it. | default (`hsm2set.c` 439 sets 27 when not given, not the run's nominal temperature) | none |
| `ovslp` | `ovslp` | `f64 = 2.1e-07` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `ovmag` | `ovmag` | `f64 = 0.6` | V | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `gbmin` | `gbmin` | `f64 = 1e-12` | S | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `ibpc1` | `ibpc1` | `f64 = 0.0` | Ω | Parameter for Impact-Ionization Induced Bulk Potential Change. | default | none |
| `ibpc2` | `ibpc2` | `f64 = 0.0` | 1/V | Parameter for Impact-Ionization Induced Bulk Potential Change. | default | none |
| `ptl` | `ptl` | `f64 = 0.0` | 1/V | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `ptp` | `ptp` | `f64 = 3.5` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `pt2` | `pt2` | `f64 = 0.0` | 1/V | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `ptlp` | `ptlp` | `f64 = 1.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `gdl` | `gdl` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `gdlp` | `gdlp` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `gdld` | `gdld` | `f64 = 0.0` | μm | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `pt4` | `pt4` | `f64 = 0.0` | 1/V^2 | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `pt4p` | `pt4p` | `f64 = 1.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `muephl2` | `muephl2` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `mueplp2` | `mueplp2` | `f64 = 1.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `nsubcw2` | `nsubcw2` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `nsubcwp2` | `nsubcwp2` | `f64 = 1.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `muephw2` | `muephw2` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `muepwp2` | `muepwp2` | `f64 = 1.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `web` | `web` | `f64 = 0.0` | m | Description for the model parameter WPE web. | default | none |
| `wec` | `wec` | `f64 = 0.0` | m | Description for the model parameter WPE wec. | default | none |
| `nsubcwpe` | `nsubcwpe` | `f64 = 0.0` | — | Description for the model parameter WPE nsubcwpe. | default | none |
| `npextwpe` | `npextwpe` | `f64 = 0.0` | — | Description for the model parameter WPE npextwpe. | default | none |
| `nsubpwpe` | `nsubpwpe` | `f64 = 0.0` | — | Description for the model parameter WPE nsubpwpe. | default | none |
| `vgsmin` | `vgsmin` | `Option<f64>` | V | Minimal/maximal expected Vgs (NMOS/PMOS) [V]. | computed | none |
| `sc3vbs` | `sc3vbs` | `f64 = 0.0` | V | Vbs value for clamping sc3 [V]. | default | none |
| `byptol` | `byptol` | `f64 = 0.0` | — | BYP_TOL_FACTOR for bypass control. | default | none |
| `muecb0lp` | `muecb0lp` | `f64 = 0.0` | — | L dependence of MUECB0. | default | none |
| `muecb1lp` | `muecb1lp` | `f64 = 0.0` | — | L dependence of MUECB1. | default | none |
| `ndepm` | `ndepm` | `f64 = 1e17` | 1/m^3 | N- layer concentlation of the depletion MOS model. | default | none |
| `ndepml` | `ndepml` | `f64 = 0.0` | — | L dependence of NDEPM. | default | none |
| `ndepmlp` | `ndepmlp` | `f64 = 1.0` | — | L dependence of NDEPM. | default | none |
| `tndep` | `tndep` | `f64 = 2e-07` | m | N- layer depth of the depletion MOS model. | default | none |
| `depleak` | `depleak` | `f64 = 0.5` | — | Leakage current modification parameter for the depletion MOS model. | default | none |
| `depleakl` | `depleakl` | `f64 = 0.0` | — | L dependence of DEPLEAK. | default | none |
| `depleaklp` | `depleaklp` | `f64 = 1.0` | — | L dependence of DEPLEAK. | default | none |
| `depeta` | `depeta` | `f64 = 0.0` | — | Vds dependence of threshold voltage for the depletion MOS model. | default | none |
| `depmue0` | `depmue0` | `f64 = 1000.0` | - | [-]. | default | none |
| `depmue0l` | `depmue0l` | `f64 = 0.0` | - | [-]. | default | none |
| `depmue0lp` | `depmue0lp` | `f64 = 1.0` | - | [-]. | default | none |
| `depmue1` | `depmue1` | `f64 = 0.0` | - | [-]. | default | none |
| `depmue1l` | `depmue1l` | `f64 = 0.0` | - | [-]. | default | none |
| `depmue1lp` | `depmue1lp` | `f64 = 1.0` | - | [-]. | default | none |
| `depmueback0` | `depmueback0` | `f64 = 100.0` | - | [-]. | default | none |
| `depmueback0l` | `depmueback0l` | `f64 = 0.0` | - | [-]. | default | none |
| `depmueback0lp` | `depmueback0lp` | `f64 = 1.0` | - | [-]. | default | none |
| `depmueback1` | `depmueback1` | `f64 = 0.0` | - | [-]. | default | none |
| `depmueback1l` | `depmueback1l` | `f64 = 0.0` | - | [-]. | default | none |
| `depmueback1lp` | `depmueback1lp` | `f64 = 1.0` | - | [-]. | default | none |
| `depmueph0` | `depmueph0` | `f64 = 0.3` | - | [-]. | default | none |
| `depmueph1` | `depmueph1` | `f64 = 5000.0` | - | [-]. | default | none |
| `depvmax` | `depvmax` | `f64 = 30000000.0` | - | [-]. | default | none |
| `depvmaxl` | `depvmaxl` | `f64 = 0.0` | - | [-]. | default | none |
| `depvmaxlp` | `depvmaxlp` | `f64 = 1.0` | - | [-]. | default | none |
| `depvdsef1` | `depvdsef1` | `f64 = 2.0` | - | [-]. | default | none |
| `depvdsef1l` | `depvdsef1l` | `f64 = 0.0` | - | [-]. | default | none |
| `depvdsef1lp` | `depvdsef1lp` | `f64 = 1.0` | - | [-]. | default | none |
| `depvdsef2` | `depvdsef2` | `f64 = 0.5` | - | [-]. | default | none |
| `depvdsef2l` | `depvdsef2l` | `f64 = 0.0` | - | [-]. | default | none |
| `depvdsef2lp` | `depvdsef2lp` | `f64 = 1.0` | - | [-]. | default | none |
| `depbb` | `depbb` | `f64 = 1.0` | - | [-]. | default | none |
| `depmuetmp` | `depmuetmp` | `f64 = 1.5` | - | [-]. | default | none |
| `lmin` | `lmin` | `f64 = 0.0` | m | Minimum length for the model. | default | none |
| `lmax` | `lmax` | `f64 = 1.0` | m | Maximum length for the model. | default | none |
| `wmin` | `wmin` | `f64 = 0.0` | m | Minimum width for the model. | default | none |
| `wmax` | `wmax` | `f64 = 1.0` | m | Maximum width for the model. | default | none |
| `lbinn` | `lbinn` | `f64 = 1.0` | — | L modulation coefficient for binning. | default | none |
| `wbinn` | `wbinn` | `f64 = 1.0` | — | W modulation coefficient for binning. | default | none |
| `lvmax` | `lvmax` | `f64 = 0.0` | (cm/s) µm^lbinn | Length dependence of vmax. | default | none |
| `lbgtmp1` | `lbgtmp1` | `f64 = 0.0` | (V/K) µm^lbinn | Length dependence of bgtmp1. | default | none |
| `lbgtmp2` | `lbgtmp2` | `f64 = 0.0` | (V/K^2) µm^lbinn | Length dependence of bgtmp2. | default | none |
| `leg0` | `leg0` | `f64 = 0.0` | eV µm^lbinn | Length dependence of eg0. | default | none |
| `llover` | `llover` | `f64 = 0.0` | m µm^lbinn | Length dependence of lover. | default | none |
| `lvfbover` | `lvfbover` | `f64 = 0.0` | V µm^lbinn | Length dependence of vfbover. | default | none |
| `lnover` | `lnover` | `f64 = 0.0` | (1/cm^3) µm^lbinn | Length dependence of nover. | default | none |
| `lwl2` | `lwl2` | `f64 = 0.0` | µm^lbinn | Length dependence of wl2. | default | none |
| `lvfbc` | `lvfbc` | `f64 = 0.0` | V µm^lbinn | Length dependence of vfbc. | default | none |
| `lnsubc` | `lnsubc` | `f64 = 0.0` | (1/cm^3) µm^lbinn | Length dependence of nsubc. | default | none |
| `lnsubp` | `lnsubp` | `f64 = 0.0` | (1/cm^3) µm^lbinn | Length dependence of nsubp. | default | none |
| `lscp1` | `lscp1` | `f64 = 0.0` | - µm^lbinn | Length dependence of scp1. | default | none |
| `lscp2` | `lscp2` | `f64 = 0.0` | (1/V) µm^lbinn | Length dependence of scp2. | default | none |
| `lscp3` | `lscp3` | `f64 = 0.0` | (m/V) µm^lbinn | Length dependence of scp3. | default | none |
| `lsc1` | `lsc1` | `f64 = 0.0` | - µm^lbinn | Length dependence of sc1. | default | none |
| `lsc2` | `lsc2` | `f64 = 0.0` | (1/V) µm^lbinn | Length dependence of sc2. | default | none |
| `lsc3` | `lsc3` | `f64 = 0.0` | (m/V) µm^lbinn | Length dependence of sc3. | default | none |
| `lsc4` | `lsc4` | `f64 = 0.0` | µm^lbinn | Length dependence of sc4. | default | none |
| `lpgd1` | `lpgd1` | `f64 = 0.0` | V µm^lbinn | Length dependence of pgd1. | default | none |
| `lndep` | `lndep` | `f64 = 0.0` | - µm^lbinn | Length dependence of ndep. | default | none |
| `lninv` | `lninv` | `f64 = 0.0` | - µm^lbinn | Length dependence of ninv. | default | none |
| `lmuecb0` | `lmuecb0` | `f64 = 0.0` | (cm^2/Vs) µm^lbinn | Length dependence of muecb0. | default | none |
| `lmuecb1` | `lmuecb1` | `f64 = 0.0` | (cm^2/Vs) µm^lbinn | Length dependence of muecb1. | default | none |
| `lmueph1` | `lmueph1` | `f64 = 0.0` | (cm^2/(V s)) µm^lbinn | Length dependence of mueph1. | default | none |
| `lvtmp` | `lvtmp` | `f64 = 0.0` | V µm^lbinn | Length dependence of vtmp. | default | none |
| `lwvth0` | `lwvth0` | `f64 = 0.0` | (V μm) µm^lbinn | Length dependence of wvth0. | default | none |
| `lmuesr1` | `lmuesr1` | `f64 = 0.0` | - µm^lbinn | Length dependence of muesr1. | default | none |
| `lmuetmp` | `lmuetmp` | `f64 = 0.0` | - µm^lbinn | Length dependence of muetmp. | default | none |
| `lsub1` | `lsub1` | `f64 = 0.0` | (1/V) µm^lbinn | Length dependence of sub1. | default | none |
| `lsub2` | `lsub2` | `f64 = 0.0` | V µm^lbinn | Length dependence of sub2. | default | none |
| `lsvds` | `lsvds` | `f64 = 0.0` | µm^lbinn | Length dependence of svds. | default | none |
| `lsvbs` | `lsvbs` | `f64 = 0.0` | µm^lbinn | Length dependence of svbs. | default | none |
| `lsvgs` | `lsvgs` | `f64 = 0.0` | µm^lbinn | Length dependence of svgs. | default | none |
| `lnsti` | `lnsti` | `f64 = 0.0` | (1/cm^3) µm^lbinn | Length dependence of nsti. | default | none |
| `lwsti` | `lwsti` | `f64 = 0.0` | m µm^lbinn | Length dependence of wsti. | default | none |
| `lscsti1` | `lscsti1` | `f64 = 0.0` | - µm^lbinn | Length dependence of scsti1. | default | none |
| `lscsti2` | `lscsti2` | `f64 = 0.0` | (1/V) µm^lbinn | Length dependence of scsti2. | default | none |
| `lvthsti` | `lvthsti` | `f64 = 0.0` | V µm^lbinn | Length dependence of vthsti. | default | none |
| `lmuesti1` | `lmuesti1` | `f64 = 0.0` | µm^lbinn | Length dependence of muesti1. | default | none |
| `lmuesti2` | `lmuesti2` | `f64 = 0.0` | µm^lbinn | Length dependence of muesti2. | default | none |
| `lmuesti3` | `lmuesti3` | `f64 = 0.0` | µm^lbinn | Length dependence of muesti3. | default | none |
| `lnsubpsti1` | `lnsubpsti1` | `f64 = 0.0` | µm^lbinn | Length dependence of nsubpsti1. | default | none |
| `lnsubpsti2` | `lnsubpsti2` | `f64 = 0.0` | m µm^lbinn | Length dependence of nsubpsti2. | default | none |
| `lnsubpsti3` | `lnsubpsti3` | `f64 = 0.0` | µm^lbinn | Length dependence of nsubpsti3. | default | none |
| `lnsubcsti1` | `lnsubcsti1` | `f64 = 0.0` | - µm^lbinn | Length dependence of nsubcsti1. | default | none |
| `lnsubcsti2` | `lnsubcsti2` | `f64 = 0.0` | - µm^lbinn | Length dependence of nsubcsti2. | default | none |
| `lnsubcsti3` | `lnsubcsti3` | `f64 = 0.0` | - µm^lbinn | Length dependence of nsubcsti3. | default | none |
| `lcgso` | `lcgso` | `f64 = 0.0` | (F/m) µm^lbinn | Length dependence of cgso. | default | none |
| `lcgdo` | `lcgdo` | `f64 = 0.0` | (F/m) µm^lbinn | Length dependence of cgdo. | default | none |
| `ljs0` | `ljs0` | `f64 = 0.0` | (A/m^2) µm^lbinn | Length dependence of js0. | default | none |
| `ljs0sw` | `ljs0sw` | `f64 = 0.0` | (A/m) µm^lbinn | Length dependence of js0sw. | default | none |
| `lnj` | `lnj` | `f64 = 0.0` | - µm^lbinn | Length dependence of nj. | default | none |
| `lcisbk` | `lcisbk` | `f64 = 0.0` | A µm^lbinn | Length dependence of cisbk. | default | none |
| `lclm1` | `lclm1` | `f64 = 0.0` | - µm^lbinn | Length dependence of clm1. | default | none |
| `lclm2` | `lclm2` | `f64 = 0.0` | (1/m) µm^lbinn | Length dependence of clm2. | default | none |
| `lclm3` | `lclm3` | `f64 = 0.0` | - µm^lbinn | Length dependence of clm3. | default | none |
| `lwfc` | `lwfc` | `f64 = 0.0` | (m*F/(cm^2)) µm^lbinn | Length dependence of wfc. | default | none |
| `lgidl1` | `lgidl1` | `f64 = 0.0` | ? µm^lbinn | Length dependence of gidl1. | default | none |
| `lgidl2` | `lgidl2` | `f64 = 0.0` | ? µm^lbinn | Length dependence of gidl2. | default | none |
| `lgleak1` | `lgleak1` | `f64 = 0.0` | (A*V^(-3/2)/C) µm^lbinn | Length dependence of gleak1. | default | none |
| `lgleak2` | `lgleak2` | `f64 = 0.0` | (V^(-1/2)/m) µm^lbinn | Length dependence of gleak2. | default | none |
| `lgleak3` | `lgleak3` | `f64 = 0.0` | - µm^lbinn | Length dependence of gleak3. | default | none |
| `lgleak6` | `lgleak6` | `f64 = 0.0` | V µm^lbinn | Length dependence of gleak6. | default | none |
| `lglksd1` | `lglksd1` | `f64 = 0.0` | (A*m/V^2) µm^lbinn | Length dependence of glksd1. | default | none |
| `lglksd2` | `lglksd2` | `f64 = 0.0` | (1/(V*m)) µm^lbinn | Length dependence of glksd2. | default | none |
| `lglkb1` | `lglkb1` | `f64 = 0.0` | (A/V^2) µm^lbinn | Length dependence of glkb1. | default | none |
| `lglkb2` | `lglkb2` | `f64 = 0.0` | (m/V) µm^lbinn | Length dependence of glkb2. | default | none |
| `lnftrp` | `lnftrp` | `f64 = 0.0` | (1/(eV cm^3)) µm^lbinn | Length dependence of nftrp. | default | none |
| `lnfalp` | `lnfalp` | `f64 = 0.0` | (cm s) µm^lbinn | Length dependence of nfalp. | default | none |
| `lvdiffj` | `lvdiffj` | `f64 = 0.0` | V µm^lbinn | Length dependence of vdiffj. | default | none |
| `libpc1` | `libpc1` | `f64 = 0.0` | Ω µm^lbinn | Length dependence of ibpc1. | default | none |
| `libpc2` | `libpc2` | `f64 = 0.0` | (1/V) µm^lbinn | Length dependence of ibpc2. | default | none |
| `wvmax` | `wvmax` | `f64 = 0.0` | (cm/s) µm^wbinn | Width dependence of vmax. | default | none |
| `wbgtmp1` | `wbgtmp1` | `f64 = 0.0` | (V/K) µm^wbinn | Width dependence of bgtmp1. | default | none |
| `wbgtmp2` | `wbgtmp2` | `f64 = 0.0` | (V/K^2) µm^wbinn | Width dependence of bgtmp2. | default | none |
| `weg0` | `weg0` | `f64 = 0.0` | eV µm^wbinn | Width dependence of eg0. | default | none |
| `wlover` | `wlover` | `f64 = 0.0` | m µm^wbinn | Width dependence of lover. | default | none |
| `wvfbover` | `wvfbover` | `f64 = 0.0` | V µm^wbinn | Width dependence of vfbover. | default | none |
| `wnover` | `wnover` | `f64 = 0.0` | (1/cm^3) µm^wbinn | Width dependence of nover. | default | none |
| `wwl2` | `wwl2` | `f64 = 0.0` | µm^wbinn | Width dependence of wl2. | default | none |
| `wvfbc` | `wvfbc` | `f64 = 0.0` | V µm^wbinn | Width dependence of vfbc. | default | none |
| `wnsubc` | `wnsubc` | `f64 = 0.0` | (1/cm^3) µm^wbinn | Width dependence of nsubc. | default | none |
| `wnsubp` | `wnsubp` | `f64 = 0.0` | (1/cm^3) µm^wbinn | Width dependence of nsubp. | default | none |
| `wscp1` | `wscp1` | `f64 = 0.0` | - µm^wbinn | Width dependence of scp1. | default | none |
| `wscp2` | `wscp2` | `f64 = 0.0` | (1/V) µm^wbinn | Width dependence of scp2. | default | none |
| `wscp3` | `wscp3` | `f64 = 0.0` | (m/V) µm^wbinn | Width dependence of scp3. | default | none |
| `wsc1` | `wsc1` | `f64 = 0.0` | - µm^wbinn | Width dependence of sc1. | default | none |
| `wsc2` | `wsc2` | `f64 = 0.0` | (1/V) µm^wbinn | Width dependence of sc2. | default | none |
| `wsc3` | `wsc3` | `f64 = 0.0` | (m/V) µm^wbinn | Width dependence of sc3. | default | none |
| `wsc4` | `wsc4` | `f64 = 0.0` | µm^wbinn | Width dependence of sc4. | default | none |
| `wpgd1` | `wpgd1` | `f64 = 0.0` | V µm^wbinn | Width dependence of pgd1. | default | none |
| `wndep` | `wndep` | `f64 = 0.0` | - µm^wbinn | Width dependence of ndep. | default | none |
| `wninv` | `wninv` | `f64 = 0.0` | - µm^wbinn | Width dependence of ninv. | default | none |
| `wmuecb0` | `wmuecb0` | `f64 = 0.0` | (cm^2/Vs) µm^wbinn | Width dependence of muecb0. | default | none |
| `wmuecb1` | `wmuecb1` | `f64 = 0.0` | (cm^2/Vs) µm^wbinn | Width dependence of muecb1. | default | none |
| `wmueph1` | `wmueph1` | `f64 = 0.0` | (cm^2/(V s)) µm^wbinn | Width dependence of mueph1. | default | none |
| `wvtmp` | `wvtmp` | `f64 = 0.0` | V µm^wbinn | Width dependence of vtmp. | default | none |
| `wwvth0` | `wwvth0` | `f64 = 0.0` | (V μm) µm^wbinn | Width dependence of wvth0. | default | none |
| `wmuesr1` | `wmuesr1` | `f64 = 0.0` | - µm^wbinn | Width dependence of muesr1. | default | none |
| `wmuetmp` | `wmuetmp` | `f64 = 0.0` | - µm^wbinn | Width dependence of muetmp. | default | none |
| `wsub1` | `wsub1` | `f64 = 0.0` | (1/V) µm^wbinn | Width dependence of sub1. | default | none |
| `wsub2` | `wsub2` | `f64 = 0.0` | V µm^wbinn | Width dependence of sub2. | default | none |
| `wsvds` | `wsvds` | `f64 = 0.0` | µm^wbinn | Width dependence of svds. | default | none |
| `wsvbs` | `wsvbs` | `f64 = 0.0` | µm^wbinn | Width dependence of svbs. | default | none |
| `wsvgs` | `wsvgs` | `f64 = 0.0` | µm^wbinn | Width dependence of svgs. | default | none |
| `wnsti` | `wnsti` | `f64 = 0.0` | (1/cm^3) µm^wbinn | Width dependence of nsti. | default | none |
| `wwsti` | `wwsti` | `f64 = 0.0` | m µm^wbinn | Width dependence of wsti. | default | none |
| `wscsti1` | `wscsti1` | `f64 = 0.0` | - µm^wbinn | Width dependence of scsti1. | default | none |
| `wscsti2` | `wscsti2` | `f64 = 0.0` | (1/V) µm^wbinn | Width dependence of scsti2. | default | none |
| `wvthsti` | `wvthsti` | `f64 = 0.0` | V µm^wbinn | Width dependence of vthsti. | default | none |
| `wmuesti1` | `wmuesti1` | `f64 = 0.0` | µm^wbinn | Width dependence of muesti1. | default | none |
| `wmuesti2` | `wmuesti2` | `f64 = 0.0` | µm^wbinn | Width dependence of muesti2. | default | none |
| `wmuesti3` | `wmuesti3` | `f64 = 0.0` | µm^wbinn | Width dependence of muesti3. | default | none |
| `wnsubpsti1` | `wnsubpsti1` | `f64 = 0.0` | µm^wbinn | Width dependence of nsubpsti1. | default | none |
| `wnsubpsti2` | `wnsubpsti2` | `f64 = 0.0` | m µm^wbinn | Width dependence of nsubpsti2. | default | none |
| `wnsubpsti3` | `wnsubpsti3` | `f64 = 0.0` | µm^wbinn | Width dependence of nsubpsti3. | default | none |
| `wnsubcsti1` | `wnsubcsti1` | `f64 = 0.0` | — | Wength dependence of nsubcsti1. | default | none |
| `wnsubcsti2` | `wnsubcsti2` | `f64 = 0.0` | — | Wength dependence of nsubcsti2. | default | none |
| `wnsubcsti3` | `wnsubcsti3` | `f64 = 0.0` | — | Wength dependence of nsubcsti3. | default | none |
| `wcgso` | `wcgso` | `f64 = 0.0` | (F/m) µm^wbinn | Width dependence of cgso. | default | none |
| `wcgdo` | `wcgdo` | `f64 = 0.0` | (F/m) µm^wbinn | Width dependence of cgdo. | default | none |
| `wjs0` | `wjs0` | `f64 = 0.0` | (A/m^2) µm^wbinn | Width dependence of js0. | default | none |
| `wjs0sw` | `wjs0sw` | `f64 = 0.0` | (A/m) µm^wbinn | Width dependence of js0sw. | default | none |
| `wnj` | `wnj` | `f64 = 0.0` | - µm^wbinn | Width dependence of nj. | default | none |
| `wcisbk` | `wcisbk` | `f64 = 0.0` | A µm^wbinn | Width dependence of cisbk. | default | none |
| `wclm1` | `wclm1` | `f64 = 0.0` | - µm^wbinn | Width dependence of clm1. | default | none |
| `wclm2` | `wclm2` | `f64 = 0.0` | (1/m) µm^wbinn | Width dependence of clm2. | default | none |
| `wclm3` | `wclm3` | `f64 = 0.0` | - µm^wbinn | Width dependence of clm3. | default | none |
| `wwfc` | `wwfc` | `f64 = 0.0` | (m*F/(cm^2)) µm^wbinn | Width dependence of wfc. | default | none |
| `wgidl1` | `wgidl1` | `f64 = 0.0` | ? µm^wbinn | Width dependence of gidl1. | default | none |
| `wgidl2` | `wgidl2` | `f64 = 0.0` | ? µm^wbinn | Width dependence of gidl2. | default | none |
| `wgleak1` | `wgleak1` | `f64 = 0.0` | (A*V^(-3/2)/C) µm^wbinn | Width dependence of gleak1. | default | none |
| `wgleak2` | `wgleak2` | `f64 = 0.0` | (V^(-1/2)/m) µm^wbinn | Width dependence of gleak2. | default | none |
| `wgleak3` | `wgleak3` | `f64 = 0.0` | - µm^wbinn | Width dependence of gleak3. | default | none |
| `wgleak6` | `wgleak6` | `f64 = 0.0` | V µm^wbinn | Width dependence of gleak6. | default | none |
| `wglksd1` | `wglksd1` | `f64 = 0.0` | (A*m/V^2) µm^wbinn | Width dependence of glksd1. | default | none |
| `wglksd2` | `wglksd2` | `f64 = 0.0` | (1/(V*m)) µm^wbinn | Width dependence of glksd2. | default | none |
| `wglkb1` | `wglkb1` | `f64 = 0.0` | (A/V^2) µm^wbinn | Width dependence of glkb1. | default | none |
| `wglkb2` | `wglkb2` | `f64 = 0.0` | (m/V) µm^wbinn | Width dependence of glkb2. | default | none |
| `wnftrp` | `wnftrp` | `f64 = 0.0` | (1/(eV cm^3)) µm^wbinn | Width dependence of nftrp. | default | none |
| `wnfalp` | `wnfalp` | `f64 = 0.0` | (cm s) µm^wbinn | Width dependence of nfalp. | default | none |
| `wvdiffj` | `wvdiffj` | `f64 = 0.0` | V µm^wbinn | Width dependence of vdiffj. | default | none |
| `wibpc1` | `wibpc1` | `f64 = 0.0` | Ω µm^wbinn | Width dependence of ibpc1. | default | none |
| `wibpc2` | `wibpc2` | `f64 = 0.0` | (1/V) µm^wbinn | Width dependence of ibpc2. | default | none |
| `pvmax` | `pvmax` | `f64 = 0.0` | (cm/s) µm^(lbinn+wbinn) | Cross-term dependence of vmax. | default | none |
| `pbgtmp1` | `pbgtmp1` | `f64 = 0.0` | (V/K) µm^(lbinn+wbinn) | Cross-term dependence of bgtmp1. | default | none |
| `pbgtmp2` | `pbgtmp2` | `f64 = 0.0` | (V/K^2) µm^(lbinn+wbinn) | Cross-term dependence of bgtmp2. | default | none |
| `peg0` | `peg0` | `f64 = 0.0` | eV µm^(lbinn+wbinn) | Cross-term dependence of eg0. | default | none |
| `plover` | `plover` | `f64 = 0.0` | m µm^(lbinn+wbinn) | Cross-term dependence of lover. | default | none |
| `pvfbover` | `pvfbover` | `f64 = 0.0` | V µm^(lbinn+wbinn) | Cross-term dependence of vfbover. | default | none |
| `pnover` | `pnover` | `f64 = 0.0` | (1/cm^3) µm^(lbinn+wbinn) | Cross-term dependence of nover. | default | none |
| `pwl2` | `pwl2` | `f64 = 0.0` | µm^(lbinn+wbinn) | Cross-term dependence of wl2. | default | none |
| `pvfbc` | `pvfbc` | `f64 = 0.0` | V µm^(lbinn+wbinn) | Cross-term dependence of vfbc. | default | none |
| `pnsubc` | `pnsubc` | `f64 = 0.0` | (1/cm^3) µm^(lbinn+wbinn) | Cross-term dependence of nsubc. | default | none |
| `pnsubp` | `pnsubp` | `f64 = 0.0` | (1/cm^3) µm^(lbinn+wbinn) | Cross-term dependence of nsubp. | default | none |
| `pscp1` | `pscp1` | `f64 = 0.0` | - µm^(lbinn+wbinn) | Cross-term dependence of scp1. | default | none |
| `pscp2` | `pscp2` | `f64 = 0.0` | (1/V) µm^(lbinn+wbinn) | Cross-term dependence of scp2. | default | none |
| `pscp3` | `pscp3` | `f64 = 0.0` | (m/V) µm^(lbinn+wbinn) | Cross-term dependence of scp3. | default | none |
| `psc1` | `psc1` | `f64 = 0.0` | - µm^(lbinn+wbinn) | Cross-term dependence of sc1. | default | none |
| `psc2` | `psc2` | `f64 = 0.0` | (1/V) µm^(lbinn+wbinn) | Cross-term dependence of sc2. | default | none |
| `psc3` | `psc3` | `f64 = 0.0` | (m/V) µm^(lbinn+wbinn) | Cross-term dependence of sc3. | default | none |
| `psc4` | `psc4` | `f64 = 0.0` | µm^(lbinn+wbinn) | Cross-term dependence of sc4. | default | none |
| `ppgd1` | `ppgd1` | `f64 = 0.0` | V µm^(lbinn+wbinn) | Cross-term dependence of pgd1. | default | none |
| `pndep` | `pndep` | `f64 = 0.0` | - µm^(lbinn+wbinn) | Cross-term dependence of ndep. | default | none |
| `pninv` | `pninv` | `f64 = 0.0` | - µm^(lbinn+wbinn) | Cross-term dependence of ninv. | default | none |
| `pmuecb0` | `pmuecb0` | `f64 = 0.0` | (cm^2/Vs) µm^(lbinn+wbinn) | Cross-term dependence of muecb0. | default | none |
| `pmuecb1` | `pmuecb1` | `f64 = 0.0` | (cm^2/Vs) µm^(lbinn+wbinn) | Cross-term dependence of muecb1. | default | none |
| `pmueph1` | `pmueph1` | `f64 = 0.0` | (cm^2/(V s)) µm^(lbinn+wbinn) | Cross-term dependence of mueph1. | default | none |
| `pvtmp` | `pvtmp` | `f64 = 0.0` | V µm^(lbinn+wbinn) | Cross-term dependence of vtmp. | default | none |
| `pwvth0` | `pwvth0` | `f64 = 0.0` | (V μm) µm^(lbinn+wbinn) | Cross-term dependence of wvth0. | default | none |
| `pmuesr1` | `pmuesr1` | `f64 = 0.0` | - µm^(lbinn+wbinn) | Cross-term dependence of muesr1. | default | none |
| `pmuetmp` | `pmuetmp` | `f64 = 0.0` | - µm^(lbinn+wbinn) | Cross-term dependence of muetmp. | default | none |
| `psub1` | `psub1` | `f64 = 0.0` | (1/V) µm^(lbinn+wbinn) | Cross-term dependence of sub1. | default | none |
| `psub2` | `psub2` | `f64 = 0.0` | V µm^(lbinn+wbinn) | Cross-term dependence of sub2. | default | none |
| `psvds` | `psvds` | `f64 = 0.0` | µm^(lbinn+wbinn) | Cross-term dependence of svds. | default | none |
| `psvbs` | `psvbs` | `f64 = 0.0` | µm^(lbinn+wbinn) | Cross-term dependence of svbs. | default | none |
| `psvgs` | `psvgs` | `f64 = 0.0` | µm^(lbinn+wbinn) | Cross-term dependence of svgs. | default | none |
| `pnsti` | `pnsti` | `f64 = 0.0` | (1/cm^3) µm^(lbinn+wbinn) | Cross-term dependence of nsti. | default | none |
| `pwsti` | `pwsti` | `f64 = 0.0` | m µm^(lbinn+wbinn) | Cross-term dependence of wsti. | default | none |
| `pscsti1` | `pscsti1` | `f64 = 0.0` | - µm^(lbinn+wbinn) | Cross-term dependence of scsti1. | default | none |
| `pscsti2` | `pscsti2` | `f64 = 0.0` | (1/V) µm^(lbinn+wbinn) | Cross-term dependence of scsti2. | default | none |
| `pvthsti` | `pvthsti` | `f64 = 0.0` | V µm^(lbinn+wbinn) | Cross-term dependence of vthsti. | default | none |
| `pmuesti1` | `pmuesti1` | `f64 = 0.0` | µm^(lbinn+wbinn) | Cross-term dependence of muesti1. | default | none |
| `pmuesti2` | `pmuesti2` | `f64 = 0.0` | µm^(lbinn+wbinn) | Cross-term dependence of muesti2. | default | none |
| `pmuesti3` | `pmuesti3` | `f64 = 0.0` | µm^(lbinn+wbinn) | Cross-term dependence of muesti3. | default | none |
| `pnsubpsti1` | `pnsubpsti1` | `f64 = 0.0` | µm^(lbinn+wbinn) | Cross-term dependence of nsubpsti1. | default | none |
| `pnsubpsti2` | `pnsubpsti2` | `f64 = 0.0` | m µm^(lbinn+wbinn) | Cross-term dependence of nsubpsti2. | default | none |
| `pnsubpsti3` | `pnsubpsti3` | `f64 = 0.0` | µm^(lbinn+wbinn) | Cross-term dependence of nsubpsti3. | default | none |
| `pnsubcsti1` | `pnsubcsti1` | `f64 = 0.0` | - µm^(lbinn+wbinn) | Cross-term dependence of nsubcsti1. | default | none |
| `pnsubcsti2` | `pnsubcsti2` | `f64 = 0.0` | - µm^(lbinn+wbinn) | Cross-term dependence of nsubcsti2. | default | none |
| `pnsubcsti3` | `pnsubcsti3` | `f64 = 0.0` | - µm^(lbinn+wbinn) | Cross-term dependence of nsubcsti3. | default | none |
| `pcgso` | `pcgso` | `f64 = 0.0` | (F/m) µm^(lbinn+wbinn) | Cross-term dependence of cgso. | default | none |
| `pcgdo` | `pcgdo` | `f64 = 0.0` | (F/m) µm^(lbinn+wbinn) | Cross-term dependence of cgdo. | default | none |
| `pjs0` | `pjs0` | `f64 = 0.0` | (A/m^2) µm^(lbinn+wbinn) | Cross-term dependence of js0. | default | none |
| `pjs0sw` | `pjs0sw` | `f64 = 0.0` | (A/m) µm^(lbinn+wbinn) | Cross-term dependence of js0sw. | default | none |
| `pnj` | `pnj` | `f64 = 0.0` | - µm^(lbinn+wbinn) | Cross-term dependence of nj. | default | none |
| `pcisbk` | `pcisbk` | `f64 = 0.0` | A µm^(lbinn+wbinn) | Cross-term dependence of cisbk. | default | none |
| `pclm1` | `pclm1` | `f64 = 0.0` | - µm^(lbinn+wbinn) | Cross-term dependence of clm1. | default | none |
| `pclm2` | `pclm2` | `f64 = 0.0` | (1/m) µm^(lbinn+wbinn) | Cross-term dependence of clm2. | default | none |
| `pclm3` | `pclm3` | `f64 = 0.0` | - µm^(lbinn+wbinn) | Cross-term dependence of clm3. | default | none |
| `pwfc` | `pwfc` | `f64 = 0.0` | (m*F/(cm^2)) µm^(lbinn+wbinn) | Cross-term dependence of wfc. | default | none |
| `pgidl1` | `pgidl1` | `f64 = 0.0` | ? µm^(lbinn+wbinn) | Cross-term dependence of gidl1. | default | none |
| `pgidl2` | `pgidl2` | `f64 = 0.0` | ? µm^(lbinn+wbinn) | Cross-term dependence of gidl2. | default | none |
| `pgleak1` | `pgleak1` | `f64 = 0.0` | (A*V^(-3/2)/C) µm^(lbinn+wbinn) | Cross-term dependence of gleak1. | default | none |
| `pgleak2` | `pgleak2` | `f64 = 0.0` | (V^(-1/2)/m) µm^(lbinn+wbinn) | Cross-term dependence of gleak2. | default | none |
| `pgleak3` | `pgleak3` | `f64 = 0.0` | - µm^(lbinn+wbinn) | Cross-term dependence of gleak3. | default | none |
| `pgleak6` | `pgleak6` | `f64 = 0.0` | V µm^(lbinn+wbinn) | Cross-term dependence of gleak6. | default | none |
| `pglksd1` | `pglksd1` | `f64 = 0.0` | (A*m/V^2) µm^(lbinn+wbinn) | Cross-term dependence of glksd1. | default | none |
| `pglksd2` | `pglksd2` | `f64 = 0.0` | (1/(V*m)) µm^(lbinn+wbinn) | Cross-term dependence of glksd2. | default | none |
| `pglkb1` | `pglkb1` | `f64 = 0.0` | (A/V^2) µm^(lbinn+wbinn) | Cross-term dependence of glkb1. | default | none |
| `pglkb2` | `pglkb2` | `f64 = 0.0` | (m/V) µm^(lbinn+wbinn) | Cross-term dependence of glkb2. | default | none |
| `pnftrp` | `pnftrp` | `f64 = 0.0` | (1/(eV cm^3)) µm^(lbinn+wbinn) | Cross-term dependence of nftrp. | default | none |
| `pnfalp` | `pnfalp` | `f64 = 0.0` | (cm s) µm^(lbinn+wbinn) | Cross-term dependence of nfalp. | default | none |
| `pvdiffj` | `pvdiffj` | `f64 = 0.0` | V µm^(lbinn+wbinn) | Cross-term dependence of vdiffj. | default | none |
| `pibpc1` | `pibpc1` | `f64 = 0.0` | Ω µm^(lbinn+wbinn) | Cross-term dependence of ibpc1. | default | none |
| `pibpc2` | `pibpc2` | `f64 = 0.0` | (1/V) µm^(lbinn+wbinn) | Cross-term dependence of ibpc2. | default | none |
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
| `ic` | `ic` | `[Option<f64>; 3] = [None, None, None]` | V | Initial voltages, in ngspice's order: the D-S, G-S, B-S node differences. Each given element holds its branch in the operating point of a transient (section 16 H7); one left out holds nothing. In ngspice a card of k values gives the first k elements. | option, element by element | none |

## `HisimHv1(d, g, s, b)`

ngspice: element `M`, `.model ... nmos|pmos level=73 version=1.x` (`hisimhv1/`). HiSIM_HV 1: HiSIM with the drift region of an LDMOS (`rd` bias dependent), self-heating (`coselfheat`) and the substrate terminal (`cosubnode`). The equations are written once in the private module `HisimHv1Device(d, g, s, b, sub, t)`; the four terminal lists are the public modules below.

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `polarity` | `nmos`, `pmos` | `MosfetPolarity = MosfetPolarity::Nmos` | — | The type keyword of the model card: `nmos`, `pmos`. | default (ngspice has no default: the card names one) | none |
| `coselfheat` | `coselfheat` | `i32 = 0` | — | Calculation of self heating model. | default (the instance value overrides the model's, one param: design 3.2 rule 3) | none |
| `l` | `l` | `f64 = 2.0e-6` | m | Length. | default | `l + xl - (xld + xldld + 2.0 * (ll / C_M2CM.powf(lln)) / (l + xl + lld).powf(lln)) > 0.0` |
| `w` | `w` | `f64 = 5e-06` | m | Width. | default | none |
| `ad` | `ad` | `f64 = 0.0` | m^2 | Drain area. | default | none |
| `as_` | `as` | `f64 = 0.0` | m^2 | Source area. | default | none |
| `pd` | `pd` | `f64 = 0.0` | m | Drain perimeter. | default | none |
| `ps` | `ps` | `f64 = 0.0` | m | Source perimeter. | default | none |
| `nrd` | `nrd` | `f64 = 1.0` | — | Number of squares in drain. | default | none |
| `nrs` | `nrs` | `f64 = 1.0` | — | Number of squares in source. | default | none |
| `dtemp` | `dtemp` | `f64 = 0.0` | K | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `off` | `off` | `bool = false` | — | Device is initially off. | flag | none |
| `corbnet` | `corbnet` | `i32 = 0` | — | Activate body resistance (1) or not (0). | default (the instance value overrides the model's, one param: design 3.2 rule 3) | none |
| `rbpb` | `rbpb` | `f64 = 50.0e0` | Ω | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rbpd` | `rbpd` | `f64 = 50.0e0` | Ω | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rbps` | `rbps` | `f64 = 50.0e0` | Ω | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rbdb` | `rbdb` | `f64 = 50.0e0` | Ω | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rbsb` | `rbsb` | `f64 = 50.0e0` | Ω | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `corg` | `corg` | `i32 = 0` | — | Activate gate resistance (1) or not (0). | default (the instance value overrides the model's, one param: design 3.2 rule 3) | none |
| `ngcon` | `ngcon` | `f64 = 1.0` | — | Number of gate contacts. | default | none |
| `xgw` | `xgw` | `f64 = 0.0` | m | Distance from gate contact to channel edge. | default | none |
| `xgl` | `xgl` | `f64 = 0.0` | m | Offset of gate length due to variation in patterning. | default | none |
| `nf` | `nf` | `f64 = 1.0` | — | Number of fingers. | default | `w / nf + xw - 2.0 * (xwd + (wl / C_M2CM.powf(wln)) / (w / nf + xw + wld).powf(wln)) > 0.0` |
| `sa` | `sa` | `f64 = 0.0` | m | Distance from STI edge to Gate edge [m]. | default | none |
| `sb` | `sb` | `f64 = 0.0` | m | Distance from STI edge to Gate edge [m]. | default | none |
| `sd` | `sd` | `f64 = 0.0` | m | Distance from Gate edge to Gate edge [m]. | default | none |
| `nsubcdfm` | `nsubcdfm` | `Option<f64>` | 1/cm^3 | Constant part of Nsub for DFM [1/cm^3]. | option | none |
| `m` | `m` | `Option<f64>` | - | Multiplication factor [-]. | option | none |
| `subld1` | `subld1` | `f64 = 0.0` | - | Parameter for impact-ionization current in the drift region [-]. | default | none |
| `subld2` | `subld2` | `f64 = 0.0` | m^{-1}*V^{3/2} | Parameter for impact-ionization current in the drift region [m^{-1}*V^{3/2}]. | default | none |
| `lover` | `lover` | `Option<f64>` | m | Overlap length on source side [m]. | option | none |
| `lovers` | `lovers` | `Option<f64>` | m | Overlap length on source side [m]. | option | none |
| `loverld` | `loverld` | `f64 = 1.0e-6` | m | Overlap length on drain side [m]. | default | none |
| `ldrift1` | `ldrift1` | `f64 = 1.0e-6` | m | Parameter for drift region length-1 [m]. | default | none |
| `ldrift2` | `ldrift2` | `Option<f64>` | m | Parameter for drift region length-2 [m]. | option | none |
| `ldrift1s` | `ldrift1s` | `Option<f64>` | m | Parameter for drift region length-1 on source side[m]. | option | none |
| `ldrift2s` | `ldrift2s` | `Option<f64>` | m | Parameter for drift region length-2 on source side[m]. | option | none |
| `info` | `info` | `i32 = 0` | — | Information level (for debug, etc.). | default | none |
| `noise` | `noise` | `i32 = 1` | — | Noise model selector. | default (`hsmhvset.c` 74 sets it to 1 whatever the card says: it changes nothing) | none |
| `show` | `show` | `i32 = 0` | — | Show physical value. | default (ngspice zero-allocates the model; `hsmhvld.c` 56 prints the physical values: no equation reads it) | none |
| `corsrd` | `corsrd` | `i32 = 3` | — | Handling of Rs and Rd. | default | none |
| `coiprv` | `coiprv` | `i32 = 1` | — | Use ids_prv as initial guess of Ids (internal flag). | default | none |
| `copprv` | `copprv` | `i32 = 1` | — | Use ps{0/l}_prv as initial guess of Ps{0/l} (internal flag). | default | none |
| `coadov` | `coadov` | `i32 = 1` | — | Add overlap to intrisic. | default | none |
| `coisub` | `coisub` | `i32 = 0` | — | Calculate isub. | default | none |
| `coiigs` | `coiigs` | `i32 = 0` | — | Calculate igate. | default | none |
| `cogidl` | `cogidl` | `i32 = 0` | — | Calculate igidl. | default | none |
| `coovlp` | `coovlp` | `i32 = 1` | — | Calculate overlap charge on the drain side. | default | none |
| `coovlps` | `coovlps` | `Option<i32>` | — | Calculate overlap charge on the source side. | option: left out, 0, or `coovlp` for `cosym` (`hsmhvset.c` 756) | none |
| `coflick` | `coflick` | `i32 = 0` | — | Calculate 1/f noise. | default | none |
| `coisti` | `coisti` | `i32 = 0` | — | Calculate STI. | default | none |
| `conqs` | `conqs` | `i32 = 0` | — | Calculate in nqs mode or qs mode. | default | none |
| `cothrml` | `cothrml` | `i32 = 0` | — | Calculate thermal noise. | default | none |
| `coign` | `coign` | `i32 = 0` | — | Calculate induced gate noise. | default | none |
| `codfm` | `codfm` | `i32 = 0` | — | Calculation of model for DFM. | default | none |
| `coqovsm` | `coqovsm` | `i32 = 1` | — | Select smoothing method of Qover. | default | none |
| `cosym` | `cosym` | `i32 = 0` | — | Model selector for symmetry device. | default | none |
| `cotemp` | `cotemp` | `i32 = 0` | — | Model flag for temperature dependence. | default | none |
| `coldrift` | `coldrift` | `i32 = 0` | — | Selector for Ldrift parameter. | default | none |
| `vbsmin` | `vbsmin` | `f64 = -10.5` | V | Minimum back bias voltage to be treated in hsmhveval [V]. | default | none |
| `vmax` | `vmax` | `f64 = 10000000.0` | cm/s | Saturation velocity [cm/s]. | default | none |
| `vmaxt1` | `vmaxt1` | `f64 = 0.0` | - | Saturation velocity coeff. [-]. | default | none |
| `vmaxt2` | `vmaxt2` | `f64 = 0.0` | - | Saturation velocity coeff. [-]. | default | none |
| `bgtmp1` | `bgtmp1` | `f64 = 9.025e-05` | V/K | First order temp. coeff. for band gap [V/K]. | default | none |
| `bgtmp2` | `bgtmp2` | `f64 = 1e-07` | V/K^2 | Second order temp. coeff. for band gap [V/K^2]. | default | none |
| `eg0` | `eg0` | `f64 = 1.1785` | eV | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `tox` | `tox` | `f64 = 3e-08` | m | Oxide thickness [m]. | default | none |
| `xld` | `xld` | `f64 = 0.0` | m | Lateral diffusion of S/D under the gate [m]. | default | none |
| `xldld` | `xldld` | `f64 = 1e-06` | m | Lateral diffusion of Drain under the gate [m]. | default | none |
| `xwdld` | `xwdld` | `Option<f64>` | m | No description in ngspice's parameter table; the quantity the load function reads under this name. | computed | none |
| `rdov11` | `rdov11` | `f64 = 0.0` | — | Dependence coeff. for overlap length. | default | none |
| `rdov12` | `rdov12` | `f64 = 1.0` | — | Dependence coeff. for overlap length. | default | none |
| `rdov13` | `rdov13` | `f64 = 1.0` | — | Dependence coeff. for overlap length. | default | none |
| `rdslp1` | `rdslp1` | `f64 = 1.0` | — | LDRIFT1 dependence of resistance for CORSRD=1,3. | default | none |
| `rdict1` | `rdict1` | `f64 = 1.0` | — | LDRIFT1 dependence of resistance for CORSRD=1,3. | default | none |
| `rdslp2` | `rdslp2` | `f64 = 1.0` | — | LDRIFT2 dependence of resistance for CORSRD=1,3. | default | none |
| `rdict2` | `rdict2` | `f64 = 0.0` | — | LDRIFT2 dependence of resistance for CORSRD=1,3. | default | none |
| `ddltmax` | `ddltmax` | `f64 = 10.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `ddltslp` | `ddltslp` | `f64 = 0.0` | 1/μm | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `ddltict` | `ddltict` | `f64 = 10.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `vfbover` | `vfbover` | `f64 = -0.5` | V | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `nover` | `nover` | `f64 = 3e16` | 1/cm^3 | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `novers` | `novers` | `Option<f64>` | 1/cm^3 | No description in ngspice's parameter table; the quantity the load function reads under this name. | option | none |
| `xwd` | `xwd` | `f64 = 0.0` | m | Lateral diffusion along the width dir. [m]. | default | none |
| `xwdc` | `xwdc` | `Option<f64>` | m | Lateral diffusion along the width dir. for capacitance [m]. | computed | none |
| `xl` | `xl` | `f64 = 0.0` | m | Gate length offset due to mask/etch effect [m]. | default | none |
| `xw` | `xw` | `f64 = 0.0` | m | Gate width offset due to mask/etch effect [m]. | default | none |
| `saref` | `saref` | `f64 = 1e-06` | m | Reference distance from STI edge to Gate edge [m]. | default | none |
| `sbref` | `sbref` | `f64 = 1e-06` | m | Reference distance from STI edge to Gate edge [m]. | default | none |
| `ll` | `ll` | `f64 = 0.0` | — | Gate length parameter. | default | none |
| `lld` | `lld` | `f64 = 0.0` | m | Gate length parameter. | default | none |
| `lln` | `lln` | `f64 = 0.0` | — | Gate length parameter. | default | none |
| `wl` | `wl` | `f64 = 0.0` | — | Gate width parameter. | default | none |
| `wl1` | `wl1` | `f64 = 0.0` | — | Gate width parameter. | default | none |
| `wl1p` | `wl1p` | `f64 = 1.0` | — | Gate width parameter. | default | none |
| `wl2` | `wl2` | `f64 = 0.0` | — | Gate width parameter. | default | none |
| `wl2p` | `wl2p` | `f64 = 1.0` | — | Gate width parameter. | default | none |
| `wld` | `wld` | `f64 = 0.0` | m | Gate width parameter. | default | none |
| `wln` | `wln` | `f64 = 0.0` | — | Gate width parameter. | default | none |
| `xqy` | `xqy` | `f64 = 0.0` | m | [m]. | default | none |
| `xqy1` | `xqy1` | `f64 = 0.0` | F m^{XQY2} | [F m^{XQY2}]. | default | none |
| `xqy2` | `xqy2` | `f64 = 0.0` | - | [-]. | default | none |
| `rs` | `rs` | `Option<f64>` | ohm m | Source contact resistance [ohm m]. | option | none |
| `rd` | `rd` | `f64 = 0.005` | ohm m | Drain contact resistance [ohm m]. | default | none |
| `rsh` | `rsh` | `f64 = 0.0` | ohm | Source/drain diffusion sheet resistance [ohm]. | default | none |
| `rshg` | `rshg` | `f64 = 0.0` | Ω/□ | Gate-elecrode sheet resistance. | default | none |
| `vfbc` | `vfbc` | `f64 = -1.0` | V | Constant part of Vfb [V]. | default | none |
| `vbi` | `vbi` | `f64 = 1.1` | V | Built-in potential [V]. | default | none |
| `nsubc` | `nsubc` | `f64 = 5e17` | 1/cm^3 | Constant part of Nsub [1/cm^3]. | default | none |
| `parl2` | `parl2` | `f64 = 1e-08` | m | Under diffusion [m]. | default | none |
| `lp` | `lp` | `f64 = 0.0` | m | Length of pocket potential [m]. | default | none |
| `nsubp` | `nsubp` | `f64 = 1e18` | 1/cm^3 | [1/cm^3]. | default | none |
| `nsubp0` | `nsubp0` | `f64 = 0.0` | 1/cm^3 | Pocket implant parameter. | default | none |
| `nsubwp` | `nsubwp` | `f64 = 1.0` | — | Pocket implant parameter. | default | none |
| `scp1` | `scp1` | `f64 = 1.0` | - | Parameter for pocket [-]. | default | none |
| `scp2` | `scp2` | `f64 = 0.0` | 1/V | Parameter for pocket [1/V]. | default | none |
| `scp3` | `scp3` | `f64 = 0.0` | m/V | Parameter for pocket [m/V]. | default | none |
| `sc1` | `sc1` | `f64 = 1.0` | - | Parameter for SCE [-]. | default | none |
| `sc2` | `sc2` | `f64 = 0.0` | 1/V | Parameter for SCE [1/V]. | default | none |
| `sc3` | `sc3` | `f64 = 0.0` | m/V | Parameter for SCE [m/V]. | default | none |
| `sc4` | `sc4` | `f64 = 0.0` | 1/V | Parameter for SCE [1/V]. | default | none |
| `pgd1` | `pgd1` | `f64 = 0.0` | V | Parameter for gate-poly depletion [V]. | default | none |
| `pgd2` | `pgd2` | `f64 = 1.0` | V | Parameter for gate-poly depletion [V]. | default | none |
| `pgd3` | `pgd3` | `f64 = 0.8` | - | Parameter for gate-poly depletion [-]. | default | none |
| `pgd4` | `pgd4` | `f64 = 0.0` | - | Parameter for gate-poly depletion [-]. | default | none |
| `ndep` | `ndep` | `f64 = 1.0` | - | Coeff. of Qbm for Eeff [-]. | default | none |
| `ndepl` | `ndepl` | `f64 = 0.0` | - | Coeff. of Qbm for Eeff [-]. | default | none |
| `ndeplp` | `ndeplp` | `f64 = 1.0` | - | Coeff. of Qbm for Eeff [-]. | default | none |
| `ninv` | `ninv` | `f64 = 0.5` | - | Coeff. of Qnm for Eeff [-]. | default | none |
| `ninvd` | `ninvd` | `f64 = 0.0` | 1/V | Modification of Vdse dependence on Eeff [1/V]. | default | none |
| `ninvdw` | `ninvdw` | `f64 = 0.0` | - | Coeff of modification of Vdse dependence on Eeff [-]. | default | none |
| `ninvdwp` | `ninvdwp` | `f64 = 1.0` | - | Coeff of modification of Vdse dependence on Eeff [-]. | default | none |
| `ninvdt1` | `ninvdt1` | `f64 = 0.0` | - | Coeff of modification of Vdse dependence on Eeff [-]. | default | none |
| `ninvdt2` | `ninvdt2` | `f64 = 0.0` | - | Coeff of modification of Vdse dependence on Eeff [-]. | default | none |
| `muecb0` | `muecb0` | `f64 = 1000.0` | cm^2/Vs | Const. part of coulomb scattering [cm^2/Vs]. | default | none |
| `muecb1` | `muecb1` | `f64 = 100.0` | cm^2/Vs | Coeff. for coulomb scattering [cm^2/Vs]. | default | none |
| `mueph0` | `mueph0` | `f64 = 0.3` | - | Power of Eeff for phonon scattering [-]. | default | none |
| `mueph1` | `mueph1` | `Option<f64>` | cm^2/(V s) | No description in ngspice's parameter table; the quantity the load function reads under this name. | option | none |
| `muephw` | `muephw` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `muepwp` | `muepwp` | `f64 = 1.0` | — | Phonon scattering parameter. | default | none |
| `muephl` | `muephl` | `f64 = 0.0` | — | Phonon scattering parameter. | default | none |
| `mueplp` | `mueplp` | `f64 = 1.0` | — | Phonon scattering parameter. | default | none |
| `muephs` | `muephs` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `muepsp` | `muepsp` | `f64 = 1.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `vtmp` | `vtmp` | `f64 = 0.0` | V | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `wvth0` | `wvth0` | `f64 = 0.0` | V μm | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `muesr0` | `muesr0` | `f64 = 2.0` | - | Power of Eeff for S.R. scattering [-]. | default | none |
| `muesr1` | `muesr1` | `f64 = 1e16` | - | Coeff. for S.R. scattering [-]. | default | none |
| `muesrl` | `muesrl` | `f64 = 0.0` | — | Surface roughness parameter. | default | none |
| `muesrw` | `muesrw` | `f64 = 0.0` | — | Change of surface roughness related mobility. | default | none |
| `mueswp` | `mueswp` | `f64 = 1.0` | — | Change of surface roughness related mobility. | default | none |
| `mueslp` | `mueslp` | `f64 = 1.0` | — | Surface roughness parameter. | default | none |
| `muetmp` | `muetmp` | `f64 = 1.5` | - | Parameter for mobility [-]. | default | none |
| `bb` | `bb` | `Option<f64>` | - | Empirical mobility model coefficient [-]. | option | none |
| `sub1` | `sub1` | `f64 = 10.0` | 1/V | Parameter for Isub [1/V]. | default | none |
| `sub2` | `sub2` | `f64 = 25.0` | V | Parameter for Isub [V]. | default | none |
| `svgs` | `svgs` | `f64 = 0.8` | — | Coefficient for Vg of Psislsat. | default | none |
| `svbs` | `svbs` | `f64 = 0.5` | — | Coefficient for Vbs of Psislsat. | default | none |
| `svbsl` | `svbsl` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `svds` | `svds` | `f64 = 0.8` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `slg` | `slg` | `f64 = 3e-08` | m | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `sub1l` | `sub1l` | `f64 = 0.0025` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `sub2l` | `sub2l` | `f64 = 2e-06` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `fn1` | `fn1` | `f64 = 50.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `fn2` | `fn2` | `f64 = 0.00017` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `fn3` | `fn3` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `fvbs` | `fvbs` | `f64 = 0.012` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `svgsl` | `svgsl` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `svgslp` | `svgslp` | `f64 = 1.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `svgswp` | `svgswp` | `f64 = 1.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `svgsw` | `svgsw` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `svbslp` | `svbslp` | `f64 = 1.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `slgl` | `slgl` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `slglp` | `slglp` | `f64 = 1.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `sub1lp` | `sub1lp` | `f64 = 1.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `nsti` | `nsti` | `f64 = 1e17` | 1/cm^3 | Parameter for STI [1/cm^3]. | default | none |
| `wsti` | `wsti` | `f64 = 0.0` | m | Parameter for STI [m]. | default | none |
| `wstil` | `wstil` | `f64 = 0.0` | ? | Parameter for STI [?]. | default | none |
| `wstilp` | `wstilp` | `f64 = 1.0` | ? | Parameter for STI [?]. | default | none |
| `wstiw` | `wstiw` | `f64 = 0.0` | ? | Parameter for STI [?]. | default | none |
| `wstiwp` | `wstiwp` | `f64 = 1.0` | ? | Parameter for STI [?]. | default | none |
| `scsti1` | `scsti1` | `f64 = 0.0` | - | Parameter for STI [-]. | default | none |
| `scsti2` | `scsti2` | `f64 = 0.0` | 1/V | Parameter for STI [1/V]. | default | none |
| `vthsti` | `vthsti` | `f64 = 0.0` | V | Parameter for STI. | default | none |
| `vdsti` | `vdsti` | `f64 = 0.0` | - | Parameter for STI [-]. | default | none |
| `muesti1` | `muesti1` | `f64 = 0.0` | — | STI Stress mobility parameter. | default | none |
| `muesti2` | `muesti2` | `f64 = 0.0` | — | STI Stress mobility parameter. | default | none |
| `muesti3` | `muesti3` | `f64 = 1.0` | — | STI Stress mobility parameter. | default | none |
| `nsubpsti1` | `nsubpsti1` | `f64 = 0.0` | — | STI Stress pocket implant parameter. | default | none |
| `nsubpsti2` | `nsubpsti2` | `f64 = 0.0` | m | STI Stress pocket implant parameter. | default | none |
| `nsubpsti3` | `nsubpsti3` | `f64 = 1.0` | — | STI Stress pocket implant parameter. | default | none |
| `lpext` | `lpext` | `f64 = 1e-50` | m | Pocket extension. | default | none |
| `npext` | `npext` | `f64 = 1e17` | 1/cm^3 | Pocket extension. | default | none |
| `scp22` | `scp22` | `f64 = 0.0` | V^-1/4 | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `scp21` | `scp21` | `f64 = 0.0` | V | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `bs1` | `bs1` | `f64 = 0.0` | A m/V^2 | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `bs2` | `bs2` | `f64 = 0.9` | V | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `cgso` | `cgso` | `Option<f64>` | F/m | G-S overlap capacitance per unit W [F/m]. | option | none |
| `cgdo` | `cgdo` | `Option<f64>` | F/m | G-D overlap capacitance per unit W [F/m]. | option | none |
| `cgbo` | `cgbo` | `f64 = 0.0` | F/m | G-B overlap capacitance per unit L [F/m]. | default | none |
| `tpoly` | `tpoly` | `f64 = 2e-07` | m | Height of poly gate on the source side[m]. | default | none |
| `js0` | `js0` | `f64 = 5e-07` | A/m^2 | Saturation current density [A/m^2]. | default | none |
| `js0sw` | `js0sw` | `f64 = 0.0` | A/m | Side wall saturation current density [A/m]. | default | none |
| `nj` | `nj` | `f64 = 1.0` | - | Emission coefficient [-]. | default | none |
| `njsw` | `njsw` | `f64 = 1.0` | — | Sidewall emission coefficient. | default | none |
| `xti` | `xti` | `f64 = 2.0` | - | Junction current temparature exponent coefficient [-]. | default | none |
| `cj` | `cj` | `f64 = 0.0005` | F/m^2 | Bottom junction capacitance per unit area at zero bias [F/m^2]. | default | none |
| `cjsw` | `cjsw` | `f64 = 5e-10` | F/m | Source/drain sidewall junction capacitance grading coefficient per unit length at zero bias [F/m]. | default | none |
| `cjswg` | `cjswg` | `f64 = 5e-10` | F/m | Source/drain gate sidewall junction capacitance per unit length at zero bias [F/m]. | default | none |
| `mj` | `mj` | `f64 = 0.5` | — | Bottom junction capacitance grading coefficient. | default | none |
| `mjsw` | `mjsw` | `f64 = 0.33` | — | Source/drain sidewall junction capacitance grading coefficient. | default | none |
| `mjswg` | `mjswg` | `f64 = 0.33` | — | Source/drain gate sidewall junction capacitance grading coefficient. | default | none |
| `pb` | `pb` | `f64 = 1.0` | V | Bottom junction build-in potential [V]. | default | none |
| `pbsw` | `pbsw` | `f64 = 1.0` | V | Source/drain sidewall junction build-in potential [V]. | default | none |
| `pbswg` | `pbswg` | `f64 = 1.0` | V | Source/drain gate sidewall junction build-in potential [V]. | default | none |
| `xti2` | `xti2` | `f64 = 0.0` | - | Temperature coefficient [-]. | default | none |
| `cisb` | `cisb` | `f64 = 0.0` | - | Reverse bias saturation current [-]. | default | none |
| `cvb` | `cvb` | `f64 = 0.0` | - | Bias dependence coefficient of cisb [-]. | default | none |
| `ctemp` | `ctemp` | `f64 = 0.0` | - | Temperature coefficient [-]. | default | none |
| `cisbk` | `cisbk` | `f64 = 0.0` | A | Reverse bias saturation current [A]. | default | none |
| `cvbk` | `cvbk` | `f64 = 0.0` | - | Bias dependence coefficient of cisb [-]. | default | none |
| `divx` | `divx` | `f64 = 0.0` | 1/V | [1/V]. | default | none |
| `clm1` | `clm1` | `f64 = 0.7` | - | Parameter for CLM [-]. | default | none |
| `clm2` | `clm2` | `f64 = 2.0` | 1/m | Parameter for CLM [1/m]. | default | none |
| `clm3` | `clm3` | `f64 = 1.0` | - | Parameter for CLM [-]. | default | none |
| `clm5` | `clm5` | `f64 = 1.0` | - | Parameter for CLM [-]. | default | none |
| `clm6` | `clm6` | `f64 = 0.0` | um^{-clm5} | Parameter for CLM [um^{-clm5}]. | default | none |
| `vover` | `vover` | `f64 = 0.3` | m^{voverp} | Parameter for overshoot [m^{voverp}]. | default | none |
| `voverp` | `voverp` | `f64 = 0.3` | - | Parameter for overshoot [-]. | default | none |
| `vovers` | `vovers` | `f64 = 0.0` | - | Parameter for overshoot [-]. | default | none |
| `voversp` | `voversp` | `f64 = 0.0` | - | Parameter for overshoot [-]. | default | none |
| `wfc` | `wfc` | `f64 = 0.0` | m*F/(cm^2) | Parameter for narrow channel effect [m*F/(cm^2)]. | default | none |
| `nsubcw` | `nsubcw` | `f64 = 0.0` | — | Parameter for narrow channel effect. | default | none |
| `nsubcwp` | `nsubcwp` | `f64 = 1.0` | — | Parameter for narrow channel effect. | default | none |
| `qme1` | `qme1` | `f64 = 0.0` | mV | Parameter for quantum effect [mV]. | default | none |
| `qme2` | `qme2` | `f64 = 0.0` | V | Parameter for quantum effect [V]. | default | none |
| `qme3` | `qme3` | `f64 = 0.0` | m | Parameter for quantum effect [m]. | default | none |
| `gidl1` | `gidl1` | `f64 = 2.0` | ? | Parameter for GIDL [?]. | default | none |
| `gidl2` | `gidl2` | `f64 = 30000000.0` | ? | Parameter for GIDL [?]. | default | none |
| `gidl3` | `gidl3` | `f64 = 0.9` | ? | Parameter for GIDL [?]. | default | none |
| `gidl4` | `gidl4` | `f64 = 0.0` | ? | Parameter for GIDL [?]. | default | none |
| `gidl5` | `gidl5` | `f64 = 0.2` | ? | Parameter for GIDL [?]. | default | none |
| `glpart1` | `glpart1` | `f64 = 0.5` | - | Parameter for gate current [-]. | default | none |
| `gleak1` | `gleak1` | `f64 = 50.0` | A*V^(-3/2)/C | Parameter for gate current [A*V^(-3/2)/C]. | default | none |
| `gleak2` | `gleak2` | `f64 = 10000000.0` | V^(-1/2)/m | Parameter for gate current [V^(-1/2)/m ]. | default | none |
| `gleak3` | `gleak3` | `f64 = 0.06` | - | Parameter for gate current [-]. | default | none |
| `gleak4` | `gleak4` | `f64 = 4.0` | 1/m | Parameter for gate current [1/m]. | default | none |
| `gleak5` | `gleak5` | `f64 = 7500.0` | V/m | Parameter for gate current [V/m]. | default | none |
| `gleak6` | `gleak6` | `f64 = 0.25` | V | Parameter for gate current [V]. | default | none |
| `gleak7` | `gleak7` | `f64 = 1e-06` | m^2 | Parameter for gate current [m^2]. | default | none |
| `glksd1` | `glksd1` | `f64 = 1e-15` | A*m/V^2 | Parameter for gate current [A*m/V^2]. | default | none |
| `glksd2` | `glksd2` | `f64 = 5000000.0` | 1/(V*m) | Parameter for gate current [1/(V*m)]. | default | none |
| `glksd3` | `glksd3` | `f64 = -5000000.0` | 1/m | Parameter for gate current [1/m]. | default | none |
| `glkb1` | `glkb1` | `f64 = 5e-16` | A/V^2 | Parameter for gate current [A/V^2]. | default | none |
| `glkb2` | `glkb2` | `f64 = 1.0` | m/V | Parameter for gate current [m/V]. | default | none |
| `glkb3` | `glkb3` | `f64 = 0.0` | V | Parameter for gate current [V]. | default | none |
| `egig` | `egig` | `f64 = 0.0` | V | Parameter for gate current [V]. | default | none |
| `igtemp2` | `igtemp2` | `f64 = 0.0` | V*k | Parameter for gate current [V*k]. | default | none |
| `igtemp3` | `igtemp3` | `f64 = 0.0` | V*k^2 | Parameter for gate current [V*k^2]. | default | none |
| `vzadd0` | `vzadd0` | `f64 = 0.01` | V | Vzadd at Vds=0 [V]. | default | none |
| `pzadd0` | `pzadd0` | `f64 = 0.005` | V | Pzadd at Vds=0 [V]. | default | none |
| `nftrp` | `nftrp` | `f64 = 10000000000.0` | 1/(eV cm^3) | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `nfalp` | `nfalp` | `f64 = 1e-19` | cm s | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `cit` | `cit` | `f64 = 0.0` | F/(cm^2) | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `falph` | `falph` | `f64 = 1.0` | — | Parameter for 1/f noise. | default | none |
| `kappa` | `kappa` | `f64 = 3.9` | — | Dielectric constant for high-k stacked gate. | default | none |
| `pthrou` | `pthrou` | `f64 = 0.0` | - | Modify subthreshold slope [-]. | default | none |
| `vdiffj` | `vdiffj` | `f64 = 0.0006` | V | Threshold voltage for S/D junction diode [V]. | default | none |
| `dly1` | `dly1` | `f64 = 1e-10` | - | Parameter for transit time [-]. | default | none |
| `dly2` | `dly2` | `f64 = 0.7` | - | Parameter for transit time [-]. | default | none |
| `dly3` | `dly3` | `f64 = 8e-07` | s/F | Parameter for transforming bulk charge [s/F]. | default | none |
| `dlyov` | `dlyov` | `f64 = 0.0` | s/F | Parameter for transforming overlap charge [s/F]. | default | none |
| `tnom` | `tnom` | `f64 = 27.0` | °C | Nominal temperature, in degrees Celsius (spec 22.13 rule 10): ngspice's table says [K], but `hsmhvset.c` 1445 adds 273.15 to it. | default (`hsmhvset.c` 360 sets 27 when not given, not the run's nominal temperature) | none |
| `ovslp` | `ovslp` | `f64 = 2.1e-07` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `ovmag` | `ovmag` | `f64 = 0.6` | V | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `gbmin` | `gbmin` | `f64 = 1e-12` | S | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `ibpc1` | `ibpc1` | `f64 = 0.0` | Ω | Parameter for impact-ionization induced bulk potential change. | default | none |
| `ibpc2` | `ibpc2` | `f64 = 0.0` | 1/V | Parameter for impact-ionization induced bulk potential change. | default | none |
| `mphdfm` | `mphdfm` | `f64 = -0.3` | — | NSUBCDFM dependence of phonon scattering for DFM. | default | none |
| `rdvg11` | `rdvg11` | `f64 = 0.0` | V | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rdvg12` | `rdvg12` | `f64 = 100.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rth0` | `rth0` | `f64 = 0.1` | K m/W | Thermal resistance. | default | none |
| `cth0` | `cth0` | `f64 = 1e-07` | J/K | Thermal capacitance. | default | none |
| `powrat` | `powrat` | `f64 = 1.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rthtemp1` | `rthtemp1` | `f64 = 0.0` | 1/K | Thermal resistance. | default | none |
| `rthtemp2` | `rthtemp2` | `f64 = 0.0` | 1/K^2 | Thermal resistance. | default | none |
| `prattemp1` | `prattemp1` | `f64 = 0.0` | 1/K | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `prattemp2` | `prattemp2` | `f64 = 0.0` | 1/K^2 | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `tcjbd` | `tcjbd` | `f64 = 0.0` | 1/K | Temperature dependence of cjbd. | default | none |
| `tcjbs` | `tcjbs` | `f64 = 0.0` | 1/K | Temperature dependence of cjbs. | default | none |
| `tcjbdsw` | `tcjbdsw` | `f64 = 0.0` | 1/K | Temperature dependence of cjbdsw. | default | none |
| `tcjbssw` | `tcjbssw` | `f64 = 0.0` | 1/K | Temperature dependence of cjbssw. | default | none |
| `tcjbdswg` | `tcjbdswg` | `f64 = 0.0` | 1/K | Temperature dependence of cjbdswg. | default | none |
| `tcjbsswg` | `tcjbsswg` | `f64 = 0.0` | 1/K | Temperature dependence of cjbsswg. | default | none |
| `qdftvd` | `qdftvd` | `f64 = 1.0` | — | Qdrift Vd dependence. | default | none |
| `rdvd` | `rdvd` | `f64 = 0.07` | 1/V | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rdvb` | `rdvb` | `f64 = 0.0` | 1/V | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rd20` | `rd20` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rd21` | `rd21` | `f64 = 1.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rd22` | `rd22` | `f64 = 0.0` | 1/V | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rd22d` | `rd22d` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rd23` | `rd23` | `f64 = 0.005` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rd24` | `rd24` | `f64 = 0.0` | 1/V | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rd25` | `rd25` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rd26` | `rd26` | `Option<f64>` | — | Alias for qovsm. | option | none |
| `rdvdl` | `rdvdl` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rdvdlp` | `rdvdlp` | `f64 = 1.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rdvds` | `rdvds` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rdvdsp` | `rdvdsp` | `f64 = 1.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rd23l` | `rd23l` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rd23lp` | `rd23lp` | `f64 = 1.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rd23s` | `rd23s` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rd23sp` | `rd23sp` | `f64 = 1.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rds` | `rds` | `f64 = 0.0` | Ω m | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rdsp` | `rdsp` | `f64 = 1.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `qovsm` | `qovsm` | `f64 = 0.2` | — | Smoothing Qover at depletion/inversion transition. | default | none |
| `ldrift` | `ldrift` | `Option<f64>` | m | Alias for ldrift2. | option | none |
| `rdtemp1` | `rdtemp1` | `f64 = 0.0` | 1/K | Temperature-dependence of Rd. | default | none |
| `rdtemp2` | `rdtemp2` | `f64 = 0.0` | 1/K^2 | Temperature-dependence of Rd. | default | none |
| `rth0r` | `rth0r` | `f64 = 0.0` | — | Heat radiation for SHE. | default | none |
| `rdvdtemp1` | `rdvdtemp1` | `f64 = 0.0` | 1/K | Temperature-dependence of RDVD. | default | none |
| `rdvdtemp2` | `rdvdtemp2` | `f64 = 0.0` | 1/K^2 | Temperature-dependence of RDVD. | default | none |
| `rth0w` | `rth0w` | `f64 = 0.0` | — | Width-dependence of RTH0. | default | none |
| `rth0wp` | `rth0wp` | `f64 = 1.0` | — | Width-dependence of RTH0. | default | none |
| `rth0nf` | `rth0nf` | `f64 = 0.0` | — | Nf-dependence of RTH0. | default | none |
| `cvdsover` | `cvdsover` | `f64 = 0.0` | — | Vds drop along the overlap. | default | none |
| `rdvsub` | `rdvsub` | `f64 = 1.0` | — | Model parameter for the substrate effect. | default | none |
| `rdvdsub` | `rdvdsub` | `f64 = 0.3` | — | Model parameter for the substrate effect. | default | none |
| `ddrift` | `ddrift` | `f64 = 1e-06` | m | Model parameter for the substrate effect. | default | none |
| `vbisub` | `vbisub` | `f64 = 0.7` | V | Model parameter for the substrate effect. | default | none |
| `nsubsub` | `nsubsub` | `f64 = 1000000000000000.0` | 1/cm^3 | Model parameter for the substrate effect. | default | none |
| `shemax` | `shemax` | `f64 = 500.0` | C | Maximum rise temperatue for SHE [C]. | default | none |
| `lmin` | `lmin` | `f64 = 0.0` | m | Minimum length for the model. | default | none |
| `lmax` | `lmax` | `f64 = 1.0` | m | Maximum length for the model. | default | none |
| `wmin` | `wmin` | `f64 = 0.0` | m | Minimum width for the model. | default | none |
| `wmax` | `wmax` | `f64 = 1.0` | m | Maximum width for the model. | default | none |
| `lbinn` | `lbinn` | `f64 = 1.0` | — | L modulation coefficient for binning. | default | none |
| `wbinn` | `wbinn` | `f64 = 1.0` | — | W modulation coefficient for binning. | default | none |
| `lvmax` | `lvmax` | `f64 = 0.0` | (cm/s) µm^lbinn | Length dependence of vmax. | default | none |
| `lbgtmp1` | `lbgtmp1` | `f64 = 0.0` | (V/K) µm^lbinn | Length dependence of bgtmp1. | default | none |
| `lbgtmp2` | `lbgtmp2` | `f64 = 0.0` | (V/K^2) µm^lbinn | Length dependence of bgtmp2. | default | none |
| `leg0` | `leg0` | `f64 = 0.0` | eV µm^lbinn | Length dependence of eg0. | default | none |
| `lvfbover` | `lvfbover` | `f64 = 0.0` | V µm^lbinn | Length dependence of vfbover. | default | none |
| `lnover` | `lnover` | `f64 = 0.0` | (1/cm^3) µm^lbinn | Length dependence of nover. | default | none |
| `lnovers` | `lnovers` | `f64 = 0.0` | (1/cm^3) µm^lbinn | Length dependence of nover on source size. | default | none |
| `lwl2` | `lwl2` | `f64 = 0.0` | µm^lbinn | Length dependence of wl2. | default | none |
| `lvfbc` | `lvfbc` | `f64 = 0.0` | V µm^lbinn | Length dependence of vfbc. | default | none |
| `lnsubc` | `lnsubc` | `f64 = 0.0` | (1/cm^3) µm^lbinn | Length dependence of nsubc. | default | none |
| `lnsubp` | `lnsubp` | `f64 = 0.0` | (1/cm^3) µm^lbinn | Length dependence of nsubp. | default | none |
| `lscp1` | `lscp1` | `f64 = 0.0` | - µm^lbinn | Length dependence of scp1. | default | none |
| `lscp2` | `lscp2` | `f64 = 0.0` | (1/V) µm^lbinn | Length dependence of scp2. | default | none |
| `lscp3` | `lscp3` | `f64 = 0.0` | (m/V) µm^lbinn | Length dependence of scp3. | default | none |
| `lsc1` | `lsc1` | `f64 = 0.0` | - µm^lbinn | Length dependence of sc1. | default | none |
| `lsc2` | `lsc2` | `f64 = 0.0` | (1/V) µm^lbinn | Length dependence of sc2. | default | none |
| `lsc3` | `lsc3` | `f64 = 0.0` | (m/V) µm^lbinn | Length dependence of sc3. | default | none |
| `lpgd1` | `lpgd1` | `f64 = 0.0` | V µm^lbinn | Length dependence of pgd1. | default | none |
| `lpgd3` | `lpgd3` | `f64 = 0.0` | - µm^lbinn | Length dependence of pgd3. | default | none |
| `lndep` | `lndep` | `f64 = 0.0` | - µm^lbinn | Length dependence of ndep. | default | none |
| `lninv` | `lninv` | `f64 = 0.0` | - µm^lbinn | Length dependence of ninv. | default | none |
| `lmuecb0` | `lmuecb0` | `f64 = 0.0` | (cm^2/Vs) µm^lbinn | Length dependence of muecb0. | default | none |
| `lmuecb1` | `lmuecb1` | `f64 = 0.0` | (cm^2/Vs) µm^lbinn | Length dependence of muecb1. | default | none |
| `lmueph1` | `lmueph1` | `f64 = 0.0` | (cm^2/(V s)) µm^lbinn | Length dependence of mueph1. | default | none |
| `lvtmp` | `lvtmp` | `f64 = 0.0` | V µm^lbinn | Length dependence of vtmp. | default | none |
| `lwvth0` | `lwvth0` | `f64 = 0.0` | (V μm) µm^lbinn | Length dependence of wvth0. | default | none |
| `lmuesr1` | `lmuesr1` | `f64 = 0.0` | - µm^lbinn | Length dependence of muesr1. | default | none |
| `lmuetmp` | `lmuetmp` | `f64 = 0.0` | - µm^lbinn | Length dependence of muetmp. | default | none |
| `lsub1` | `lsub1` | `f64 = 0.0` | (1/V) µm^lbinn | Length dependence of sub1. | default | none |
| `lsub2` | `lsub2` | `f64 = 0.0` | V µm^lbinn | Length dependence of sub2. | default | none |
| `lsvds` | `lsvds` | `f64 = 0.0` | µm^lbinn | Length dependence of svds. | default | none |
| `lsvbs` | `lsvbs` | `f64 = 0.0` | µm^lbinn | Length dependence of svbs. | default | none |
| `lsvgs` | `lsvgs` | `f64 = 0.0` | µm^lbinn | Length dependence of svgs. | default | none |
| `lfn1` | `lfn1` | `f64 = 0.0` | µm^lbinn | Length dependence of fn1. | default | none |
| `lfn2` | `lfn2` | `f64 = 0.0` | µm^lbinn | Length dependence of fn2. | default | none |
| `lfn3` | `lfn3` | `f64 = 0.0` | µm^lbinn | Length dependence of fn3. | default | none |
| `lfvbs` | `lfvbs` | `f64 = 0.0` | µm^lbinn | Length dependence of fvbs. | default | none |
| `lnsti` | `lnsti` | `f64 = 0.0` | (1/cm^3) µm^lbinn | Length dependence of nsti. | default | none |
| `lwsti` | `lwsti` | `f64 = 0.0` | m µm^lbinn | Length dependence of wsti. | default | none |
| `lscsti1` | `lscsti1` | `f64 = 0.0` | - µm^lbinn | Length dependence of scsti1. | default | none |
| `lscsti2` | `lscsti2` | `f64 = 0.0` | (1/V) µm^lbinn | Length dependence of scsti2. | default | none |
| `lvthsti` | `lvthsti` | `f64 = 0.0` | V µm^lbinn | Length dependence of vthsti. | default | none |
| `lmuesti1` | `lmuesti1` | `f64 = 0.0` | µm^lbinn | Length dependence of muesti1. | default | none |
| `lmuesti2` | `lmuesti2` | `f64 = 0.0` | µm^lbinn | Length dependence of muesti2. | default | none |
| `lmuesti3` | `lmuesti3` | `f64 = 0.0` | µm^lbinn | Length dependence of muesti3. | default | none |
| `lnsubpsti1` | `lnsubpsti1` | `f64 = 0.0` | µm^lbinn | Length dependence of nsubpsti1. | default | none |
| `lnsubpsti2` | `lnsubpsti2` | `f64 = 0.0` | m µm^lbinn | Length dependence of nsubpsti2. | default | none |
| `lnsubpsti3` | `lnsubpsti3` | `f64 = 0.0` | µm^lbinn | Length dependence of nsubpsti3. | default | none |
| `lcgso` | `lcgso` | `f64 = 0.0` | (F/m) µm^lbinn | Length dependence of cgso. | default | none |
| `lcgdo` | `lcgdo` | `f64 = 0.0` | (F/m) µm^lbinn | Length dependence of cgdo. | default | none |
| `ljs0` | `ljs0` | `f64 = 0.0` | (A/m^2) µm^lbinn | Length dependence of js0. | default | none |
| `ljs0sw` | `ljs0sw` | `f64 = 0.0` | (A/m) µm^lbinn | Length dependence of js0sw. | default | none |
| `lnj` | `lnj` | `f64 = 0.0` | - µm^lbinn | Length dependence of nj. | default | none |
| `lcisbk` | `lcisbk` | `f64 = 0.0` | A µm^lbinn | Length dependence of cisbk. | default | none |
| `lclm1` | `lclm1` | `f64 = 0.0` | - µm^lbinn | Length dependence of clm1. | default | none |
| `lclm2` | `lclm2` | `f64 = 0.0` | (1/m) µm^lbinn | Length dependence of clm2. | default | none |
| `lclm3` | `lclm3` | `f64 = 0.0` | - µm^lbinn | Length dependence of clm3. | default | none |
| `lwfc` | `lwfc` | `f64 = 0.0` | (m*F/(cm^2)) µm^lbinn | Length dependence of wfc. | default | none |
| `lgidl1` | `lgidl1` | `f64 = 0.0` | ? µm^lbinn | Length dependence of gidl1. | default | none |
| `lgidl2` | `lgidl2` | `f64 = 0.0` | ? µm^lbinn | Length dependence of gidl2. | default | none |
| `lgleak1` | `lgleak1` | `f64 = 0.0` | (A*V^(-3/2)/C) µm^lbinn | Length dependence of gleak1. | default | none |
| `lgleak2` | `lgleak2` | `f64 = 0.0` | (V^(-1/2)/m) µm^lbinn | Length dependence of gleak2. | default | none |
| `lgleak3` | `lgleak3` | `f64 = 0.0` | - µm^lbinn | Length dependence of gleak3. | default | none |
| `lgleak6` | `lgleak6` | `f64 = 0.0` | V µm^lbinn | Length dependence of gleak6. | default | none |
| `lglksd1` | `lglksd1` | `f64 = 0.0` | (A*m/V^2) µm^lbinn | Length dependence of glksd1. | default | none |
| `lglksd2` | `lglksd2` | `f64 = 0.0` | (1/(V*m)) µm^lbinn | Length dependence of glksd2. | default | none |
| `lglkb1` | `lglkb1` | `f64 = 0.0` | (A/V^2) µm^lbinn | Length dependence of glkb1. | default | none |
| `lglkb2` | `lglkb2` | `f64 = 0.0` | (m/V) µm^lbinn | Length dependence of glkb2. | default | none |
| `lnftrp` | `lnftrp` | `f64 = 0.0` | (1/(eV cm^3)) µm^lbinn | Length dependence of nftrp. | default | none |
| `lnfalp` | `lnfalp` | `f64 = 0.0` | (cm s) µm^lbinn | Length dependence of nfalp. | default | none |
| `lpthrou` | `lpthrou` | `f64 = 0.0` | - µm^lbinn | Length dependence of pthrou. | default | none |
| `lvdiffj` | `lvdiffj` | `f64 = 0.0` | V µm^lbinn | Length dependence of vdiffj. | default | none |
| `libpc1` | `libpc1` | `f64 = 0.0` | Ω µm^lbinn | Length dependence of ibpc1. | default | none |
| `libpc2` | `libpc2` | `f64 = 0.0` | (1/V) µm^lbinn | Length dependence of ibpc2. | default | none |
| `lcgbo` | `lcgbo` | `f64 = 0.0` | (F/m) µm^lbinn | Length dependence of cgbo. | default | none |
| `lcvdsover` | `lcvdsover` | `f64 = 0.0` | µm^lbinn | Length dependence of cvdsover. | default | none |
| `lfalph` | `lfalph` | `f64 = 0.0` | µm^lbinn | Length dependence of falph. | default | none |
| `lnpext` | `lnpext` | `f64 = 0.0` | (1/cm^3) µm^lbinn | Length dependence of npext. | default | none |
| `lpowrat` | `lpowrat` | `f64 = 0.0` | µm^lbinn | Length dependence of powrat. | default | none |
| `lrd` | `lrd` | `f64 = 0.0` | (ohm m) µm^lbinn | Length dependence of rd. | default | none |
| `lrd22` | `lrd22` | `f64 = 0.0` | (1/V) µm^lbinn | Length dependence of rd22. | default | none |
| `lrd23` | `lrd23` | `f64 = 0.0` | µm^lbinn | Length dependence of rd23. | default | none |
| `lrd24` | `lrd24` | `f64 = 0.0` | (1/V) µm^lbinn | Length dependence of rd24. | default | none |
| `lrdict1` | `lrdict1` | `f64 = 0.0` | µm^lbinn | Length dependence of rdict1. | default | none |
| `lrdov13` | `lrdov13` | `f64 = 0.0` | µm^lbinn | Length dependence of rdov13. | default | none |
| `lrdslp1` | `lrdslp1` | `f64 = 0.0` | µm^lbinn | Length dependence of rdslp1. | default | none |
| `lrdvb` | `lrdvb` | `f64 = 0.0` | (1/V) µm^lbinn | Length dependence of rdvb. | default | none |
| `lrdvd` | `lrdvd` | `f64 = 0.0` | (1/V) µm^lbinn | Length dependence of rdvd. | default | none |
| `lrdvg11` | `lrdvg11` | `f64 = 0.0` | V µm^lbinn | Length dependence of rdvg11. | default | none |
| `lrs` | `lrs` | `f64 = 0.0` | (ohm m) µm^lbinn | Length dependence of rs. | default | none |
| `lrth0` | `lrth0` | `f64 = 0.0` | (K m/W) µm^lbinn | Length dependence of rth0. | default | none |
| `lvover` | `lvover` | `f64 = 0.0` | m^{voverp} µm^lbinn | Length dependence of vover. | default | none |
| `wvmax` | `wvmax` | `f64 = 0.0` | (cm/s) µm^wbinn | Width dependence of vmax. | default | none |
| `wbgtmp1` | `wbgtmp1` | `f64 = 0.0` | (V/K) µm^wbinn | Width dependence of bgtmp1. | default | none |
| `wbgtmp2` | `wbgtmp2` | `f64 = 0.0` | (V/K^2) µm^wbinn | Width dependence of bgtmp2. | default | none |
| `weg0` | `weg0` | `f64 = 0.0` | eV µm^wbinn | Width dependence of eg0. | default | none |
| `wvfbover` | `wvfbover` | `f64 = 0.0` | V µm^wbinn | Width dependence of vfbover. | default | none |
| `wnover` | `wnover` | `f64 = 0.0` | (1/cm^3) µm^wbinn | Width dependence of nover. | default | none |
| `wnovers` | `wnovers` | `f64 = 0.0` | (1/cm^3) µm^wbinn | Width dependence of novers on source size. | default | none |
| `wwl2` | `wwl2` | `f64 = 0.0` | µm^wbinn | Width dependence of wl2. | default | none |
| `wvfbc` | `wvfbc` | `f64 = 0.0` | V µm^wbinn | Width dependence of vfbc. | default | none |
| `wnsubc` | `wnsubc` | `f64 = 0.0` | (1/cm^3) µm^wbinn | Width dependence of nsubc. | default | none |
| `wnsubp` | `wnsubp` | `f64 = 0.0` | (1/cm^3) µm^wbinn | Width dependence of nsubp. | default | none |
| `wscp1` | `wscp1` | `f64 = 0.0` | - µm^wbinn | Width dependence of scp1. | default | none |
| `wscp2` | `wscp2` | `f64 = 0.0` | (1/V) µm^wbinn | Width dependence of scp2. | default | none |
| `wscp3` | `wscp3` | `f64 = 0.0` | (m/V) µm^wbinn | Width dependence of scp3. | default | none |
| `wsc1` | `wsc1` | `f64 = 0.0` | - µm^wbinn | Width dependence of sc1. | default | none |
| `wsc2` | `wsc2` | `f64 = 0.0` | (1/V) µm^wbinn | Width dependence of sc2. | default | none |
| `wsc3` | `wsc3` | `f64 = 0.0` | (m/V) µm^wbinn | Width dependence of sc3. | default | none |
| `wpgd1` | `wpgd1` | `f64 = 0.0` | V µm^wbinn | Width dependence of pgd1. | default | none |
| `wpgd3` | `wpgd3` | `f64 = 0.0` | - µm^wbinn | Width dependence of pgd3. | default | none |
| `wndep` | `wndep` | `f64 = 0.0` | - µm^wbinn | Width dependence of ndep. | default | none |
| `wninv` | `wninv` | `f64 = 0.0` | - µm^wbinn | Width dependence of ninv. | default | none |
| `wmuecb0` | `wmuecb0` | `f64 = 0.0` | (cm^2/Vs) µm^wbinn | Width dependence of muecb0. | default | none |
| `wmuecb1` | `wmuecb1` | `f64 = 0.0` | (cm^2/Vs) µm^wbinn | Width dependence of muecb1. | default | none |
| `wmueph1` | `wmueph1` | `f64 = 0.0` | (cm^2/(V s)) µm^wbinn | Width dependence of mueph1. | default | none |
| `wvtmp` | `wvtmp` | `f64 = 0.0` | V µm^wbinn | Width dependence of vtmp. | default | none |
| `wwvth0` | `wwvth0` | `f64 = 0.0` | (V μm) µm^wbinn | Width dependence of wvth0. | default | none |
| `wmuesr1` | `wmuesr1` | `f64 = 0.0` | - µm^wbinn | Width dependence of muesr1. | default | none |
| `wmuetmp` | `wmuetmp` | `f64 = 0.0` | - µm^wbinn | Width dependence of muetmp. | default | none |
| `wsub1` | `wsub1` | `f64 = 0.0` | (1/V) µm^wbinn | Width dependence of sub1. | default | none |
| `wsub2` | `wsub2` | `f64 = 0.0` | V µm^wbinn | Width dependence of sub2. | default | none |
| `wsvds` | `wsvds` | `f64 = 0.0` | µm^wbinn | Width dependence of svds. | default | none |
| `wsvbs` | `wsvbs` | `f64 = 0.0` | µm^wbinn | Width dependence of svbs. | default | none |
| `wsvgs` | `wsvgs` | `f64 = 0.0` | µm^wbinn | Width dependence of svgs. | default | none |
| `wfn1` | `wfn1` | `f64 = 0.0` | µm^wbinn | Width dependence of fn1. | default | none |
| `wfn2` | `wfn2` | `f64 = 0.0` | µm^wbinn | Width dependence of fn2. | default | none |
| `wfn3` | `wfn3` | `f64 = 0.0` | µm^wbinn | Width dependence of fn3. | default | none |
| `wfvbs` | `wfvbs` | `f64 = 0.0` | µm^wbinn | Width dependence of fvbs. | default | none |
| `wnsti` | `wnsti` | `f64 = 0.0` | (1/cm^3) µm^wbinn | Width dependence of nsti. | default | none |
| `wwsti` | `wwsti` | `f64 = 0.0` | m µm^wbinn | Width dependence of wsti. | default | none |
| `wscsti1` | `wscsti1` | `f64 = 0.0` | - µm^wbinn | Width dependence of scsti1. | default | none |
| `wscsti2` | `wscsti2` | `f64 = 0.0` | (1/V) µm^wbinn | Width dependence of scsti2. | default | none |
| `wvthsti` | `wvthsti` | `f64 = 0.0` | V µm^wbinn | Width dependence of vthsti. | default | none |
| `wmuesti1` | `wmuesti1` | `f64 = 0.0` | µm^wbinn | Width dependence of muesti1. | default | none |
| `wmuesti2` | `wmuesti2` | `f64 = 0.0` | µm^wbinn | Width dependence of muesti2. | default | none |
| `wmuesti3` | `wmuesti3` | `f64 = 0.0` | µm^wbinn | Width dependence of muesti3. | default | none |
| `wnsubpsti1` | `wnsubpsti1` | `f64 = 0.0` | µm^wbinn | Width dependence of nsubpsti1. | default | none |
| `wnsubpsti2` | `wnsubpsti2` | `f64 = 0.0` | m µm^wbinn | Width dependence of nsubpsti2. | default | none |
| `wnsubpsti3` | `wnsubpsti3` | `f64 = 0.0` | µm^wbinn | Width dependence of nsubpsti3. | default | none |
| `wcgso` | `wcgso` | `f64 = 0.0` | (F/m) µm^wbinn | Width dependence of cgso. | default | none |
| `wcgdo` | `wcgdo` | `f64 = 0.0` | (F/m) µm^wbinn | Width dependence of cgdo. | default | none |
| `wjs0` | `wjs0` | `f64 = 0.0` | (A/m^2) µm^wbinn | Width dependence of js0. | default | none |
| `wjs0sw` | `wjs0sw` | `f64 = 0.0` | (A/m) µm^wbinn | Width dependence of js0sw. | default | none |
| `wnj` | `wnj` | `f64 = 0.0` | - µm^wbinn | Width dependence of nj. | default | none |
| `wcisbk` | `wcisbk` | `f64 = 0.0` | A µm^wbinn | Width dependence of cisbk. | default | none |
| `wclm1` | `wclm1` | `f64 = 0.0` | - µm^wbinn | Width dependence of clm1. | default | none |
| `wclm2` | `wclm2` | `f64 = 0.0` | (1/m) µm^wbinn | Width dependence of clm2. | default | none |
| `wclm3` | `wclm3` | `f64 = 0.0` | - µm^wbinn | Width dependence of clm3. | default | none |
| `wwfc` | `wwfc` | `f64 = 0.0` | (m*F/(cm^2)) µm^wbinn | Width dependence of wfc. | default | none |
| `wgidl1` | `wgidl1` | `f64 = 0.0` | ? µm^wbinn | Width dependence of gidl1. | default | none |
| `wgidl2` | `wgidl2` | `f64 = 0.0` | ? µm^wbinn | Width dependence of gidl2. | default | none |
| `wgleak1` | `wgleak1` | `f64 = 0.0` | (A*V^(-3/2)/C) µm^wbinn | Width dependence of gleak1. | default | none |
| `wgleak2` | `wgleak2` | `f64 = 0.0` | (V^(-1/2)/m) µm^wbinn | Width dependence of gleak2. | default | none |
| `wgleak3` | `wgleak3` | `f64 = 0.0` | - µm^wbinn | Width dependence of gleak3. | default | none |
| `wgleak6` | `wgleak6` | `f64 = 0.0` | V µm^wbinn | Width dependence of gleak6. | default | none |
| `wglksd1` | `wglksd1` | `f64 = 0.0` | (A*m/V^2) µm^wbinn | Width dependence of glksd1. | default | none |
| `wglksd2` | `wglksd2` | `f64 = 0.0` | (1/(V*m)) µm^wbinn | Width dependence of glksd2. | default | none |
| `wglkb1` | `wglkb1` | `f64 = 0.0` | (A/V^2) µm^wbinn | Width dependence of glkb1. | default | none |
| `wglkb2` | `wglkb2` | `f64 = 0.0` | (m/V) µm^wbinn | Width dependence of glkb2. | default | none |
| `wnftrp` | `wnftrp` | `f64 = 0.0` | (1/(eV cm^3)) µm^wbinn | Width dependence of nftrp. | default | none |
| `wnfalp` | `wnfalp` | `f64 = 0.0` | (cm s) µm^wbinn | Width dependence of nfalp. | default | none |
| `wpthrou` | `wpthrou` | `f64 = 0.0` | - µm^wbinn | Width dependence of pthrou. | default | none |
| `wvdiffj` | `wvdiffj` | `f64 = 0.0` | V µm^wbinn | Width dependence of vdiffj. | default | none |
| `wibpc1` | `wibpc1` | `f64 = 0.0` | Ω µm^wbinn | Width dependence of ibpc1. | default | none |
| `wibpc2` | `wibpc2` | `f64 = 0.0` | (1/V) µm^wbinn | Width dependence of ibpc2. | default | none |
| `wcgbo` | `wcgbo` | `f64 = 0.0` | (F/m) µm^wbinn | Width dependence of cgbo. | default | none |
| `wcvdsover` | `wcvdsover` | `f64 = 0.0` | µm^wbinn | Width dependence of cvdsover. | default | none |
| `wfalph` | `wfalph` | `f64 = 0.0` | µm^wbinn | Width dependence of falph. | default | none |
| `wnpext` | `wnpext` | `f64 = 0.0` | (1/cm^3) µm^wbinn | Width dependence of npext. | default | none |
| `wpowrat` | `wpowrat` | `f64 = 0.0` | µm^wbinn | Width dependence of powrat. | default | none |
| `wrd` | `wrd` | `f64 = 0.0` | (ohm m) µm^wbinn | Width dependence of rd. | default | none |
| `wrd22` | `wrd22` | `f64 = 0.0` | (1/V) µm^wbinn | Width dependence of rd22. | default | none |
| `wrd23` | `wrd23` | `f64 = 0.0` | µm^wbinn | Width dependence of rd23. | default | none |
| `wrd24` | `wrd24` | `f64 = 0.0` | (1/V) µm^wbinn | Width dependence of rd24. | default | none |
| `wrdict1` | `wrdict1` | `f64 = 0.0` | µm^wbinn | Width dependence of rdict1. | default | none |
| `wrdov13` | `wrdov13` | `f64 = 0.0` | µm^wbinn | Width dependence of rdov13. | default | none |
| `wrdslp1` | `wrdslp1` | `f64 = 0.0` | µm^wbinn | Width dependence of rdslp1. | default | none |
| `wrdvb` | `wrdvb` | `f64 = 0.0` | (1/V) µm^wbinn | Width dependence of rdvb. | default | none |
| `wrdvd` | `wrdvd` | `f64 = 0.0` | (1/V) µm^wbinn | Width dependence of rdvd. | default | none |
| `wrdvg11` | `wrdvg11` | `f64 = 0.0` | V µm^wbinn | Width dependence of rdvg11. | default | none |
| `wrs` | `wrs` | `f64 = 0.0` | (ohm m) µm^wbinn | Width dependence of rs. | default | none |
| `wrth0` | `wrth0` | `f64 = 0.0` | (K m/W) µm^wbinn | Width dependence of rth0. | default | none |
| `wvover` | `wvover` | `f64 = 0.0` | m^{voverp} µm^wbinn | Width dependence of vover. | default | none |
| `pvmax` | `pvmax` | `f64 = 0.0` | (cm/s) µm^(lbinn+wbinn) | Cross-term dependence of vmax. | default | none |
| `pbgtmp1` | `pbgtmp1` | `f64 = 0.0` | (V/K) µm^(lbinn+wbinn) | Cross-term dependence of bgtmp1. | default | none |
| `pbgtmp2` | `pbgtmp2` | `f64 = 0.0` | (V/K^2) µm^(lbinn+wbinn) | Cross-term dependence of bgtmp2. | default | none |
| `peg0` | `peg0` | `f64 = 0.0` | eV µm^(lbinn+wbinn) | Cross-term dependence of eg0. | default | none |
| `pvfbover` | `pvfbover` | `f64 = 0.0` | V µm^(lbinn+wbinn) | Cross-term dependence of vfbover. | default | none |
| `pnover` | `pnover` | `f64 = 0.0` | (1/cm^3) µm^(lbinn+wbinn) | Cross-term dependence of nover. | default | none |
| `pnovers` | `pnovers` | `f64 = 0.0` | (1/cm^3) µm^(lbinn+wbinn) | Cross-term dependence of nover on source size. | default | none |
| `pwl2` | `pwl2` | `f64 = 0.0` | µm^(lbinn+wbinn) | Cross-term dependence of wl2. | default | none |
| `pvfbc` | `pvfbc` | `f64 = 0.0` | V µm^(lbinn+wbinn) | Cross-term dependence of vfbc. | default | none |
| `pnsubc` | `pnsubc` | `f64 = 0.0` | (1/cm^3) µm^(lbinn+wbinn) | Cross-term dependence of nsubc. | default | none |
| `pnsubp` | `pnsubp` | `f64 = 0.0` | (1/cm^3) µm^(lbinn+wbinn) | Cross-term dependence of nsubp. | default | none |
| `pscp1` | `pscp1` | `f64 = 0.0` | - µm^(lbinn+wbinn) | Cross-term dependence of scp1. | default | none |
| `pscp2` | `pscp2` | `f64 = 0.0` | (1/V) µm^(lbinn+wbinn) | Cross-term dependence of scp2. | default | none |
| `pscp3` | `pscp3` | `f64 = 0.0` | (m/V) µm^(lbinn+wbinn) | Cross-term dependence of scp3. | default | none |
| `psc1` | `psc1` | `f64 = 0.0` | - µm^(lbinn+wbinn) | Cross-term dependence of sc1. | default | none |
| `psc2` | `psc2` | `f64 = 0.0` | (1/V) µm^(lbinn+wbinn) | Cross-term dependence of sc2. | default | none |
| `psc3` | `psc3` | `f64 = 0.0` | (m/V) µm^(lbinn+wbinn) | Cross-term dependence of sc3. | default | none |
| `ppgd1` | `ppgd1` | `f64 = 0.0` | V µm^(lbinn+wbinn) | Cross-term dependence of pgd1. | default | none |
| `ppgd3` | `ppgd3` | `f64 = 0.0` | - µm^(lbinn+wbinn) | Cross-term dependence of pgd3. | default | none |
| `pndep` | `pndep` | `f64 = 0.0` | - µm^(lbinn+wbinn) | Cross-term dependence of ndep. | default | none |
| `pninv` | `pninv` | `f64 = 0.0` | - µm^(lbinn+wbinn) | Cross-term dependence of ninv. | default | none |
| `pmuecb0` | `pmuecb0` | `f64 = 0.0` | (cm^2/Vs) µm^(lbinn+wbinn) | Cross-term dependence of muecb0. | default | none |
| `pmuecb1` | `pmuecb1` | `f64 = 0.0` | (cm^2/Vs) µm^(lbinn+wbinn) | Cross-term dependence of muecb1. | default | none |
| `pmueph1` | `pmueph1` | `f64 = 0.0` | (cm^2/(V s)) µm^(lbinn+wbinn) | Cross-term dependence of mueph1. | default | none |
| `pvtmp` | `pvtmp` | `f64 = 0.0` | V µm^(lbinn+wbinn) | Cross-term dependence of vtmp. | default | none |
| `pwvth0` | `pwvth0` | `f64 = 0.0` | (V μm) µm^(lbinn+wbinn) | Cross-term dependence of wvth0. | default | none |
| `pmuesr1` | `pmuesr1` | `f64 = 0.0` | - µm^(lbinn+wbinn) | Cross-term dependence of muesr1. | default | none |
| `pmuetmp` | `pmuetmp` | `f64 = 0.0` | - µm^(lbinn+wbinn) | Cross-term dependence of muetmp. | default | none |
| `psub1` | `psub1` | `f64 = 0.0` | (1/V) µm^(lbinn+wbinn) | Cross-term dependence of sub1. | default | none |
| `psub2` | `psub2` | `f64 = 0.0` | V µm^(lbinn+wbinn) | Cross-term dependence of sub2. | default | none |
| `psvds` | `psvds` | `f64 = 0.0` | µm^(lbinn+wbinn) | Cross-term dependence of svds. | default | none |
| `psvbs` | `psvbs` | `f64 = 0.0` | µm^(lbinn+wbinn) | Cross-term dependence of svbs. | default | none |
| `psvgs` | `psvgs` | `f64 = 0.0` | µm^(lbinn+wbinn) | Cross-term dependence of svgs. | default | none |
| `pfn1` | `pfn1` | `f64 = 0.0` | µm^(lbinn+wbinn) | Cross-term dependence of fn1. | default | none |
| `pfn2` | `pfn2` | `f64 = 0.0` | µm^(lbinn+wbinn) | Cross-term dependence of fn2. | default | none |
| `pfn3` | `pfn3` | `f64 = 0.0` | µm^(lbinn+wbinn) | Cross-term dependence of fn3. | default | none |
| `pfvbs` | `pfvbs` | `f64 = 0.0` | µm^(lbinn+wbinn) | Cross-term dependence of fvbs. | default | none |
| `pnsti` | `pnsti` | `f64 = 0.0` | (1/cm^3) µm^(lbinn+wbinn) | Cross-term dependence of nsti. | default | none |
| `pwsti` | `pwsti` | `f64 = 0.0` | m µm^(lbinn+wbinn) | Cross-term dependence of wsti. | default | none |
| `pscsti1` | `pscsti1` | `f64 = 0.0` | - µm^(lbinn+wbinn) | Cross-term dependence of scsti1. | default | none |
| `pscsti2` | `pscsti2` | `f64 = 0.0` | (1/V) µm^(lbinn+wbinn) | Cross-term dependence of scsti2. | default | none |
| `pvthsti` | `pvthsti` | `f64 = 0.0` | V µm^(lbinn+wbinn) | Cross-term dependence of vthsti. | default | none |
| `pmuesti1` | `pmuesti1` | `f64 = 0.0` | µm^(lbinn+wbinn) | Cross-term dependence of muesti1. | default | none |
| `pmuesti2` | `pmuesti2` | `f64 = 0.0` | µm^(lbinn+wbinn) | Cross-term dependence of muesti2. | default | none |
| `pmuesti3` | `pmuesti3` | `f64 = 0.0` | µm^(lbinn+wbinn) | Cross-term dependence of muesti3. | default | none |
| `pnsubpsti1` | `pnsubpsti1` | `f64 = 0.0` | µm^(lbinn+wbinn) | Cross-term dependence of nsubpsti1. | default | none |
| `pnsubpsti2` | `pnsubpsti2` | `f64 = 0.0` | m µm^(lbinn+wbinn) | Cross-term dependence of nsubpsti2. | default | none |
| `pnsubpsti3` | `pnsubpsti3` | `f64 = 0.0` | µm^(lbinn+wbinn) | Cross-term dependence of nsubpsti3. | default | none |
| `pcgso` | `pcgso` | `f64 = 0.0` | (F/m) µm^(lbinn+wbinn) | Cross-term dependence of cgso. | default | none |
| `pcgdo` | `pcgdo` | `f64 = 0.0` | (F/m) µm^(lbinn+wbinn) | Cross-term dependence of cgdo. | default | none |
| `pjs0` | `pjs0` | `f64 = 0.0` | (A/m^2) µm^(lbinn+wbinn) | Cross-term dependence of js0. | default | none |
| `pjs0sw` | `pjs0sw` | `f64 = 0.0` | (A/m) µm^(lbinn+wbinn) | Cross-term dependence of js0sw. | default | none |
| `pnj` | `pnj` | `f64 = 0.0` | - µm^(lbinn+wbinn) | Cross-term dependence of nj. | default | none |
| `pcisbk` | `pcisbk` | `f64 = 0.0` | A µm^(lbinn+wbinn) | Cross-term dependence of cisbk. | default | none |
| `pclm1` | `pclm1` | `f64 = 0.0` | - µm^(lbinn+wbinn) | Cross-term dependence of clm1. | default | none |
| `pclm2` | `pclm2` | `f64 = 0.0` | (1/m) µm^(lbinn+wbinn) | Cross-term dependence of clm2. | default | none |
| `pclm3` | `pclm3` | `f64 = 0.0` | - µm^(lbinn+wbinn) | Cross-term dependence of clm3. | default | none |
| `pwfc` | `pwfc` | `f64 = 0.0` | (m*F/(cm^2)) µm^(lbinn+wbinn) | Cross-term dependence of wfc. | default | none |
| `pgidl1` | `pgidl1` | `f64 = 0.0` | ? µm^(lbinn+wbinn) | Cross-term dependence of gidl1. | default | none |
| `pgidl2` | `pgidl2` | `f64 = 0.0` | ? µm^(lbinn+wbinn) | Cross-term dependence of gidl2. | default | none |
| `pgleak1` | `pgleak1` | `f64 = 0.0` | (A*V^(-3/2)/C) µm^(lbinn+wbinn) | Cross-term dependence of gleak1. | default | none |
| `pgleak2` | `pgleak2` | `f64 = 0.0` | (V^(-1/2)/m) µm^(lbinn+wbinn) | Cross-term dependence of gleak2. | default | none |
| `pgleak3` | `pgleak3` | `f64 = 0.0` | - µm^(lbinn+wbinn) | Cross-term dependence of gleak3. | default | none |
| `pgleak6` | `pgleak6` | `f64 = 0.0` | V µm^(lbinn+wbinn) | Cross-term dependence of gleak6. | default | none |
| `pglksd1` | `pglksd1` | `f64 = 0.0` | (A*m/V^2) µm^(lbinn+wbinn) | Cross-term dependence of glksd1. | default | none |
| `pglksd2` | `pglksd2` | `f64 = 0.0` | (1/(V*m)) µm^(lbinn+wbinn) | Cross-term dependence of glksd2. | default | none |
| `pglkb1` | `pglkb1` | `f64 = 0.0` | (A/V^2) µm^(lbinn+wbinn) | Cross-term dependence of glkb1. | default | none |
| `pglkb2` | `pglkb2` | `f64 = 0.0` | (m/V) µm^(lbinn+wbinn) | Cross-term dependence of glkb2. | default | none |
| `pnftrp` | `pnftrp` | `f64 = 0.0` | (1/(eV cm^3)) µm^(lbinn+wbinn) | Cross-term dependence of nftrp. | default | none |
| `pnfalp` | `pnfalp` | `f64 = 0.0` | (cm s) µm^(lbinn+wbinn) | Cross-term dependence of nfalp. | default | none |
| `ppthrou` | `ppthrou` | `f64 = 0.0` | - µm^(lbinn+wbinn) | Cross-term dependence of pthrou. | default | none |
| `pvdiffj` | `pvdiffj` | `f64 = 0.0` | V µm^(lbinn+wbinn) | Cross-term dependence of vdiffj. | default | none |
| `pibpc1` | `pibpc1` | `f64 = 0.0` | Ω µm^(lbinn+wbinn) | Cross-term dependence of ibpc1. | default | none |
| `pibpc2` | `pibpc2` | `f64 = 0.0` | (1/V) µm^(lbinn+wbinn) | Cross-term dependence of ibpc2. | default | none |
| `pcgbo` | `pcgbo` | `f64 = 0.0` | (F/m) µm^(lbinn+wbinn) | Cross-term dependence of cgbo. | default | none |
| `pcvdsover` | `pcvdsover` | `f64 = 0.0` | µm^(lbinn+wbinn) | Cross-term dependence of cvdsover. | default | none |
| `pfalph` | `pfalph` | `f64 = 0.0` | µm^(lbinn+wbinn) | Cross-term dependence of falph. | default | none |
| `pnpext` | `pnpext` | `f64 = 0.0` | (1/cm^3) µm^(lbinn+wbinn) | Cross-term dependence of npext. | default | none |
| `ppowrat` | `ppowrat` | `f64 = 0.0` | µm^(lbinn+wbinn) | Cross-term dependence of powrat. | default | none |
| `prd` | `prd` | `f64 = 0.0` | (ohm m) µm^(lbinn+wbinn) | Cross-term dependence of rd. | default | none |
| `prd22` | `prd22` | `f64 = 0.0` | (1/V) µm^(lbinn+wbinn) | Cross-term dependence of rd22. | default | none |
| `prd23` | `prd23` | `f64 = 0.0` | µm^(lbinn+wbinn) | Cross-term dependence of rd23. | default | none |
| `prd24` | `prd24` | `f64 = 0.0` | (1/V) µm^(lbinn+wbinn) | Cross-term dependence of rd24. | default | none |
| `prdict1` | `prdict1` | `f64 = 0.0` | µm^(lbinn+wbinn) | Cross-term dependence of rdict1. | default | none |
| `prdov13` | `prdov13` | `f64 = 0.0` | µm^(lbinn+wbinn) | Cross-term dependence of rdov13. | default | none |
| `prdslp1` | `prdslp1` | `f64 = 0.0` | µm^(lbinn+wbinn) | Cross-term dependence of rdslp1. | default | none |
| `prdvb` | `prdvb` | `f64 = 0.0` | (1/V) µm^(lbinn+wbinn) | Cross-term dependence of rdvb. | default | none |
| `prdvd` | `prdvd` | `f64 = 0.0` | (1/V) µm^(lbinn+wbinn) | Cross-term dependence of rdvd. | default | none |
| `prdvg11` | `prdvg11` | `f64 = 0.0` | V µm^(lbinn+wbinn) | Cross-term dependence of rdvg11. | default | none |
| `prs` | `prs` | `f64 = 0.0` | (ohm m) µm^(lbinn+wbinn) | Cross-term dependence of rs. | default | none |
| `prth0` | `prth0` | `f64 = 0.0` | (K m/W) µm^(lbinn+wbinn) | Cross-term dependence of rth0. | default | none |
| `pvover` | `pvover` | `f64 = 0.0` | m^{voverp} µm^(lbinn+wbinn) | Cross-term dependence of vover. | default | none |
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
| `ic` | `ic` | `[Option<f64>; 3] = [None, None, None]` | V | Initial voltages, in ngspice's order: the D-S, G-S, B-S node differences. Each given element holds its branch in the operating point of a transient (section 16 H7); one left out holds nothing. In ngspice a card of k values gives the first k elements. | option, element by element | none |
| `cosubnode` | — | `i32 = 0` | — | ngspice's switch of the fifth node (1 the substrate, 0 the temperature node), bound by the variant module to the value its terminal list needs: 0 for `...` and `...SelfHeating`, 1 for `...Substrate` and `...SubstrateSelfHeating` (a param of the private `...Device` only; ngspice reads it nowhere but in the node assignment, `hsmhvset.c` 923-942, `hsmhv2set.c` 1150-1167, so with four nodes no value changes anything). | structural | none |
| `substrate_port` | — | `bool = false` | — | Whether `sub` is a terminal (the `...Substrate...` variants) or held by the module, bound by the variant module (a param of the private `...Device` only). | structural | `!substrate_port \|\| cosubnode != 0` |
| `thermal_port` | — | `bool = false` | — | Whether `t` is a terminal (the `...SelfHeating` variants) or the module's own temperature node, bound by the variant module (a param of the private `...Device` only). | structural | `!thermal_port \|\| (substrate_port && cosubnode != 0) \|\| (!substrate_port && cosubnode == 0)` |

### The terminal lists of `HisimHv1`

Each list of terminals ngspice accepts is a module (design 3.1 rule 4). Every module below has the params of the table above, row for row, except the structural rows (`cosubnode`, `substrate_port`, `thermal_port`), which it binds; it places the private device module with the terminals it lacks as its own internal nodes. `t` is of the nature `Thermal`; the others are `Electrical`.

| Module | Terminals | ngspice's node list |
| --- | --- | --- |
| `HisimHv1` | `d, g, s, b` | four nodes: no substrate node; with `coselfheat` above 0 the temperature node is the module's own |
| `HisimHv1Substrate` | `d, g, s, b, sub` | five nodes with `cosubnode` 1: the substrate `sub` (the module binds `cosubnode` 1) |
| `HisimHv1SelfHeating` | `d, g, s, b, t` | five nodes with `cosubnode` 0: the fifth is the temperature node `t` (the module binds `cosubnode` 0) |
| `HisimHv1SubstrateSelfHeating` | `d, g, s, b, sub, t` | six nodes (`cosubnode` 1, else ngspice stops): the substrate and the temperature node (the module binds `cosubnode` 1) |

An ngspice instance whose fifth node is ground (`0`) is not `HisimHv1SelfHeating` with `t` on `gnd`, which holds the temperature rise at 0: `hsmhvset.c` 939-942 switches the fifth node to the temperature node only when its number is above 0, so ground stays the substrate node, and with `coselfheat` above 0 lines 947-951 make an internal temperature node. ngspice then takes the substrate bias as 0, not as the voltage of ground against the source (`hsmhvld.c` 402, 1654-1657 read the node only when its number is above 0), so its twin is `HisimHv1Substrate` with `sub` on the source's node; `sub` on `gnd` is that twin only when the source is on ground (measured in ngspice-47: the first gives the same drain current with every terminal lifted 3 V, the second differs there by 1.7 times the contract; HSM-7 of deviations.md).

## `HisimHv2(d, g, s, b)`

ngspice: element `M`, `.model ... nmos|pmos level=73 version=2.x` (`hisimhv2/`). HiSIM_HV 2: version 2 of the high-voltage model, with its own parameter table (the drift-region model `rdrmue`, `rdrvmax`, ..., the symmetric device `cosym`). The equations are written once in the private module `HisimHv2Device(d, g, s, b, sub, t)`; the four terminal lists are the public modules below.

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `polarity` | `nmos`, `pmos` | `MosfetPolarity = MosfetPolarity::Nmos` | — | The type keyword of the model card: `nmos`, `pmos`. | default (ngspice has no default: the card names one) | none |
| `coselfheat` | `coselfheat` | `i32 = 0` | — | Calculation of self heating model. | default (the instance value overrides the model's, one param: design 3.2 rule 3) | none |
| `l` | `l` | `f64 = 2.0e-6` | m | Length. | default | `l + xl - (xld + (ll / C_M2CM.powf(lln)) / (l + xl + lld).powf(lln)) - (xldld.max(0.0) + (ll / C_M2CM.powf(lln)) / (l + xl + lld).powf(lln)) > 0.0` |
| `w` | `w` | `f64 = 5e-06` | m | Width. | default | none |
| `ad` | `ad` | `f64 = 0.0` | m^2 | Drain area. | default | none |
| `as_` | `as` | `f64 = 0.0` | m^2 | Source area. | default | none |
| `pd` | `pd` | `f64 = 0.0` | m | Drain perimeter. | default | none |
| `ps` | `ps` | `f64 = 0.0` | m | Source perimeter. | default | none |
| `nrd` | `nrd` | `f64 = 1.0` | — | Number of squares in drain. | default | none |
| `nrs` | `nrs` | `f64 = 1.0` | — | Number of squares in source. | default | none |
| `dtemp` | `dtemp` | `f64 = 0.0` | K | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `off` | `off` | `bool = false` | — | Device is initially off. | flag | none |
| `corbnet` | `corbnet` | `i32 = 0` | — | Activate body resistance (1) or not (0). | default (the instance value overrides the model's, one param: design 3.2 rule 3) | none |
| `rbpb` | `rbpb` | `f64 = 50.0e0` | Ω | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rbpd` | `rbpd` | `f64 = 50.0e0` | Ω | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rbps` | `rbps` | `f64 = 50.0e0` | Ω | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rbdb` | `rbdb` | `f64 = 50.0e0` | Ω | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rbsb` | `rbsb` | `f64 = 50.0e0` | Ω | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `corg` | `corg` | `i32 = 0` | — | Activate gate resistance (1) or not (0). | default (the instance value overrides the model's, one param: design 3.2 rule 3) | none |
| `ngcon` | `ngcon` | `f64 = 1.0` | — | Number of gate contacts. | default | none |
| `xgw` | `xgw` | `f64 = 0.0` | m | Distance from gate contact to channel edge. | default | none |
| `xgl` | `xgl` | `f64 = 0.0` | m | Offset of gate length due to variation in patterning. | default | none |
| `nf` | `nf` | `f64 = 1.0` | — | Number of fingers. | default | `w / nf + xw - 2.0 * (xwd + (wl / C_M2CM.powf(wln)) / (w / nf + xw + wld).powf(wln)) > 0.0` |
| `sa` | `sa` | `f64 = 0.0` | m | Distance from STI edge to Gate edge [m]. | default | none |
| `sb` | `sb` | `f64 = 0.0` | m | Distance from STI edge to Gate edge [m]. | default | none |
| `sd` | `sd` | `f64 = 0.0` | m | Distance from Gate edge to Gate edge [m]. | default | none |
| `nsubcdfm` | `nsubcdfm` | `Option<f64>` | 1/cm^3 | Constant part of Nsub for DFM [1/cm^3]. | option | none |
| `m` | `m` | `Option<f64>` | - | Multiplication factor [-]. | option | none |
| `subld1` | `subld1` | `f64 = 0.0` | - | Parameter for impact-ionization current in the drift region [-]. | default | none |
| `subld2` | `subld2` | `f64 = 0.0` | m^{-1}*V^{3/2} | Parameter for impact-ionization current in the drift region [m^{-1}*V^{3/2}]. | default | none |
| `lover` | `lover` | `Option<f64>` | m | Overlap length on source side [m]. | option | none |
| `lovers` | `lovers` | `Option<f64>` | m | Overlap length on source side [m]. | option | none |
| `loverld` | `loverld` | `f64 = 1.0e-6` | m | Overlap length on drain side [m]. | default | none |
| `ldrift1` | `ldrift1` | `f64 = 1.0e-6` | m | Parameter for drift region length-1 [m]. | default | none |
| `ldrift2` | `ldrift2` | `f64 = 1.0e-6` | m | Parameter for drift region length-2 [m]. | default | none |
| `ldrift1s` | `ldrift1s` | `Option<f64>` | m | Parameter for drift region length-1 on source side[m]. | option | none |
| `ldrift2s` | `ldrift2s` | `Option<f64>` | m | Parameter for drift region length-2 on source side[m]. | option | none |
| `info` | `info` | `i32 = 0` | — | Information level (for debug, etc.). | default | none |
| `noise` | `noise` | `i32 = 1` | — | Noise model selector. | default (`hsmhv2set.c` sets it to 1 whatever the card says: it changes nothing) | none |
| `show` | `show` | `i32 = 0` | — | Show physical value. | default (ngspice zero-allocates the model; `hsmhv2ld.c` 98 prints the physical values: no equation reads it) | none |
| `corsrd` | `corsrd` | `i32 = 3` | — | Handling of Rs and Rd. | default | none |
| `coiprv` | `coiprv` | `i32 = 1` | — | Use ids_prv as initial guess of Ids (internal flag). | default | none |
| `copprv` | `copprv` | `i32 = 1` | — | Use ps{0/l}_prv as initial guess of Ps{0/l} (internal flag). | default | none |
| `coadov` | `coadov` | `i32 = 1` | — | Add overlap to intrisic. | default | none |
| `coisub` | `coisub` | `i32 = 0` | — | Calculate isub. | default | none |
| `coiigs` | `coiigs` | `i32 = 0` | — | Calculate igate. | default | none |
| `cogidl` | `cogidl` | `i32 = 0` | — | Calculate igidl. | default | none |
| `coovlp` | `coovlp` | `i32 = 1` | — | Calculate overlap charge on the drain side. | default | none |
| `coovlps` | `coovlps` | `Option<i32>` | — | Calculate overlap charge on the source side. | option: left out, 0, or `coovlp` for `cosym` (`hsmhv2set.c` 974-975) | none |
| `coflick` | `coflick` | `i32 = 0` | — | Calculate 1/f noise. | default | none |
| `coisti` | `coisti` | `i32 = 0` | — | Calculate STI. | default | none |
| `conqs` | `conqs` | `i32 = 0` | — | Calculate in nqs mode or qs mode. | default | none |
| `cothrml` | `cothrml` | `i32 = 0` | — | Calculate thermal noise. | default | none |
| `coign` | `coign` | `i32 = 0` | — | Calculate induced gate noise. | default | none |
| `codfm` | `codfm` | `i32 = 0` | — | Calculation of model for DFM. | default | none |
| `coqovsm` | `coqovsm` | `i32 = 1` | — | Select smoothing method of Qover. | default | none |
| `cosym` | `cosym` | `i32 = 0` | — | Model selector for symmetry device. | default | none |
| `cotemp` | `cotemp` | `i32 = 0` | — | Model flag for temperature dependence. | default | none |
| `coldrift` | `coldrift` | `i32 = 1` | — | Selector for Ldrift parameter. | default (`hsmhv2set.c` 183 sets it to 1 whatever the card says and warns when it is given: it changes nothing) | none |
| `cordrift` | `cordrift` | `i32 = 1` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `coerrrep` | `coerrrep` | `i32 = 1` | — | Selector for error report. | default | none |
| `codep` | `codep` | `i32 = 0` | — | Selector for depletion device. | default | none |
| `coddlt` | `coddlt` | `i32 = 1` | — | Selector for DDLT model. | default | none |
| `vbsmin` | `vbsmin` | `f64 = -10.5` | V | Minimum back bias voltage to be treated in hsmhveval [V]. | default | none |
| `vmax` | `vmax` | `f64 = 10000000.0` | cm/s | Saturation velocity [cm/s]. | default | none |
| `vmaxt1` | `vmaxt1` | `f64 = 0.0` | - | Saturation velocity coeff. [-]. | default | none |
| `vmaxt2` | `vmaxt2` | `f64 = 0.0` | - | Saturation velocity coeff. [-]. | default | none |
| `bgtmp1` | `bgtmp1` | `f64 = 9.025e-05` | V/K | First order temp. coeff. for band gap [V/K]. | default | none |
| `bgtmp2` | `bgtmp2` | `f64 = 1e-07` | V/K^2 | Second order temp. coeff. for band gap [V/K^2]. | default | none |
| `eg0` | `eg0` | `f64 = 1.1785` | eV | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `tox` | `tox` | `f64 = 7e-09` | m | Oxide thickness [m]. | default | none |
| `xld` | `xld` | `f64 = 0.0` | m | Lateral diffusion of S/D under the gate [m]. | default | none |
| `xldld` | `xldld` | `f64 = 1e-06` | m | Lateral diffusion of Drain under the gate [m]. | default | none |
| `xwdld` | `xwdld` | `Option<f64>` | m | No description in ngspice's parameter table; the quantity the load function reads under this name. | computed | none |
| `rdov11` | `rdov11` | `f64 = 0.0` | — | Dependence coeff. for overlap length. | default | none |
| `rdov12` | `rdov12` | `f64 = 1.0` | — | Dependence coeff. for overlap length. | default | none |
| `rdov13` | `rdov13` | `f64 = 1.0` | — | Dependence coeff. for overlap length. | default | none |
| `rdslp1` | `rdslp1` | `f64 = 0.0` | — | LDRIFT1 dependence of resistance for CORSRD=1,3. | default | none |
| `rdict1` | `rdict1` | `f64 = 1.0` | — | LDRIFT1 dependence of resistance for CORSRD=1,3. | default | none |
| `rdslp2` | `rdslp2` | `f64 = 1.0` | — | LDRIFT2 dependence of resistance for CORSRD=1,3. | default | none |
| `rdict2` | `rdict2` | `f64 = 0.0` | — | LDRIFT2 dependence of resistance for CORSRD=1,3. | default | none |
| `subld1l` | `subld1l` | `f64 = 0.0` | um^{subld1lp} | Impact-ionization current in the drift region [um^{subld1lp}]. | default | none |
| `subld1lp` | `subld1lp` | `f64 = 1.0` | - | Impact-ionization current in the drift region [-]. | default | none |
| `xpdv` | `xpdv` | `f64 = 0.0` | m^{-1} | Impact-ionization current in the drift region [m^{-1}]. | default | none |
| `xpvdth` | `xpvdth` | `f64 = 0.0` | V | Impact-ionization current in the drift region [V]. | default | none |
| `xpvdthg` | `xpvdthg` | `f64 = 0.0` | V^{-1} | Impact-ionization current in the drift region [V^{-1}]. | default | none |
| `ddltmax` | `ddltmax` | `f64 = 10.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `ddltslp` | `ddltslp` | `f64 = 0.0` | 1/μm | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `ddltict` | `ddltict` | `f64 = 10.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `vfbover` | `vfbover` | `f64 = -0.5` | V | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `nover` | `nover` | `f64 = 3e16` | 1/cm^3 | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `novers` | `novers` | `Option<f64>` | 1/cm^3 | No description in ngspice's parameter table; the quantity the load function reads under this name. | option | none |
| `xwd` | `xwd` | `f64 = 0.0` | m | Lateral diffusion along the width dir. [m]. | default | none |
| `xwdc` | `xwdc` | `Option<f64>` | m | Lateral diffusion along the width dir. for capacitance [m]. | computed | none |
| `xl` | `xl` | `f64 = 0.0` | m | Gate length offset due to mask/etch effect [m]. | default | none |
| `xw` | `xw` | `f64 = 0.0` | m | Gate width offset due to mask/etch effect [m]. | default | none |
| `saref` | `saref` | `f64 = 1e-06` | m | Reference distance from STI edge to Gate edge [m]. | default | none |
| `sbref` | `sbref` | `f64 = 1e-06` | m | Reference distance from STI edge to Gate edge [m]. | default | none |
| `ll` | `ll` | `f64 = 0.0` | — | Gate length parameter. | default | none |
| `lld` | `lld` | `f64 = 0.0` | m | Gate length parameter. | default | none |
| `lln` | `lln` | `f64 = 0.0` | — | Gate length parameter. | default | none |
| `wl` | `wl` | `f64 = 0.0` | — | Gate width parameter. | default | none |
| `wl1` | `wl1` | `f64 = 0.0` | — | Gate width parameter. | default | none |
| `wl1p` | `wl1p` | `f64 = 1.0` | — | Gate width parameter. | default | none |
| `wl2` | `wl2` | `f64 = 0.0` | — | Gate width parameter. | default | none |
| `wl2p` | `wl2p` | `f64 = 1.0` | — | Gate width parameter. | default | none |
| `wld` | `wld` | `f64 = 0.0` | m | Gate width parameter. | default | none |
| `wln` | `wln` | `f64 = 0.0` | — | Gate width parameter. | default | none |
| `xqy` | `xqy` | `f64 = 0.0` | m | [m]. | default | none |
| `xqy1` | `xqy1` | `f64 = 0.0` | F m^{XQY2} | [F m^{XQY2}]. | default | none |
| `xqy2` | `xqy2` | `f64 = 2.0` | - | [-]. | default | none |
| `rs` | `rs` | `Option<f64>` | ohm m | Source contact resistance [ohm m]. | option | none |
| `rd` | `rd` | `f64 = 0.0` | ohm m | Drain contact resistance [ohm m]. | default | none |
| `rsh` | `rsh` | `f64 = 0.0` | ohm | Source/drain diffusion sheet resistance [ohm]. | default | none |
| `rshg` | `rshg` | `f64 = 0.0` | Ω/□ | Gate-elecrode sheet resistance. | default | none |
| `vfbc` | `vfbc` | `Option<f64>` | V | Constant part of Vfb [V]. | option | none |
| `vbi` | `vbi` | `f64 = 1.1` | V | Built-in potential [V]. | default | none |
| `nsubc` | `nsubc` | `Option<f64>` | 1/cm^3 | Constant part of Nsub [1/cm^3]. | option | none |
| `parl2` | `parl2` | `f64 = 1e-08` | m | Under diffusion [m]. | default | none |
| `lp` | `lp` | `Option<f64>` | m | Length of pocket potential [m]. | option | none |
| `nsubp` | `nsubp` | `Option<f64>` | 1/cm^3 | [1/cm^3]. | option | none |
| `nsubp0` | `nsubp0` | `f64 = 0.0` | 1/cm^3 | Pocket implant parameter. | default | none |
| `nsubwp` | `nsubwp` | `f64 = 1.0` | — | Pocket implant parameter. | default | none |
| `scp1` | `scp1` | `f64 = 0.0` | - | Parameter for pocket [-]. | default | none |
| `scp2` | `scp2` | `f64 = 0.0` | 1/V | Parameter for pocket [1/V]. | default | none |
| `scp3` | `scp3` | `f64 = 0.0` | m/V | Parameter for pocket [m/V]. | default | none |
| `sc1` | `sc1` | `f64 = 0.0` | - | Parameter for SCE [-]. | default | none |
| `sc2` | `sc2` | `f64 = 0.0` | 1/V | Parameter for SCE [1/V]. | default | none |
| `sc3` | `sc3` | `f64 = 0.0` | m/V | Parameter for SCE [m/V]. | default | none |
| `sc4` | `sc4` | `f64 = 0.0` | 1/V | Parameter for SCE [1/V]. | default | none |
| `pgd1` | `pgd1` | `f64 = 0.0` | V | Parameter for gate-poly depletion [V]. | default | none |
| `pgd2` | `pgd2` | `f64 = 1.0` | V | Parameter for gate-poly depletion [V]. | default | none |
| `pgd4` | `pgd4` | `f64 = 0.0` | - | Parameter for gate-poly depletion [-]. | default | none |
| `ndep` | `ndep` | `f64 = 1.0` | - | Coeff. of Qbm for Eeff [-]. | default | none |
| `ndepl` | `ndepl` | `f64 = 0.0` | - | Coeff. of Qbm for Eeff [-]. | default | none |
| `ndeplp` | `ndeplp` | `f64 = 1.0` | - | Coeff. of Qbm for Eeff [-]. | default | none |
| `ninv` | `ninv` | `f64 = 0.5` | - | Coeff. of Qnm for Eeff [-]. | default | none |
| `ninvd` | `ninvd` | `f64 = 0.0` | 1/V | Modification of Vdse dependence on Eeff [1/V]. | default | none |
| `ninvdw` | `ninvdw` | `f64 = 0.0` | - | Coeff of modification of Vdse dependence on Eeff [-]. | default | none |
| `ninvdwp` | `ninvdwp` | `f64 = 1.0` | - | Coeff of modification of Vdse dependence on Eeff [-]. | default | none |
| `ninvdt1` | `ninvdt1` | `f64 = 0.0` | - | Coeff of modification of Vdse dependence on Eeff [-]. | default | none |
| `ninvdt2` | `ninvdt2` | `f64 = 0.0` | - | Coeff of modification of Vdse dependence on Eeff [-]. | default | none |
| `muecb0` | `muecb0` | `f64 = 1000.0` | cm^2/Vs | Const. part of coulomb scattering [cm^2/Vs]. | default | none |
| `muecb1` | `muecb1` | `f64 = 100.0` | cm^2/Vs | Coeff. for coulomb scattering [cm^2/Vs]. | default | none |
| `mueph0` | `mueph0` | `f64 = 0.3` | - | Power of Eeff for phonon scattering [-]. | default | none |
| `mueph1` | `mueph1` | `Option<f64>` | cm^2/(V s) | No description in ngspice's parameter table; the quantity the load function reads under this name. | option | none |
| `muephw` | `muephw` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `muepwp` | `muepwp` | `f64 = 1.0` | — | Phonon scattering parameter. | default | none |
| `muephl` | `muephl` | `f64 = 0.0` | — | Phonon scattering parameter. | default | none |
| `mueplp` | `mueplp` | `f64 = 1.0` | — | Phonon scattering parameter. | default | none |
| `muephs` | `muephs` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `muepsp` | `muepsp` | `f64 = 1.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `vtmp` | `vtmp` | `f64 = 0.0` | V | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `wvth0` | `wvth0` | `f64 = 0.0` | V μm | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `muesr0` | `muesr0` | `f64 = 2.0` | - | Power of Eeff for S.R. scattering [-]. | default | none |
| `muesr1` | `muesr1` | `Option<f64>` | - | Coeff. for S.R. scattering [-]. | option | none |
| `muesrl` | `muesrl` | `f64 = 0.0` | — | Surface roughness parameter. | default | none |
| `muesrw` | `muesrw` | `f64 = 0.0` | — | Change of surface roughness related mobility. | default | none |
| `mueswp` | `mueswp` | `f64 = 1.0` | — | Change of surface roughness related mobility. | default | none |
| `mueslp` | `mueslp` | `f64 = 1.0` | — | Surface roughness parameter. | default | none |
| `muetmp` | `muetmp` | `f64 = 1.5` | - | Parameter for mobility [-]. | default | none |
| `bb` | `bb` | `Option<f64>` | - | Empirical mobility model coefficient [-]. | option | none |
| `sub1` | `sub1` | `f64 = 10.0` | 1/V | Parameter for Isub [1/V]. | default | none |
| `sub2` | `sub2` | `f64 = 25.0` | V | Parameter for Isub [V]. | default | none |
| `svgs` | `svgs` | `f64 = 0.8` | — | Coefficient for Vg of Psislsat. | default | none |
| `svbs` | `svbs` | `f64 = 0.5` | — | Coefficient for Vbs of Psislsat. | default | none |
| `svbsl` | `svbsl` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `svds` | `svds` | `f64 = 0.8` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `slg` | `slg` | `f64 = 3e-08` | m | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `sub1l` | `sub1l` | `f64 = 0.0025` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `sub2l` | `sub2l` | `f64 = 2e-06` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `fn1` | `fn1` | `f64 = 50.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `fn2` | `fn2` | `f64 = 0.00017` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `fn3` | `fn3` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `fvbs` | `fvbs` | `f64 = 0.012` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `svgsl` | `svgsl` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `svgslp` | `svgslp` | `f64 = 1.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `svgswp` | `svgswp` | `f64 = 1.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `svgsw` | `svgsw` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `svbslp` | `svbslp` | `f64 = 1.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `slgl` | `slgl` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `slglp` | `slglp` | `f64 = 1.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `sub1lp` | `sub1lp` | `f64 = 1.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `nsti` | `nsti` | `f64 = 5e17` | 1/cm^3 | Parameter for STI [1/cm^3]. | default | none |
| `wsti` | `wsti` | `f64 = 0.0` | m | Parameter for STI [m]. | default | none |
| `wstil` | `wstil` | `f64 = 0.0` | ? | Parameter for STI [?]. | default | none |
| `wstilp` | `wstilp` | `f64 = 1.0` | ? | Parameter for STI [?]. | default | none |
| `wstiw` | `wstiw` | `f64 = 0.0` | ? | Parameter for STI [?]. | default | none |
| `wstiwp` | `wstiwp` | `f64 = 1.0` | ? | Parameter for STI [?]. | default | none |
| `scsti1` | `scsti1` | `f64 = 0.0` | - | Parameter for STI [-]. | default | none |
| `scsti2` | `scsti2` | `f64 = 0.0` | 1/V | Parameter for STI [1/V]. | default | none |
| `vthsti` | `vthsti` | `f64 = 0.0` | V | Parameter for STI. | default | none |
| `vdsti` | `vdsti` | `f64 = 0.0` | - | Parameter for STI [-]. | default | none |
| `muesti1` | `muesti1` | `f64 = 0.0` | — | STI Stress mobility parameter. | default | none |
| `muesti2` | `muesti2` | `f64 = 0.0` | — | STI Stress mobility parameter. | default | none |
| `muesti3` | `muesti3` | `f64 = 1.0` | — | STI Stress mobility parameter. | default | none |
| `nsubpsti1` | `nsubpsti1` | `f64 = 0.0` | — | STI Stress pocket implant parameter. | default | none |
| `nsubpsti2` | `nsubpsti2` | `f64 = 0.0` | m | STI Stress pocket implant parameter. | default | none |
| `nsubpsti3` | `nsubpsti3` | `f64 = 1.0` | — | STI Stress pocket implant parameter. | default | none |
| `lpext` | `lpext` | `f64 = 1e-50` | m | Pocket extension. | default | none |
| `npext` | `npext` | `f64 = 5e17` | 1/cm^3 | Pocket extension. | default | none |
| `scp22` | `scp22` | `f64 = 0.0` | V^-1/4 | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `scp21` | `scp21` | `f64 = 0.0` | V | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `bs1` | `bs1` | `f64 = 0.0` | A m/V^2 | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `bs2` | `bs2` | `f64 = 0.9` | V | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `cgso` | `cgso` | `Option<f64>` | F/m | G-S overlap capacitance per unit W [F/m]. | option | none |
| `cgdo` | `cgdo` | `Option<f64>` | F/m | G-D overlap capacitance per unit W [F/m]. | option | none |
| `cgbo` | `cgbo` | `f64 = 0.0` | F/m | G-B overlap capacitance per unit L [F/m]. | default | none |
| `tpoly` | `tpoly` | `f64 = 2e-07` | m | Height of poly gate on the source side[m]. | default | none |
| `js0` | `js0` | `f64 = 5e-07` | A/m^2 | Saturation current density [A/m^2]. | default | none |
| `js0sw` | `js0sw` | `f64 = 0.0` | A/m | Side wall saturation current density [A/m]. | default | none |
| `nj` | `nj` | `f64 = 1.0` | - | Emission coefficient [-]. | default | none |
| `njsw` | `njsw` | `f64 = 1.0` | — | Sidewall emission coefficient. | default | none |
| `xti` | `xti` | `f64 = 2.0` | - | Junction current temparature exponent coefficient [-]. | default | none |
| `cj` | `cj` | `f64 = 0.0005` | F/m^2 | Bottom junction capacitance per unit area at zero bias [F/m^2]. | default | none |
| `cjsw` | `cjsw` | `f64 = 5e-10` | F/m | Source/drain sidewall junction capacitance grading coefficient per unit length at zero bias [F/m]. | default | none |
| `cjswg` | `cjswg` | `f64 = 5e-10` | F/m | Source/drain gate sidewall junction capacitance per unit length at zero bias [F/m]. | default | none |
| `mj` | `mj` | `f64 = 0.5` | — | Bottom junction capacitance grading coefficient. | default | none |
| `mjsw` | `mjsw` | `f64 = 0.33` | — | Source/drain sidewall junction capacitance grading coefficient. | default | none |
| `mjswg` | `mjswg` | `f64 = 0.33` | — | Source/drain gate sidewall junction capacitance grading coefficient. | default | none |
| `pb` | `pb` | `f64 = 1.0` | V | Bottom junction build-in potential [V]. | default | none |
| `pbsw` | `pbsw` | `f64 = 1.0` | V | Source/drain sidewall junction build-in potential [V]. | default | none |
| `pbswg` | `pbswg` | `f64 = 1.0` | V | Source/drain gate sidewall junction build-in potential [V]. | default | none |
| `xti2` | `xti2` | `f64 = 0.0` | - | Temperature coefficient [-]. | default | none |
| `cisb` | `cisb` | `f64 = 0.0` | - | Reverse bias saturation current [-]. | default | none |
| `cvb` | `cvb` | `f64 = 0.0` | - | Bias dependence coefficient of cisb [-]. | default | none |
| `ctemp` | `ctemp` | `f64 = 0.0` | - | Temperature coefficient [-]. | default | none |
| `cisbk` | `cisbk` | `f64 = 0.0` | A | Reverse bias saturation current [A]. | default | none |
| `cvbk` | `cvbk` | `Option<f64>` | — | Inactived by CVB. | option | none |
| `divx` | `divx` | `f64 = 0.0` | 1/V | [1/V]. | default | none |
| `clm1` | `clm1` | `f64 = 0.05` | - | Parameter for CLM [-]. | default | none |
| `clm2` | `clm2` | `f64 = 2.0` | 1/m | Parameter for CLM [1/m]. | default | none |
| `clm3` | `clm3` | `f64 = 1.0` | - | Parameter for CLM [-]. | default | none |
| `clm5` | `clm5` | `f64 = 1.0` | - | Parameter for CLM [-]. | default | none |
| `clm6` | `clm6` | `f64 = 0.0` | um^{-clm5} | Parameter for CLM [um^{-clm5}]. | default | none |
| `vover` | `vover` | `f64 = 0.3` | m^{voverp} | Parameter for overshoot [m^{voverp}]. | default | none |
| `voverp` | `voverp` | `f64 = 0.3` | - | Parameter for overshoot [-]. | default | none |
| `vovers` | `vovers` | `f64 = 0.0` | - | Parameter for overshoot [-]. | default | none |
| `voversp` | `voversp` | `f64 = 0.0` | - | Parameter for overshoot [-]. | default | none |
| `wfc` | `wfc` | `f64 = 0.0` | m*F/(cm^2) | Parameter for narrow channel effect [m*F/(cm^2)]. | default | none |
| `nsubcw` | `nsubcw` | `f64 = 0.0` | — | Parameter for narrow channel effect. | default | none |
| `nsubcwp` | `nsubcwp` | `f64 = 1.0` | — | Parameter for narrow channel effect. | default | none |
| `qme1` | `qme1` | `f64 = 0.0` | mV | Parameter for quantum effect [mV]. | default | none |
| `qme2` | `qme2` | `f64 = 2.0` | V | Parameter for quantum effect [V]. | default | none |
| `qme3` | `qme3` | `f64 = 0.0` | m | Parameter for quantum effect [m]. | default | none |
| `gidl1` | `gidl1` | `f64 = 2.0` | ? | Parameter for GIDL [?]. | default | none |
| `gidl2` | `gidl2` | `f64 = 30000000.0` | ? | Parameter for GIDL [?]. | default | none |
| `gidl3` | `gidl3` | `f64 = 0.9` | ? | Parameter for GIDL [?]. | default | none |
| `gidl4` | `gidl4` | `f64 = 0.0` | ? | Parameter for GIDL [?]. | default | none |
| `gidl5` | `gidl5` | `f64 = 0.2` | ? | Parameter for GIDL [?]. | default | none |
| `glpart1` | `glpart1` | `f64 = 0.5` | - | Parameter for gate current [-]. | default | none |
| `gleak1` | `gleak1` | `f64 = 50.0` | A*V^(-3/2)/C | Parameter for gate current [A*V^(-3/2)/C]. | default | none |
| `gleak2` | `gleak2` | `f64 = 10000000.0` | V^(-1/2)/m | Parameter for gate current [V^(-1/2)/m ]. | default | none |
| `gleak3` | `gleak3` | `f64 = 0.06` | - | Parameter for gate current [-]. | default | none |
| `gleak4` | `gleak4` | `f64 = 4.0` | 1/m | Parameter for gate current [1/m]. | default | none |
| `gleak5` | `gleak5` | `f64 = 7500.0` | V/m | Parameter for gate current [V/m]. | default | none |
| `gleak6` | `gleak6` | `f64 = 0.25` | V | Parameter for gate current [V]. | default | none |
| `gleak7` | `gleak7` | `f64 = 1e-06` | m^2 | Parameter for gate current [m^2]. | default | none |
| `glksd1` | `glksd1` | `f64 = 1e-15` | A*m/V^2 | Parameter for gate current [A*m/V^2]. | default | none |
| `glksd2` | `glksd2` | `f64 = 1000.0` | 1/(V*m) | Parameter for gate current [1/(V*m)]. | default | none |
| `glksd3` | `glksd3` | `f64 = -1000.0` | 1/m | Parameter for gate current [1/m]. | default | none |
| `glkb1` | `glkb1` | `f64 = 5e-16` | A/V^2 | Parameter for gate current [A/V^2]. | default | none |
| `glkb2` | `glkb2` | `f64 = 1.0` | m/V | Parameter for gate current [m/V]. | default | none |
| `glkb3` | `glkb3` | `f64 = 0.0` | V | Parameter for gate current [V]. | default | none |
| `egig` | `egig` | `f64 = 0.0` | V | Parameter for gate current [V]. | default | none |
| `igtemp2` | `igtemp2` | `f64 = 0.0` | V*k | Parameter for gate current [V*k]. | default | none |
| `igtemp3` | `igtemp3` | `f64 = 0.0` | V*k^2 | Parameter for gate current [V*k^2]. | default | none |
| `vzadd0` | `vzadd0` | `f64 = 0.01` | V | Vzadd at Vds=0 [V]. | default | none |
| `pzadd0` | `pzadd0` | `f64 = 0.005` | V | Pzadd at Vds=0 [V]. | default | none |
| `nftrp` | `nftrp` | `f64 = 10000000000.0` | 1/(eV cm^3) | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `nfalp` | `nfalp` | `f64 = 1e-19` | cm s | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `cit` | `cit` | `f64 = 0.0` | F/(cm^2) | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `falph` | `falph` | `f64 = 1.0` | — | Parameter for 1/f noise. | default | none |
| `kappa` | `kappa` | `f64 = 3.9` | — | Dielectric constant for high-k stacked gate. | default | none |
| `vdiffj` | `vdiffj` | `f64 = 0.0006` | V | Threshold voltage for S/D junction diode [V]. | default | none |
| `dly1` | `dly1` | `f64 = 1e-10` | - | Parameter for transit time [-]. | default | none |
| `dly2` | `dly2` | `f64 = 0.7` | - | Parameter for transit time [-]. | default | none |
| `dly3` | `dly3` | `f64 = 8e-07` | s/F | Parameter for transforming bulk charge [s/F]. | default | none |
| `dlyov` | `dlyov` | `Option<f64>` | s/F | Parameter for transforming overlap charge [s/F]. | option | none |
| `tnom` | `tnom` | `f64 = 27.0` | °C | Nominal temperature, in degrees Celsius (spec 22.13 rule 10): ngspice's table says [K], but `hsmhv2set.c` 1723 adds 273.15 to it. | default (`hsmhv2set.c` 450 sets 27 when not given, not the run's nominal temperature) | none |
| `ovslp` | `ovslp` | `f64 = 2.1e-07` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `ovmag` | `ovmag` | `f64 = 0.6` | V | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `gbmin` | `gbmin` | `f64 = 1e-12` | S | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `ibpc1` | `ibpc1` | `f64 = 0.0` | Ω | Parameter for impact-ionization induced bulk potential change. | default | none |
| `ibpc1l` | `ibpc1l` | `f64 = 0.0` | — | Parameter for impact-ionization induced bulk potential change. | default | none |
| `ibpc1lp` | `ibpc1lp` | `f64 = -1.0` | — | Parameter for impact-ionization induced bulk potential change. | default | none |
| `ibpc2` | `ibpc2` | `f64 = 0.0` | 1/V | Parameter for impact-ionization induced bulk potential change. | default | none |
| `mphdfm` | `mphdfm` | `f64 = -0.3` | — | NSUBCDFM dependence of phonon scattering for DFM. | default | none |
| `ptl` | `ptl` | `f64 = 0.0` | 1/V | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `ptp` | `ptp` | `f64 = 3.5` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `pt2` | `pt2` | `f64 = 0.0` | 1/V | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `ptlp` | `ptlp` | `f64 = 1.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `gdl` | `gdl` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `gdlp` | `gdlp` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `gdld` | `gdld` | `f64 = 0.0` | μm | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `pt4` | `pt4` | `f64 = 0.0` | 1/V^2 | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `pt4p` | `pt4p` | `f64 = 1.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rdvg11` | `rdvg11` | `f64 = 0.0` | V | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rdvg12` | `rdvg12` | `f64 = 100.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rth0` | `rth0` | `f64 = 0.1` | K m/W | Thermal resistance. | default | none |
| `cth0` | `cth0` | `f64 = 1e-07` | J/K | Thermal capacitance. | default | none |
| `powrat` | `powrat` | `f64 = 1.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rthtemp1` | `rthtemp1` | `f64 = 0.0` | 1/K | Thermal resistance. | default | none |
| `rthtemp2` | `rthtemp2` | `f64 = 0.0` | 1/K^2 | Thermal resistance. | default | none |
| `prattemp1` | `prattemp1` | `f64 = 0.0` | 1/K | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `prattemp2` | `prattemp2` | `f64 = 0.0` | 1/K^2 | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `tcjbd` | `tcjbd` | `f64 = 0.0` | 1/K | Temperature dependence of cjbd. | default | none |
| `tcjbs` | `tcjbs` | `f64 = 0.0` | 1/K | Temperature dependence of cjbs. | default | none |
| `tcjbdsw` | `tcjbdsw` | `f64 = 0.0` | 1/K | Temperature dependence of cjbdsw. | default | none |
| `tcjbssw` | `tcjbssw` | `f64 = 0.0` | 1/K | Temperature dependence of cjbssw. | default | none |
| `tcjbdswg` | `tcjbdswg` | `f64 = 0.0` | 1/K | Temperature dependence of cjbdswg. | default | none |
| `tcjbsswg` | `tcjbsswg` | `f64 = 0.0` | 1/K | Temperature dependence of cjbsswg. | default | none |
| `qdftvd` | `qdftvd` | `f64 = 1.0` | — | Qdrift Vd dependence. | default | none |
| `rdvd` | `rdvd` | `f64 = 0.07` | 1/V | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rdvb` | `rdvb` | `f64 = 0.0` | 1/V | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rd20` | `rd20` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rd21` | `rd21` | `f64 = 1.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rd22` | `rd22` | `f64 = 0.0` | 1/V | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rd22d` | `rd22d` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rd23` | `rd23` | `f64 = 0.005` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rd24` | `rd24` | `f64 = 0.0` | 1/V | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rd25` | `rd25` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rdvdl` | `rdvdl` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rdvdlp` | `rdvdlp` | `f64 = 1.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rdvds` | `rdvds` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rdvdsp` | `rdvdsp` | `f64 = 1.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rd23l` | `rd23l` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rd23lp` | `rd23lp` | `f64 = 1.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rd23s` | `rd23s` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rd23sp` | `rd23sp` | `f64 = 1.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rds` | `rds` | `f64 = 0.0` | Ω m | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rdsp` | `rdsp` | `f64 = 1.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rdtemp1` | `rdtemp1` | `f64 = 0.0` | 1/K | Temperature-dependence of Rd. | default | none |
| `rdtemp2` | `rdtemp2` | `f64 = 0.0` | 1/K^2 | Temperature-dependence of Rd. | default | none |
| `rth0r` | `rth0r` | `Option<f64>` | — | Heat radiation for SHE. | option | none |
| `rdvdtemp1` | `rdvdtemp1` | `f64 = 0.0` | 1/K | Temperature-dependence of RDVD. | default | none |
| `rdvdtemp2` | `rdvdtemp2` | `f64 = 0.0` | 1/K^2 | Temperature-dependence of RDVD. | default | none |
| `rth0w` | `rth0w` | `f64 = 0.0` | — | Width-dependence of RTH0. | default | none |
| `rth0wp` | `rth0wp` | `f64 = 1.0` | — | Width-dependence of RTH0. | default | none |
| `rth0nf` | `rth0nf` | `f64 = 0.0` | — | Nf-dependence of RTH0. | default | none |
| `cvdsover` | `cvdsover` | `f64 = 0.0` | — | Vds drop along the overlap. | default | none |
| `rdvsub` | `rdvsub` | `f64 = 1.0` | — | Model parameter for the substrate effect. | default | none |
| `rdvdsub` | `rdvdsub` | `f64 = 0.3` | — | Model parameter for the substrate effect. | default | none |
| `ddrift` | `ddrift` | `f64 = 1e-06` | m | Model parameter for the substrate effect. | default | none |
| `vbisub` | `vbisub` | `f64 = 0.7` | V | Model parameter for the substrate effect. | default | none |
| `nsubsub` | `nsubsub` | `f64 = 1000000000000000.0` | 1/cm^3 | Model parameter for the substrate effect. | default | none |
| `rdrmue` | `rdrmue` | `f64 = 1000.0` | cm^2/(V s) | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rdrvmax` | `rdrvmax` | `f64 = 30000000.0` | cm/s | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rdrmuetmp` | `rdrmuetmp` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `ndepm` | `ndepm` | `f64 = 1e17` | 1/m^3 | N- layer concentlation of the depletion MOS model. | default | none |
| `tndep` | `tndep` | `f64 = 2e-07` | m | N- layer depth of the depletion MOS model. | default | none |
| `depmue0` | `depmue0` | `f64 = 1000.0` | cm^2/(V s) | Coulomb scattering of resistor region. | default | none |
| `depmue1` | `depmue1` | `f64 = 0.0` | — | Coulomb scattering of resistor region. | default | none |
| `depmueback0` | `depmueback0` | `f64 = 100.0` | cm^2/(V s) | Coulomb scattering of back region. | default | none |
| `depmueback1` | `depmueback1` | `f64 = 0.0` | — | Coulomb scattering of back region. | default | none |
| `depleak` | `depleak` | `f64 = 0.5` | — | Leakage current coefficient. | default | none |
| `depeta` | `depeta` | `f64 = 0.0` | — | Vds dependence. | default | none |
| `depvmax` | `depvmax` | `f64 = 30000000.0` | cm/s | Velocity saturation. | default | none |
| `depvdsef1` | `depvdsef1` | `f64 = 2.0` | — | Vds dependece of leakage current. | default | none |
| `depvdsef2` | `depvdsef2` | `f64 = 0.5` | — | Vds dependece of leakage current. | default | none |
| `depmueph0` | `depmueph0` | `f64 = 0.3` | — | Phonon scattering. | default | none |
| `depmueph1` | `depmueph1` | `f64 = 5000.0` | — | Phonon scattering. | default | none |
| `depbb` | `depbb` | `f64 = 1.0` | — | High field effect coeeficient. | default | none |
| `depvtmp` | `depvtmp` | `f64 = 0.0` | 1/K | Temperature dependence of velocity saturation. | default | none |
| `depmuetmp` | `depmuetmp` | `f64 = 1.5` | — | Temperature dependence of mobility. | default | none |
| `isbreak` | `isbreak` | `f64 = 1e-12` | A | Reverse saturation current for breakdown. | default | none |
| `rwell` | `rwell` | `f64 = 1000.0` | Ω | Well resistance for breakdown. | default | none |
| `rdrvtmp` | `rdrvtmp` | `f64 = 0.0` | m/(s K) | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rdrdjunc` | `rdrdjunc` | `f64 = 1e-06` | m | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rdrcx` | `rdrcx` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rdrcar` | `rdrcar` | `f64 = 1e-08` | m | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rdrdl1` | `rdrdl1` | `f64 = 0.0` | m | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rdrdl2` | `rdrdl2` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rdrvmaxw` | `rdrvmaxw` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rdrvmaxwp` | `rdrvmaxwp` | `f64 = 1.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rdrvmaxl` | `rdrvmaxl` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rdrvmaxlp` | `rdrvmaxlp` | `f64 = 1.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rdrmuel` | `rdrmuel` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rdrmuelp` | `rdrmuelp` | `f64 = 1.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rdrqover` | `rdrqover` | `f64 = 100000.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `qovadd` | `qovadd` | `f64 = 0.0` | - | Parameter for additional Qover Charge [-]. | default | none |
| `js0d` | `js0d` | `Option<f64>` | A/m^2 | Saturation current density for drain junction [A/m^2]. | computed | none |
| `js0swd` | `js0swd` | `Option<f64>` | A/m | Side wall saturation current density for drain junction [A/m ]. | computed | none |
| `njd` | `njd` | `Option<f64>` | - | Emission coefficient for drain junction [- ]. | computed | none |
| `njswd` | `njswd` | `Option<f64>` | — | Sidewall emission coefficient for drain junction [ ]. | computed | none |
| `xtid` | `xtid` | `Option<f64>` | - | Junction current temparature exponent coefficient for drain junction [- ]. | computed | none |
| `cjd` | `cjd` | `Option<f64>` | F/m^2 | Bottom junction capacitance per unit area at zero bias for drain junction [F/m^2]. | computed | none |
| `cjswd` | `cjswd` | `Option<f64>` | F/m | Sidewall junction capacitance grading coefficient per unit length at zero bias for drain junction [F/m ]. | computed | none |
| `cjswgd` | `cjswgd` | `Option<f64>` | F/m | Gate sidewall junction capacitance per unit length at zero bias for drain junction [F/m ]. | computed | none |
| `mjd` | `mjd` | `Option<f64>` | — | Bottom junction capacitance grading coefficient for drain junction [ ]. | computed | none |
| `mjswd` | `mjswd` | `Option<f64>` | — | Sidewall junction capacitance grading coefficient for drain junction [ ]. | computed | none |
| `mjswgd` | `mjswgd` | `Option<f64>` | — | Gate sidewall junction capacitance grading coefficient for drain junction [ ]. | computed | none |
| `pbd` | `pbd` | `Option<f64>` | V | Bottom junction build-in potential for drain junction [V ]. | computed | none |
| `pbswd` | `pbswd` | `Option<f64>` | V | Sidewall junction build-in potential for drain junction [V ]. | computed | none |
| `pbswgd` | `pbswgd` | `Option<f64>` | V | Gate sidewall junction build-in potential for drain junction [V ]. | computed | none |
| `xti2d` | `xti2d` | `Option<f64>` | - | Temperature coefficient for drain junction [- ]. | computed | none |
| `cisbd` | `cisbd` | `Option<f64>` | - | Reverse bias saturation current for drain junction [- ]. | computed | none |
| `cvbd` | `cvbd` | `Option<f64>` | - | Bias dependence coefficient of cisb for drain junction [- ]. | computed | none |
| `ctempd` | `ctempd` | `Option<f64>` | - | Temperature coefficient for drain junction [- ]. | computed | none |
| `cisbkd` | `cisbkd` | `Option<f64>` | A | Reverse bias saturation current for drain junction [A ]. | computed | none |
| `divxd` | `divxd` | `Option<f64>` | 1/V | Reverse coefficient coefficient for drain junction [1/V ]. | computed | none |
| `vdiffjd` | `vdiffjd` | `Option<f64>` | V | Threshold voltage for junction diode for drain junction [V ]. | computed | none |
| `js0s` | `js0s` | `Option<f64>` | A/m^2 | Saturation current density for source junction [A/m^2]. | computed | none |
| `js0sws` | `js0sws` | `Option<f64>` | A/m | Side wall saturation current density for source junction [A/m ]. | computed | none |
| `njs` | `njs` | `Option<f64>` | - | Emission coefficient for source junction [- ]. | computed | none |
| `njsws` | `njsws` | `Option<f64>` | — | Sidewall emission coefficient for source junction [ ]. | computed | none |
| `xtis` | `xtis` | `Option<f64>` | - | Junction current temparature exponent coefficient for source junction [- ]. | computed | none |
| `cjs` | `cjs` | `Option<f64>` | F/m^2 | Bottom junction capacitance per unit area at zero bias for source junction [F/m^2]. | computed | none |
| `cjsws` | `cjsws` | `Option<f64>` | F/m | Sidewall junction capacitance grading coefficient per unit length at zero bias for source junction [F/m ]. | computed | none |
| `cjswgs` | `cjswgs` | `Option<f64>` | F/m | Gate sidewall junction capacitance per unit length at zero bias for source junction [F/m ]. | computed | none |
| `mjs` | `mjs` | `Option<f64>` | — | Bottom junction capacitance grading coefficient for source junction [ ]. | computed | none |
| `mjsws` | `mjsws` | `Option<f64>` | — | Sidewall junction capacitance grading coefficient for source junction [ ]. | computed | none |
| `mjswgs` | `mjswgs` | `Option<f64>` | — | Gate sidewall junction capacitance grading coefficient for source junction [ ]. | computed | none |
| `pbs` | `pbs` | `Option<f64>` | V | Bottom junction build-in potential for source junction [V ]. | computed | none |
| `pbsws` | `pbsws` | `Option<f64>` | V | Sidewall junction build-in potential for source junction [V ]. | computed | none |
| `pbswgs` | `pbswgs` | `Option<f64>` | V | Gate sidewall junction build-in potential for source junction [V ]. | computed | none |
| `xti2s` | `xti2s` | `Option<f64>` | - | Temperature coefficient for source junction [- ]. | computed | none |
| `cisbs` | `cisbs` | `Option<f64>` | - | Reverse bias saturation current for source junction [- ]. | computed | none |
| `cvbs` | `cvbs` | `Option<f64>` | - | Bias dependence coefficient of cisb for source junction [- ]. | computed | none |
| `ctemps` | `ctemps` | `Option<f64>` | - | Temperature coefficient for source junction [- ]. | computed | none |
| `cisbks` | `cisbks` | `Option<f64>` | A | Reverse bias saturation current for source junction [A ]. | computed | none |
| `divxs` | `divxs` | `Option<f64>` | 1/V | Reverse coefficient coefficient for source junction [1/V ]. | computed | none |
| `vdiffjs` | `vdiffjs` | `Option<f64>` | V | Threshold voltage for junction diode for source junction [V ]. | computed | none |
| `shemax` | `shemax` | `f64 = 500.0` | C | Maximum rise temperatue for SHE [C]. | default | none |
| `vgsmin` | `vgsmin` | `Option<f64>` | V | Minimal/maximal expected Vgs (NMOS/PMOS) [V]. | computed | none |
| `gdsleak` | `gdsleak` | `f64 = 0.0` | A/V | Channel leakage conductance [A/V]. | default | none |
| `rdrbb` | `rdrbb` | `f64 = 1.0` | — | Degradation of the mobility in drift region. | default | none |
| `rdrbbtmp` | `rdrbbtmp` | `f64 = 0.0` | 1/K | Temperature coeeficient of RDRBB. | default | none |
| `lmin` | `lmin` | `f64 = 0.0` | m | Minimum length for the model. | default | none |
| `lmax` | `lmax` | `f64 = 1.0` | m | Maximum length for the model. | default | none |
| `wmin` | `wmin` | `f64 = 0.0` | m | Minimum width for the model. | default | none |
| `wmax` | `wmax` | `f64 = 1.0` | m | Maximum width for the model. | default | none |
| `lbinn` | `lbinn` | `f64 = 1.0` | — | L modulation coefficient for binning. | default | none |
| `wbinn` | `wbinn` | `f64 = 1.0` | — | W modulation coefficient for binning. | default | none |
| `lvmax` | `lvmax` | `f64 = 0.0` | (cm/s) µm^lbinn | Length dependence of vmax. | default | none |
| `lbgtmp1` | `lbgtmp1` | `f64 = 0.0` | (V/K) µm^lbinn | Length dependence of bgtmp1. | default | none |
| `lbgtmp2` | `lbgtmp2` | `f64 = 0.0` | (V/K^2) µm^lbinn | Length dependence of bgtmp2. | default | none |
| `leg0` | `leg0` | `f64 = 0.0` | eV µm^lbinn | Length dependence of eg0. | default | none |
| `lvfbover` | `lvfbover` | `f64 = 0.0` | V µm^lbinn | Length dependence of vfbover. | default | none |
| `lnover` | `lnover` | `f64 = 0.0` | (1/cm^3) µm^lbinn | Length dependence of nover. | default | none |
| `lnovers` | `lnovers` | `f64 = 0.0` | (1/cm^3) µm^lbinn | Length dependence of nover on source side. | default | none |
| `lwl2` | `lwl2` | `f64 = 0.0` | µm^lbinn | Length dependence of wl2. | default | none |
| `lvfbc` | `lvfbc` | `f64 = 0.0` | V µm^lbinn | Length dependence of vfbc. | default | none |
| `lnsubc` | `lnsubc` | `f64 = 0.0` | (1/cm^3) µm^lbinn | Length dependence of nsubc. | default | none |
| `lnsubp` | `lnsubp` | `f64 = 0.0` | (1/cm^3) µm^lbinn | Length dependence of nsubp. | default | none |
| `lscp1` | `lscp1` | `f64 = 0.0` | - µm^lbinn | Length dependence of scp1. | default | none |
| `lscp2` | `lscp2` | `f64 = 0.0` | (1/V) µm^lbinn | Length dependence of scp2. | default | none |
| `lscp3` | `lscp3` | `f64 = 0.0` | (m/V) µm^lbinn | Length dependence of scp3. | default | none |
| `lsc1` | `lsc1` | `f64 = 0.0` | - µm^lbinn | Length dependence of sc1. | default | none |
| `lsc2` | `lsc2` | `f64 = 0.0` | (1/V) µm^lbinn | Length dependence of sc2. | default | none |
| `lsc3` | `lsc3` | `f64 = 0.0` | (m/V) µm^lbinn | Length dependence of sc3. | default | none |
| `lpgd1` | `lpgd1` | `f64 = 0.0` | V µm^lbinn | Length dependence of pgd1. | default | none |
| `lndep` | `lndep` | `f64 = 0.0` | - µm^lbinn | Length dependence of ndep. | default | none |
| `lninv` | `lninv` | `f64 = 0.0` | - µm^lbinn | Length dependence of ninv. | default | none |
| `lmuecb0` | `lmuecb0` | `f64 = 0.0` | (cm^2/Vs) µm^lbinn | Length dependence of muecb0. | default | none |
| `lmuecb1` | `lmuecb1` | `f64 = 0.0` | (cm^2/Vs) µm^lbinn | Length dependence of muecb1. | default | none |
| `lmueph1` | `lmueph1` | `f64 = 0.0` | (cm^2/(V s)) µm^lbinn | Length dependence of mueph1. | default | none |
| `lvtmp` | `lvtmp` | `f64 = 0.0` | V µm^lbinn | Length dependence of vtmp. | default | none |
| `lwvth0` | `lwvth0` | `f64 = 0.0` | (V μm) µm^lbinn | Length dependence of wvth0. | default | none |
| `lmuesr1` | `lmuesr1` | `f64 = 0.0` | - µm^lbinn | Length dependence of muesr1. | default | none |
| `lmuetmp` | `lmuetmp` | `f64 = 0.0` | - µm^lbinn | Length dependence of muetmp. | default | none |
| `lsub1` | `lsub1` | `f64 = 0.0` | (1/V) µm^lbinn | Length dependence of sub1. | default | none |
| `lsub2` | `lsub2` | `f64 = 0.0` | V µm^lbinn | Length dependence of sub2. | default | none |
| `lsvds` | `lsvds` | `f64 = 0.0` | µm^lbinn | Length dependence of svds. | default | none |
| `lsvbs` | `lsvbs` | `f64 = 0.0` | µm^lbinn | Length dependence of svbs. | default | none |
| `lsvgs` | `lsvgs` | `f64 = 0.0` | µm^lbinn | Length dependence of svgs. | default | none |
| `lfn1` | `lfn1` | `f64 = 0.0` | µm^lbinn | Length dependence of fn1. | default | none |
| `lfn2` | `lfn2` | `f64 = 0.0` | µm^lbinn | Length dependence of fn2. | default | none |
| `lfn3` | `lfn3` | `f64 = 0.0` | µm^lbinn | Length dependence of fn3. | default | none |
| `lfvbs` | `lfvbs` | `f64 = 0.0` | µm^lbinn | Length dependence of fvbs. | default | none |
| `lnsti` | `lnsti` | `f64 = 0.0` | (1/cm^3) µm^lbinn | Length dependence of nsti. | default | none |
| `lwsti` | `lwsti` | `f64 = 0.0` | m µm^lbinn | Length dependence of wsti. | default | none |
| `lscsti1` | `lscsti1` | `f64 = 0.0` | - µm^lbinn | Length dependence of scsti1. | default | none |
| `lscsti2` | `lscsti2` | `f64 = 0.0` | (1/V) µm^lbinn | Length dependence of scsti2. | default | none |
| `lvthsti` | `lvthsti` | `f64 = 0.0` | V µm^lbinn | Length dependence of vthsti. | default | none |
| `lmuesti1` | `lmuesti1` | `f64 = 0.0` | µm^lbinn | Length dependence of muesti1. | default | none |
| `lmuesti2` | `lmuesti2` | `f64 = 0.0` | µm^lbinn | Length dependence of muesti2. | default | none |
| `lmuesti3` | `lmuesti3` | `f64 = 0.0` | µm^lbinn | Length dependence of muesti3. | default | none |
| `lnsubpsti1` | `lnsubpsti1` | `f64 = 0.0` | µm^lbinn | Length dependence of nsubpsti1. | default | none |
| `lnsubpsti2` | `lnsubpsti2` | `f64 = 0.0` | m µm^lbinn | Length dependence of nsubpsti2. | default | none |
| `lnsubpsti3` | `lnsubpsti3` | `f64 = 0.0` | µm^lbinn | Length dependence of nsubpsti3. | default | none |
| `lcgso` | `lcgso` | `f64 = 0.0` | (F/m) µm^lbinn | Length dependence of cgso. | default | none |
| `lcgdo` | `lcgdo` | `f64 = 0.0` | (F/m) µm^lbinn | Length dependence of cgdo. | default | none |
| `ljs0` | `ljs0` | `f64 = 0.0` | (A/m^2) µm^lbinn | Length dependence of js0. | default | none |
| `ljs0sw` | `ljs0sw` | `f64 = 0.0` | (A/m) µm^lbinn | Length dependence of js0sw. | default | none |
| `lnj` | `lnj` | `f64 = 0.0` | - µm^lbinn | Length dependence of nj. | default | none |
| `lcisbk` | `lcisbk` | `f64 = 0.0` | A µm^lbinn | Length dependence of cisbk. | default | none |
| `lclm1` | `lclm1` | `f64 = 0.0` | - µm^lbinn | Length dependence of clm1. | default | none |
| `lclm2` | `lclm2` | `f64 = 0.0` | (1/m) µm^lbinn | Length dependence of clm2. | default | none |
| `lclm3` | `lclm3` | `f64 = 0.0` | - µm^lbinn | Length dependence of clm3. | default | none |
| `lwfc` | `lwfc` | `f64 = 0.0` | (m*F/(cm^2)) µm^lbinn | Length dependence of wfc. | default | none |
| `lgidl1` | `lgidl1` | `f64 = 0.0` | ? µm^lbinn | Length dependence of gidl1. | default | none |
| `lgidl2` | `lgidl2` | `f64 = 0.0` | ? µm^lbinn | Length dependence of gidl2. | default | none |
| `lgleak1` | `lgleak1` | `f64 = 0.0` | (A*V^(-3/2)/C) µm^lbinn | Length dependence of gleak1. | default | none |
| `lgleak2` | `lgleak2` | `f64 = 0.0` | (V^(-1/2)/m) µm^lbinn | Length dependence of gleak2. | default | none |
| `lgleak3` | `lgleak3` | `f64 = 0.0` | - µm^lbinn | Length dependence of gleak3. | default | none |
| `lgleak6` | `lgleak6` | `f64 = 0.0` | V µm^lbinn | Length dependence of gleak6. | default | none |
| `lglksd1` | `lglksd1` | `f64 = 0.0` | (A*m/V^2) µm^lbinn | Length dependence of glksd1. | default | none |
| `lglksd2` | `lglksd2` | `f64 = 0.0` | (1/(V*m)) µm^lbinn | Length dependence of glksd2. | default | none |
| `lglkb1` | `lglkb1` | `f64 = 0.0` | (A/V^2) µm^lbinn | Length dependence of glkb1. | default | none |
| `lglkb2` | `lglkb2` | `f64 = 0.0` | (m/V) µm^lbinn | Length dependence of glkb2. | default | none |
| `lnftrp` | `lnftrp` | `f64 = 0.0` | (1/(eV cm^3)) µm^lbinn | Length dependence of nftrp. | default | none |
| `lnfalp` | `lnfalp` | `f64 = 0.0` | (cm s) µm^lbinn | Length dependence of nfalp. | default | none |
| `lvdiffj` | `lvdiffj` | `f64 = 0.0` | V µm^lbinn | Length dependence of vdiffj. | default | none |
| `libpc1` | `libpc1` | `f64 = 0.0` | Ω µm^lbinn | Length dependence of ibpc1. | default | none |
| `libpc2` | `libpc2` | `f64 = 0.0` | (1/V) µm^lbinn | Length dependence of ibpc2. | default | none |
| `lcgbo` | `lcgbo` | `f64 = 0.0` | (F/m) µm^lbinn | Length dependence of cgbo. | default | none |
| `lcvdsover` | `lcvdsover` | `f64 = 0.0` | µm^lbinn | Length dependence of cvdsover. | default | none |
| `lfalph` | `lfalph` | `f64 = 0.0` | µm^lbinn | Length dependence of falph. | default | none |
| `lnpext` | `lnpext` | `f64 = 0.0` | (1/cm^3) µm^lbinn | Length dependence of npext. | default | none |
| `lpowrat` | `lpowrat` | `f64 = 0.0` | µm^lbinn | Length dependence of powrat. | default | none |
| `lrd` | `lrd` | `f64 = 0.0` | (ohm m) µm^lbinn | Length dependence of rd. | default | none |
| `lrd22` | `lrd22` | `f64 = 0.0` | (1/V) µm^lbinn | Length dependence of rd22. | default | none |
| `lrd23` | `lrd23` | `f64 = 0.0` | µm^lbinn | Length dependence of rd23. | default | none |
| `lrd24` | `lrd24` | `f64 = 0.0` | (1/V) µm^lbinn | Length dependence of rd24. | default | none |
| `lrdict1` | `lrdict1` | `f64 = 0.0` | µm^lbinn | Length dependence of rdict1. | default | none |
| `lrdov13` | `lrdov13` | `f64 = 0.0` | µm^lbinn | Length dependence of rdov13. | default | none |
| `lrdslp1` | `lrdslp1` | `f64 = 0.0` | µm^lbinn | Length dependence of rdslp1. | default | none |
| `lrdvb` | `lrdvb` | `f64 = 0.0` | (1/V) µm^lbinn | Length dependence of rdvb. | default | none |
| `lrdvd` | `lrdvd` | `f64 = 0.0` | (1/V) µm^lbinn | Length dependence of rdvd. | default | none |
| `lrdvg11` | `lrdvg11` | `f64 = 0.0` | V µm^lbinn | Length dependence of rdvg11. | default | none |
| `lrs` | `lrs` | `f64 = 0.0` | (ohm m) µm^lbinn | Length dependence of rs. | default | none |
| `lrth0` | `lrth0` | `f64 = 0.0` | (K m/W) µm^lbinn | Length dependence of rth0. | default | none |
| `lvover` | `lvover` | `f64 = 0.0` | m^{voverp} µm^lbinn | Length dependence of vover. | default | none |
| `ljs0d` | `ljs0d` | `Option<f64>` | (A/m^2) µm^lbinn | Length dependence of js0d. | computed | none |
| `ljs0swd` | `ljs0swd` | `Option<f64>` | (A/m) µm^lbinn | Length dependence of js0swd. | computed | none |
| `lnjd` | `lnjd` | `Option<f64>` | - µm^lbinn | Length dependence of njd. | computed | none |
| `lcisbkd` | `lcisbkd` | `Option<f64>` | A µm^lbinn | Length dependence of cisbkd. | computed | none |
| `lvdiffjd` | `lvdiffjd` | `Option<f64>` | V µm^lbinn | Length dependence of vdiffjd. | computed | none |
| `ljs0s` | `ljs0s` | `Option<f64>` | (A/m^2) µm^lbinn | Length dependence of js0s. | computed | none |
| `ljs0sws` | `ljs0sws` | `Option<f64>` | (A/m) µm^lbinn | Length dependence of js0sws. | computed | none |
| `lnjs` | `lnjs` | `Option<f64>` | - µm^lbinn | Length dependence of njs. | computed | none |
| `lcisbks` | `lcisbks` | `Option<f64>` | A µm^lbinn | Length dependence of cisbks. | computed | none |
| `lvdiffjs` | `lvdiffjs` | `Option<f64>` | V µm^lbinn | Length dependence of vdiffjs. | computed | none |
| `wvmax` | `wvmax` | `f64 = 0.0` | (cm/s) µm^wbinn | Width dependence of vmax. | default | none |
| `wbgtmp1` | `wbgtmp1` | `f64 = 0.0` | (V/K) µm^wbinn | Width dependence of bgtmp1. | default | none |
| `wbgtmp2` | `wbgtmp2` | `f64 = 0.0` | (V/K^2) µm^wbinn | Width dependence of bgtmp2. | default | none |
| `weg0` | `weg0` | `f64 = 0.0` | eV µm^wbinn | Width dependence of eg0. | default | none |
| `wvfbover` | `wvfbover` | `f64 = 0.0` | V µm^wbinn | Width dependence of vfbover. | default | none |
| `wnover` | `wnover` | `f64 = 0.0` | (1/cm^3) µm^wbinn | Width dependence of nover. | default | none |
| `wnovers` | `wnovers` | `f64 = 0.0` | (1/cm^3) µm^wbinn | Width dependence of novers on source side. | default | none |
| `wwl2` | `wwl2` | `f64 = 0.0` | µm^wbinn | Width dependence of wl2. | default | none |
| `wvfbc` | `wvfbc` | `f64 = 0.0` | V µm^wbinn | Width dependence of vfbc. | default | none |
| `wnsubc` | `wnsubc` | `f64 = 0.0` | (1/cm^3) µm^wbinn | Width dependence of nsubc. | default | none |
| `wnsubp` | `wnsubp` | `f64 = 0.0` | (1/cm^3) µm^wbinn | Width dependence of nsubp. | default | none |
| `wscp1` | `wscp1` | `f64 = 0.0` | - µm^wbinn | Width dependence of scp1. | default | none |
| `wscp2` | `wscp2` | `f64 = 0.0` | (1/V) µm^wbinn | Width dependence of scp2. | default | none |
| `wscp3` | `wscp3` | `f64 = 0.0` | (m/V) µm^wbinn | Width dependence of scp3. | default | none |
| `wsc1` | `wsc1` | `f64 = 0.0` | - µm^wbinn | Width dependence of sc1. | default | none |
| `wsc2` | `wsc2` | `f64 = 0.0` | (1/V) µm^wbinn | Width dependence of sc2. | default | none |
| `wsc3` | `wsc3` | `f64 = 0.0` | (m/V) µm^wbinn | Width dependence of sc3. | default | none |
| `wpgd1` | `wpgd1` | `f64 = 0.0` | V µm^wbinn | Width dependence of pgd1. | default | none |
| `wndep` | `wndep` | `f64 = 0.0` | - µm^wbinn | Width dependence of ndep. | default | none |
| `wninv` | `wninv` | `f64 = 0.0` | - µm^wbinn | Width dependence of ninv. | default | none |
| `wmuecb0` | `wmuecb0` | `f64 = 0.0` | (cm^2/Vs) µm^wbinn | Width dependence of muecb0. | default | none |
| `wmuecb1` | `wmuecb1` | `f64 = 0.0` | (cm^2/Vs) µm^wbinn | Width dependence of muecb1. | default | none |
| `wmueph1` | `wmueph1` | `f64 = 0.0` | (cm^2/(V s)) µm^wbinn | Width dependence of mueph1. | default | none |
| `wvtmp` | `wvtmp` | `f64 = 0.0` | V µm^wbinn | Width dependence of vtmp. | default | none |
| `wwvth0` | `wwvth0` | `f64 = 0.0` | (V μm) µm^wbinn | Width dependence of wvth0. | default | none |
| `wmuesr1` | `wmuesr1` | `f64 = 0.0` | - µm^wbinn | Width dependence of muesr1. | default | none |
| `wmuetmp` | `wmuetmp` | `f64 = 0.0` | - µm^wbinn | Width dependence of muetmp. | default | none |
| `wsub1` | `wsub1` | `f64 = 0.0` | (1/V) µm^wbinn | Width dependence of sub1. | default | none |
| `wsub2` | `wsub2` | `f64 = 0.0` | V µm^wbinn | Width dependence of sub2. | default | none |
| `wsvds` | `wsvds` | `f64 = 0.0` | µm^wbinn | Width dependence of svds. | default | none |
| `wsvbs` | `wsvbs` | `f64 = 0.0` | µm^wbinn | Width dependence of svbs. | default | none |
| `wsvgs` | `wsvgs` | `f64 = 0.0` | µm^wbinn | Width dependence of svgs. | default | none |
| `wfn1` | `wfn1` | `f64 = 0.0` | µm^wbinn | Width dependence of fn1. | default | none |
| `wfn2` | `wfn2` | `f64 = 0.0` | µm^wbinn | Width dependence of fn2. | default | none |
| `wfn3` | `wfn3` | `f64 = 0.0` | µm^wbinn | Width dependence of fn3. | default | none |
| `wfvbs` | `wfvbs` | `f64 = 0.0` | µm^wbinn | Width dependence of fvbs. | default | none |
| `wnsti` | `wnsti` | `f64 = 0.0` | (1/cm^3) µm^wbinn | Width dependence of nsti. | default | none |
| `wwsti` | `wwsti` | `f64 = 0.0` | m µm^wbinn | Width dependence of wsti. | default | none |
| `wscsti1` | `wscsti1` | `f64 = 0.0` | - µm^wbinn | Width dependence of scsti1. | default | none |
| `wscsti2` | `wscsti2` | `f64 = 0.0` | (1/V) µm^wbinn | Width dependence of scsti2. | default | none |
| `wvthsti` | `wvthsti` | `f64 = 0.0` | V µm^wbinn | Width dependence of vthsti. | default | none |
| `wmuesti1` | `wmuesti1` | `f64 = 0.0` | µm^wbinn | Width dependence of muesti1. | default | none |
| `wmuesti2` | `wmuesti2` | `f64 = 0.0` | µm^wbinn | Width dependence of muesti2. | default | none |
| `wmuesti3` | `wmuesti3` | `f64 = 0.0` | µm^wbinn | Width dependence of muesti3. | default | none |
| `wnsubpsti1` | `wnsubpsti1` | `f64 = 0.0` | µm^wbinn | Width dependence of nsubpsti1. | default | none |
| `wnsubpsti2` | `wnsubpsti2` | `f64 = 0.0` | m µm^wbinn | Width dependence of nsubpsti2. | default | none |
| `wnsubpsti3` | `wnsubpsti3` | `f64 = 0.0` | µm^wbinn | Width dependence of nsubpsti3. | default | none |
| `wcgso` | `wcgso` | `f64 = 0.0` | (F/m) µm^wbinn | Width dependence of cgso. | default | none |
| `wcgdo` | `wcgdo` | `f64 = 0.0` | (F/m) µm^wbinn | Width dependence of cgdo. | default | none |
| `wjs0` | `wjs0` | `f64 = 0.0` | (A/m^2) µm^wbinn | Width dependence of js0. | default | none |
| `wjs0sw` | `wjs0sw` | `f64 = 0.0` | (A/m) µm^wbinn | Width dependence of js0sw. | default | none |
| `wnj` | `wnj` | `f64 = 0.0` | - µm^wbinn | Width dependence of nj. | default | none |
| `wcisbk` | `wcisbk` | `f64 = 0.0` | A µm^wbinn | Width dependence of cisbk. | default | none |
| `wclm1` | `wclm1` | `f64 = 0.0` | - µm^wbinn | Width dependence of clm1. | default | none |
| `wclm2` | `wclm2` | `f64 = 0.0` | (1/m) µm^wbinn | Width dependence of clm2. | default | none |
| `wclm3` | `wclm3` | `f64 = 0.0` | - µm^wbinn | Width dependence of clm3. | default | none |
| `wwfc` | `wwfc` | `f64 = 0.0` | (m*F/(cm^2)) µm^wbinn | Width dependence of wfc. | default | none |
| `wgidl1` | `wgidl1` | `f64 = 0.0` | ? µm^wbinn | Width dependence of gidl1. | default | none |
| `wgidl2` | `wgidl2` | `f64 = 0.0` | ? µm^wbinn | Width dependence of gidl2. | default | none |
| `wgleak1` | `wgleak1` | `f64 = 0.0` | (A*V^(-3/2)/C) µm^wbinn | Width dependence of gleak1. | default | none |
| `wgleak2` | `wgleak2` | `f64 = 0.0` | (V^(-1/2)/m) µm^wbinn | Width dependence of gleak2. | default | none |
| `wgleak3` | `wgleak3` | `f64 = 0.0` | - µm^wbinn | Width dependence of gleak3. | default | none |
| `wgleak6` | `wgleak6` | `f64 = 0.0` | V µm^wbinn | Width dependence of gleak6. | default | none |
| `wglksd1` | `wglksd1` | `f64 = 0.0` | (A*m/V^2) µm^wbinn | Width dependence of glksd1. | default | none |
| `wglksd2` | `wglksd2` | `f64 = 0.0` | (1/(V*m)) µm^wbinn | Width dependence of glksd2. | default | none |
| `wglkb1` | `wglkb1` | `f64 = 0.0` | (A/V^2) µm^wbinn | Width dependence of glkb1. | default | none |
| `wglkb2` | `wglkb2` | `f64 = 0.0` | (m/V) µm^wbinn | Width dependence of glkb2. | default | none |
| `wnftrp` | `wnftrp` | `f64 = 0.0` | (1/(eV cm^3)) µm^wbinn | Width dependence of nftrp. | default | none |
| `wnfalp` | `wnfalp` | `f64 = 0.0` | (cm s) µm^wbinn | Width dependence of nfalp. | default | none |
| `wvdiffj` | `wvdiffj` | `f64 = 0.0` | V µm^wbinn | Width dependence of vdiffj. | default | none |
| `wibpc1` | `wibpc1` | `f64 = 0.0` | Ω µm^wbinn | Width dependence of ibpc1. | default | none |
| `wibpc2` | `wibpc2` | `f64 = 0.0` | (1/V) µm^wbinn | Width dependence of ibpc2. | default | none |
| `wcgbo` | `wcgbo` | `f64 = 0.0` | (F/m) µm^wbinn | Width dependence of cgbo. | default | none |
| `wcvdsover` | `wcvdsover` | `f64 = 0.0` | µm^wbinn | Width dependence of cvdsover. | default | none |
| `wfalph` | `wfalph` | `f64 = 0.0` | µm^wbinn | Width dependence of falph. | default | none |
| `wnpext` | `wnpext` | `f64 = 0.0` | (1/cm^3) µm^wbinn | Width dependence of npext. | default | none |
| `wpowrat` | `wpowrat` | `f64 = 0.0` | µm^wbinn | Width dependence of powrat. | default | none |
| `wrd` | `wrd` | `f64 = 0.0` | (ohm m) µm^wbinn | Width dependence of rd. | default | none |
| `wrd22` | `wrd22` | `f64 = 0.0` | (1/V) µm^wbinn | Width dependence of rd22. | default | none |
| `wrd23` | `wrd23` | `f64 = 0.0` | µm^wbinn | Width dependence of rd23. | default | none |
| `wrd24` | `wrd24` | `f64 = 0.0` | (1/V) µm^wbinn | Width dependence of rd24. | default | none |
| `wrdict1` | `wrdict1` | `f64 = 0.0` | µm^wbinn | Width dependence of rdict1. | default | none |
| `wrdov13` | `wrdov13` | `f64 = 0.0` | µm^wbinn | Width dependence of rdov13. | default | none |
| `wrdslp1` | `wrdslp1` | `f64 = 0.0` | µm^wbinn | Width dependence of rdslp1. | default | none |
| `wrdvb` | `wrdvb` | `f64 = 0.0` | (1/V) µm^wbinn | Width dependence of rdvb. | default | none |
| `wrdvd` | `wrdvd` | `f64 = 0.0` | (1/V) µm^wbinn | Width dependence of rdvd. | default | none |
| `wrdvg11` | `wrdvg11` | `f64 = 0.0` | V µm^wbinn | Width dependence of rdvg11. | default | none |
| `wrs` | `wrs` | `f64 = 0.0` | (ohm m) µm^wbinn | Width dependence of rs. | default | none |
| `wrth0` | `wrth0` | `f64 = 0.0` | (K m/W) µm^wbinn | Width dependence of rth0. | default | none |
| `wvover` | `wvover` | `f64 = 0.0` | m^{voverp} µm^wbinn | Width dependence of vover. | default | none |
| `wjs0d` | `wjs0d` | `Option<f64>` | — | Wength dependence of js0d. | computed | none |
| `wjs0swd` | `wjs0swd` | `Option<f64>` | — | Wength dependence of js0swd. | computed | none |
| `wnjd` | `wnjd` | `Option<f64>` | — | Wength dependence of njd. | computed | none |
| `wcisbkd` | `wcisbkd` | `Option<f64>` | — | Wength dependence of cisbkd. | computed | none |
| `wvdiffjd` | `wvdiffjd` | `Option<f64>` | — | Wength dependence of vdiffjd. | computed | none |
| `wjs0s` | `wjs0s` | `Option<f64>` | — | Wength dependence of js0s. | computed | none |
| `wjs0sws` | `wjs0sws` | `Option<f64>` | — | Wength dependence of js0sws. | computed | none |
| `wnjs` | `wnjs` | `Option<f64>` | — | Wength dependence of njs. | computed | none |
| `wcisbks` | `wcisbks` | `Option<f64>` | — | Wength dependence of cisbks. | computed | none |
| `wvdiffjs` | `wvdiffjs` | `Option<f64>` | — | Wength dependence of vdiffjs. | computed | none |
| `pvmax` | `pvmax` | `f64 = 0.0` | (cm/s) µm^(lbinn+wbinn) | Cross-term dependence of vmax. | default | none |
| `pbgtmp1` | `pbgtmp1` | `f64 = 0.0` | (V/K) µm^(lbinn+wbinn) | Cross-term dependence of bgtmp1. | default | none |
| `pbgtmp2` | `pbgtmp2` | `f64 = 0.0` | (V/K^2) µm^(lbinn+wbinn) | Cross-term dependence of bgtmp2. | default | none |
| `peg0` | `peg0` | `f64 = 0.0` | eV µm^(lbinn+wbinn) | Cross-term dependence of eg0. | default | none |
| `pvfbover` | `pvfbover` | `f64 = 0.0` | V µm^(lbinn+wbinn) | Cross-term dependence of vfbover. | default | none |
| `pnover` | `pnover` | `f64 = 0.0` | (1/cm^3) µm^(lbinn+wbinn) | Cross-term dependence of nover. | default | none |
| `pnovers` | `pnovers` | `f64 = 0.0` | (1/cm^3) µm^(lbinn+wbinn) | Cross-term dependence of nover on source side. | default | none |
| `pwl2` | `pwl2` | `f64 = 0.0` | µm^(lbinn+wbinn) | Cross-term dependence of wl2. | default | none |
| `pvfbc` | `pvfbc` | `f64 = 0.0` | V µm^(lbinn+wbinn) | Cross-term dependence of vfbc. | default | none |
| `pnsubc` | `pnsubc` | `f64 = 0.0` | (1/cm^3) µm^(lbinn+wbinn) | Cross-term dependence of nsubc. | default | none |
| `pnsubp` | `pnsubp` | `f64 = 0.0` | (1/cm^3) µm^(lbinn+wbinn) | Cross-term dependence of nsubp. | default | none |
| `pscp1` | `pscp1` | `f64 = 0.0` | - µm^(lbinn+wbinn) | Cross-term dependence of scp1. | default | none |
| `pscp2` | `pscp2` | `f64 = 0.0` | (1/V) µm^(lbinn+wbinn) | Cross-term dependence of scp2. | default | none |
| `pscp3` | `pscp3` | `f64 = 0.0` | (m/V) µm^(lbinn+wbinn) | Cross-term dependence of scp3. | default | none |
| `psc1` | `psc1` | `f64 = 0.0` | - µm^(lbinn+wbinn) | Cross-term dependence of sc1. | default | none |
| `psc2` | `psc2` | `f64 = 0.0` | (1/V) µm^(lbinn+wbinn) | Cross-term dependence of sc2. | default | none |
| `psc3` | `psc3` | `f64 = 0.0` | (m/V) µm^(lbinn+wbinn) | Cross-term dependence of sc3. | default | none |
| `ppgd1` | `ppgd1` | `f64 = 0.0` | V µm^(lbinn+wbinn) | Cross-term dependence of pgd1. | default | none |
| `pndep` | `pndep` | `f64 = 0.0` | - µm^(lbinn+wbinn) | Cross-term dependence of ndep. | default | none |
| `pninv` | `pninv` | `f64 = 0.0` | - µm^(lbinn+wbinn) | Cross-term dependence of ninv. | default | none |
| `pmuecb0` | `pmuecb0` | `f64 = 0.0` | (cm^2/Vs) µm^(lbinn+wbinn) | Cross-term dependence of muecb0. | default | none |
| `pmuecb1` | `pmuecb1` | `f64 = 0.0` | (cm^2/Vs) µm^(lbinn+wbinn) | Cross-term dependence of muecb1. | default | none |
| `pmueph1` | `pmueph1` | `f64 = 0.0` | (cm^2/(V s)) µm^(lbinn+wbinn) | Cross-term dependence of mueph1. | default | none |
| `pvtmp` | `pvtmp` | `f64 = 0.0` | V µm^(lbinn+wbinn) | Cross-term dependence of vtmp. | default | none |
| `pwvth0` | `pwvth0` | `f64 = 0.0` | (V μm) µm^(lbinn+wbinn) | Cross-term dependence of wvth0. | default | none |
| `pmuesr1` | `pmuesr1` | `f64 = 0.0` | - µm^(lbinn+wbinn) | Cross-term dependence of muesr1. | default | none |
| `pmuetmp` | `pmuetmp` | `f64 = 0.0` | - µm^(lbinn+wbinn) | Cross-term dependence of muetmp. | default | none |
| `psub1` | `psub1` | `f64 = 0.0` | (1/V) µm^(lbinn+wbinn) | Cross-term dependence of sub1. | default | none |
| `psub2` | `psub2` | `f64 = 0.0` | V µm^(lbinn+wbinn) | Cross-term dependence of sub2. | default | none |
| `psvds` | `psvds` | `f64 = 0.0` | µm^(lbinn+wbinn) | Cross-term dependence of svds. | default | none |
| `psvbs` | `psvbs` | `f64 = 0.0` | µm^(lbinn+wbinn) | Cross-term dependence of svbs. | default | none |
| `psvgs` | `psvgs` | `f64 = 0.0` | µm^(lbinn+wbinn) | Cross-term dependence of svgs. | default | none |
| `pfn1` | `pfn1` | `f64 = 0.0` | µm^(lbinn+wbinn) | Cross-term dependence of fn1. | default | none |
| `pfn2` | `pfn2` | `f64 = 0.0` | µm^(lbinn+wbinn) | Cross-term dependence of fn2. | default | none |
| `pfn3` | `pfn3` | `f64 = 0.0` | µm^(lbinn+wbinn) | Cross-term dependence of fn3. | default | none |
| `pfvbs` | `pfvbs` | `f64 = 0.0` | µm^(lbinn+wbinn) | Cross-term dependence of fvbs. | default | none |
| `pnsti` | `pnsti` | `f64 = 0.0` | (1/cm^3) µm^(lbinn+wbinn) | Cross-term dependence of nsti. | default | none |
| `pwsti` | `pwsti` | `f64 = 0.0` | m µm^(lbinn+wbinn) | Cross-term dependence of wsti. | default | none |
| `pscsti1` | `pscsti1` | `f64 = 0.0` | - µm^(lbinn+wbinn) | Cross-term dependence of scsti1. | default | none |
| `pscsti2` | `pscsti2` | `f64 = 0.0` | (1/V) µm^(lbinn+wbinn) | Cross-term dependence of scsti2. | default | none |
| `pvthsti` | `pvthsti` | `f64 = 0.0` | V µm^(lbinn+wbinn) | Cross-term dependence of vthsti. | default | none |
| `pmuesti1` | `pmuesti1` | `f64 = 0.0` | µm^(lbinn+wbinn) | Cross-term dependence of muesti1. | default | none |
| `pmuesti2` | `pmuesti2` | `f64 = 0.0` | µm^(lbinn+wbinn) | Cross-term dependence of muesti2. | default | none |
| `pmuesti3` | `pmuesti3` | `f64 = 0.0` | µm^(lbinn+wbinn) | Cross-term dependence of muesti3. | default | none |
| `pnsubpsti1` | `pnsubpsti1` | `f64 = 0.0` | µm^(lbinn+wbinn) | Cross-term dependence of nsubpsti1. | default | none |
| `pnsubpsti2` | `pnsubpsti2` | `f64 = 0.0` | m µm^(lbinn+wbinn) | Cross-term dependence of nsubpsti2. | default | none |
| `pnsubpsti3` | `pnsubpsti3` | `f64 = 0.0` | µm^(lbinn+wbinn) | Cross-term dependence of nsubpsti3. | default | none |
| `pcgso` | `pcgso` | `f64 = 0.0` | (F/m) µm^(lbinn+wbinn) | Cross-term dependence of cgso. | default | none |
| `pcgdo` | `pcgdo` | `f64 = 0.0` | (F/m) µm^(lbinn+wbinn) | Cross-term dependence of cgdo. | default | none |
| `pjs0` | `pjs0` | `f64 = 0.0` | (A/m^2) µm^(lbinn+wbinn) | Cross-term dependence of js0. | default | none |
| `pjs0sw` | `pjs0sw` | `f64 = 0.0` | (A/m) µm^(lbinn+wbinn) | Cross-term dependence of js0sw. | default | none |
| `pnj` | `pnj` | `f64 = 0.0` | - µm^(lbinn+wbinn) | Cross-term dependence of nj. | default | none |
| `pcisbk` | `pcisbk` | `f64 = 0.0` | A µm^(lbinn+wbinn) | Cross-term dependence of cisbk. | default | none |
| `pclm1` | `pclm1` | `f64 = 0.0` | - µm^(lbinn+wbinn) | Cross-term dependence of clm1. | default | none |
| `pclm2` | `pclm2` | `f64 = 0.0` | (1/m) µm^(lbinn+wbinn) | Cross-term dependence of clm2. | default | none |
| `pclm3` | `pclm3` | `f64 = 0.0` | - µm^(lbinn+wbinn) | Cross-term dependence of clm3. | default | none |
| `pwfc` | `pwfc` | `f64 = 0.0` | (m*F/(cm^2)) µm^(lbinn+wbinn) | Cross-term dependence of wfc. | default | none |
| `pgidl1` | `pgidl1` | `f64 = 0.0` | ? µm^(lbinn+wbinn) | Cross-term dependence of gidl1. | default | none |
| `pgidl2` | `pgidl2` | `f64 = 0.0` | ? µm^(lbinn+wbinn) | Cross-term dependence of gidl2. | default | none |
| `pgleak1` | `pgleak1` | `f64 = 0.0` | (A*V^(-3/2)/C) µm^(lbinn+wbinn) | Cross-term dependence of gleak1. | default | none |
| `pgleak2` | `pgleak2` | `f64 = 0.0` | (V^(-1/2)/m) µm^(lbinn+wbinn) | Cross-term dependence of gleak2. | default | none |
| `pgleak3` | `pgleak3` | `f64 = 0.0` | - µm^(lbinn+wbinn) | Cross-term dependence of gleak3. | default | none |
| `pgleak6` | `pgleak6` | `f64 = 0.0` | V µm^(lbinn+wbinn) | Cross-term dependence of gleak6. | default | none |
| `pglksd1` | `pglksd1` | `f64 = 0.0` | (A*m/V^2) µm^(lbinn+wbinn) | Cross-term dependence of glksd1. | default | none |
| `pglksd2` | `pglksd2` | `f64 = 0.0` | (1/(V*m)) µm^(lbinn+wbinn) | Cross-term dependence of glksd2. | default | none |
| `pglkb1` | `pglkb1` | `f64 = 0.0` | (A/V^2) µm^(lbinn+wbinn) | Cross-term dependence of glkb1. | default | none |
| `pglkb2` | `pglkb2` | `f64 = 0.0` | (m/V) µm^(lbinn+wbinn) | Cross-term dependence of glkb2. | default | none |
| `pnftrp` | `pnftrp` | `f64 = 0.0` | (1/(eV cm^3)) µm^(lbinn+wbinn) | Cross-term dependence of nftrp. | default | none |
| `pnfalp` | `pnfalp` | `f64 = 0.0` | (cm s) µm^(lbinn+wbinn) | Cross-term dependence of nfalp. | default | none |
| `pvdiffj` | `pvdiffj` | `f64 = 0.0` | V µm^(lbinn+wbinn) | Cross-term dependence of vdiffj. | default | none |
| `pibpc1` | `pibpc1` | `f64 = 0.0` | Ω µm^(lbinn+wbinn) | Cross-term dependence of ibpc1. | default | none |
| `pibpc2` | `pibpc2` | `f64 = 0.0` | (1/V) µm^(lbinn+wbinn) | Cross-term dependence of ibpc2. | default | none |
| `pcgbo` | `pcgbo` | `f64 = 0.0` | (F/m) µm^(lbinn+wbinn) | Cross-term dependence of cgbo. | default | none |
| `pcvdsover` | `pcvdsover` | `f64 = 0.0` | µm^(lbinn+wbinn) | Cross-term dependence of cvdsover. | default | none |
| `pfalph` | `pfalph` | `f64 = 0.0` | µm^(lbinn+wbinn) | Cross-term dependence of falph. | default | none |
| `pnpext` | `pnpext` | `f64 = 0.0` | (1/cm^3) µm^(lbinn+wbinn) | Cross-term dependence of npext. | default | none |
| `ppowrat` | `ppowrat` | `f64 = 0.0` | µm^(lbinn+wbinn) | Cross-term dependence of powrat. | default | none |
| `prd` | `prd` | `f64 = 0.0` | (ohm m) µm^(lbinn+wbinn) | Cross-term dependence of rd. | default | none |
| `prd22` | `prd22` | `f64 = 0.0` | (1/V) µm^(lbinn+wbinn) | Cross-term dependence of rd22. | default | none |
| `prd23` | `prd23` | `f64 = 0.0` | µm^(lbinn+wbinn) | Cross-term dependence of rd23. | default | none |
| `prd24` | `prd24` | `f64 = 0.0` | (1/V) µm^(lbinn+wbinn) | Cross-term dependence of rd24. | default | none |
| `prdict1` | `prdict1` | `f64 = 0.0` | µm^(lbinn+wbinn) | Cross-term dependence of rdict1. | default | none |
| `prdov13` | `prdov13` | `f64 = 0.0` | µm^(lbinn+wbinn) | Cross-term dependence of rdov13. | default | none |
| `prdslp1` | `prdslp1` | `f64 = 0.0` | µm^(lbinn+wbinn) | Cross-term dependence of rdslp1. | default | none |
| `prdvb` | `prdvb` | `f64 = 0.0` | (1/V) µm^(lbinn+wbinn) | Cross-term dependence of rdvb. | default | none |
| `prdvd` | `prdvd` | `f64 = 0.0` | (1/V) µm^(lbinn+wbinn) | Cross-term dependence of rdvd. | default | none |
| `prdvg11` | `prdvg11` | `f64 = 0.0` | V µm^(lbinn+wbinn) | Cross-term dependence of rdvg11. | default | none |
| `prs` | `prs` | `f64 = 0.0` | (ohm m) µm^(lbinn+wbinn) | Cross-term dependence of rs. | default | none |
| `prth0` | `prth0` | `f64 = 0.0` | (K m/W) µm^(lbinn+wbinn) | Cross-term dependence of rth0. | default | none |
| `pvover` | `pvover` | `f64 = 0.0` | m^{voverp} µm^(lbinn+wbinn) | Cross-term dependence of vover. | default | none |
| `pjs0d` | `pjs0d` | `Option<f64>` | (A/m^2) µm^(lbinn+wbinn) | Cross-term dependence of js0d. | computed | none |
| `pjs0swd` | `pjs0swd` | `Option<f64>` | (A/m) µm^(lbinn+wbinn) | Cross-term dependence of js0swd. | computed | none |
| `pnjd` | `pnjd` | `Option<f64>` | - µm^(lbinn+wbinn) | Cross-term dependence of njd. | computed | none |
| `pcisbkd` | `pcisbkd` | `Option<f64>` | A µm^(lbinn+wbinn) | Cross-term dependence of cisbkd. | computed | none |
| `pvdiffjd` | `pvdiffjd` | `Option<f64>` | V µm^(lbinn+wbinn) | Cross-term dependence of vdiffjd. | computed | none |
| `pjs0s` | `pjs0s` | `Option<f64>` | (A/m^2) µm^(lbinn+wbinn) | Cross-term dependence of js0s. | computed | none |
| `pjs0sws` | `pjs0sws` | `Option<f64>` | (A/m) µm^(lbinn+wbinn) | Cross-term dependence of js0sws. | computed | none |
| `pnjs` | `pnjs` | `Option<f64>` | - µm^(lbinn+wbinn) | Cross-term dependence of njs. | computed | none |
| `pcisbks` | `pcisbks` | `Option<f64>` | A µm^(lbinn+wbinn) | Cross-term dependence of cisbks. | computed | none |
| `pvdiffjs` | `pvdiffjs` | `Option<f64>` | V µm^(lbinn+wbinn) | Cross-term dependence of vdiffjs. | computed | none |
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
| `ic` | `ic` | `[Option<f64>; 3] = [None, None, None]` | V | Initial voltages, in ngspice's order: the D-S, G-S, B-S node differences. Each given element holds its branch in the operating point of a transient (section 16 H7); one left out holds nothing. In ngspice a card of k values gives the first k elements. | option, element by element | none |
| `cosubnode` | — | `i32 = 0` | — | ngspice's switch of the fifth node (1 the substrate, 0 the temperature node), bound by the variant module to the value its terminal list needs: 0 for `...` and `...SelfHeating`, 1 for `...Substrate` and `...SubstrateSelfHeating` (a param of the private `...Device` only; ngspice reads it nowhere but in the node assignment, `hsmhvset.c` 923-942, `hsmhv2set.c` 1150-1167, so with four nodes no value changes anything). | structural | none |
| `substrate_port` | — | `bool = false` | — | Whether `sub` is a terminal (the `...Substrate...` variants) or held by the module, bound by the variant module (a param of the private `...Device` only). | structural | none |
| `thermal_port` | — | `bool = false` | — | Whether `t` is a terminal (the `...SelfHeating` variants) or the module's own temperature node, bound by the variant module (a param of the private `...Device` only). | structural | `(!thermal_port \|\| (substrate_port && cosubnode != 0) \|\| (!substrate_port && cosubnode == 0)) && (!substrate_port \|\| cosubnode != 0 \|\| coselfheat <= 0 \|\| thermal_port)` |

### The terminal lists of `HisimHv2`

Each list of terminals ngspice accepts is a module (design 3.1 rule 4). Every module below has the params of the table above, row for row, except the structural rows (`cosubnode`, `substrate_port`, `thermal_port`), which it binds; it places the private device module with the terminals it lacks as its own internal nodes. `t` is of the nature `Thermal`; the others are `Electrical`.

| Module | Terminals | ngspice's node list |
| --- | --- | --- |
| `HisimHv2` | `d, g, s, b` | four nodes: no substrate node; with `coselfheat` above 0 the temperature node is the module's own |
| `HisimHv2Substrate` | `d, g, s, b, sub` | five nodes with `cosubnode` 1: the substrate `sub` (the module binds `cosubnode` 1) |
| `HisimHv2SelfHeating` | `d, g, s, b, t` | five nodes with `cosubnode` 0: the fifth is the temperature node `t` (the module binds `cosubnode` 0) |
| `HisimHv2SubstrateSelfHeating` | `d, g, s, b, sub, t` | six nodes (`cosubnode` 1, else ngspice stops): the substrate and the temperature node (the module binds `cosubnode` 1) |

An ngspice instance whose fifth node is ground (`0`) is not `HisimHv2SelfHeating` with `t` on `gnd`, which holds the temperature rise at 0: `hsmhv2set.c` 1167-1168 switch the fifth node to the temperature node, and with `coselfheat` above 0 lines 1171-1175 make an internal one when its number is not above 0. Its twin is `HisimHv2` with four nodes (measured in ngspice-47: the same drain current; with self-heating it differs from the rise held at 0). With `cosubnode` 1 it is the substrate node, and as for HiSIM_HV 1 ngspice takes its bias as 0 (`hsmhv2ld.c` 426-430, 448): its twin is `HisimHv2Substrate` with `sub` on the source's node (HSM-7 of deviations.md).

## Ngspice parameters with no param

| ngspice | Device | Row of design section 3.9 |
| --- | --- | --- |
| `level`, `version` | hisim2 | `level-version`: the module |
| `nmos`, `pmos` | hisim2 | `type-keyword`: the param `polarity` |
| `sens_*` | hisim2 | `sens` |
| `level`, `version` | hisimhv1 | `level-version`: the module |
| `nmos`, `pmos` | hisimhv1 | `type-keyword`: the param `polarity` |
| `sens_*` | hisimhv1 | `sens` |
| `level`, `version` | hisimhv2 | `level-version`: the module |
| `nmos`, `pmos` | hisimhv2 | `type-keyword`: the param `polarity` |
| `sens_*` | hisimhv2 | `sens` |
| `version` (the string `1.x` or `2.x`) | hisimhv1 | `level-version`: the module (`HisimHv1` or `HisimHv2`) |
| `cosubnode` | hisimhv1 | `node-switch`: the terminal list: it only says whether a fifth node is the substrate or the temperature node, which the module's ports name, so each public module binds it in its placement of the private module (0 with four nodes or `t` fifth, 1 with `sub`) and has no param of the name |
| `version` (the string `1.x` or `2.x`) | hisimhv2 | `level-version`: the module (`HisimHv1` or `HisimHv2`) |
| `cosubnode` | hisimhv2 | `node-switch`: the terminal list: it only says whether a fifth node is the substrate or the temperature node, which the module's ports name, so each public module binds it in its placement of the private module (0 with four nodes or `t` fifth, 1 with `sub`) and has no param of the name |

## Decisions taken

1. **A real whose default is a constant and whose given-ness the setup does not read is `f64 = default`** (design 3.4 rule 1). **A real whose "given" flag the setup reads, whose default ngspice computes, or that has no default is `Option<f64>`** (rules 2 to 4): HiSIM_HV's `ldrift` is `ldrift1 + ldrift2` when left out (`hsmhv2set.c` 183), and `corg`, `corbnet` given change the node list, so none is a constant; the model task narrows an `Option` to `f64` where the read changes no value, and writes that in its notes.
2. **Selectors and counts are `i32`**, with the range the model accepts written by the model task as a `where` (design 3.3); flags are `bool`.
3. **`polarity`** is the enum of ngspice's type keywords, default the first (the n-type); ngspice has no default, the model card always names one (spec 22.13 rule 9).
4. **`tnom`** is `f64 = 27.0` degrees Celsius, ngspice's built-in nominal temperature (design 3.4 rule 6); `temp` and `dtemp` are as in the passive page (design 3.7 rule 1); `m` is `Option<f64>`, left out `multiplicity()`, else 1 (rule 4).
5. **`ic`** of `hisim2`, `hisimhv1`, `hisimhv2` is the param `ic: [Option<f64>; N]`, each element `None` left out, under ngspice's own name, its elements in ngspice's order (ngspice's table has no scalar initial condition for them; design 3.9 `ic-vector`, ruling 2026-12-22): each given element holds its branch in the operating point of a transient (section 16 H7), so a card that gives a part of the vector is written as it is.
6. **The `where` column is `none` where ngspice's setup and temperature functions return no error for the parameter**; the model task adds the `where`s of the errors it finds when it reads the setup (design 3.5 rule 1) and lists them in its notes.
7. **Units** come from ngspice's manual and the load function: where ngspice's parameter table gives no description, the row says so and the unit is the one the quantity has in the equation that reads it.
8. **The terminal lists of HiSIM_HV are modules, and the equations are written once** (T137, 2026-12-22). ngspice accepts four to six nodes (`inp2m.c`): with five, the fifth is the substrate when `cosubnode` is 1 and the temperature node when it is 0; six need `cosubnode` 1 (`hsmhvset.c` 920-955, `hsmhv2set.c` 1145-1176). Each list is a public module (`HisimHv1`, `HisimHv1Substrate`, `HisimHv1SelfHeating`, `HisimHv1SubstrateSelfHeating`, and the same for `HisimHv2`); the equations are in a private module per device (`...Device(d, g, s, b, sub, t)`) with the structural params `substrate_port` and `thermal_port`, placed by each public module, whose params are generated from the private block by `tools/variants.py`. `cosubnode` is no param of a public module: ngspice reads it only to name the fifth node, which the terminal list already names, so each public module binds the one value its list allows (a structural param of the private module, like `substrate_port`); with four nodes ngspice changes nothing for either value (measured: identical outputs with 0 and 1).
9. **`Hisim2` has four terminals only** and is one public module.
10. **`noise` is `i32 = 1` and `show` is `i32 = 0`**: ngspice overwrites `noise` to 1 in the setup whatever the card gives, and `show` only prints; both are params because the card may set them.
11. **The `co...` selectors** are `i32` with ngspice's default; the HiSIM setups warn on a value out of range and continue, so they take no `where`.
12. **Units of the binned params** (`l<name>`, `w<name>`, `p<name>`): the unit of `<name>` times µm^`lbinn` (µm^`wbinn`, µm^(`lbinn`+`wbinn`) for `p`): HiSIM divides by `Lbin = LG^lbinn` with `LG` the gate length in µm (`hsm2set.c` 71-73, 1020-1022). A description that carries its unit in brackets gives it; the units of the rows with no description in ngspice's table are taken from the HiSIM2 2.8 and HiSIM_HV manuals and the equations that read them.

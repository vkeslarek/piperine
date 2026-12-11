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

## `Mesa(d, g, s)`

ngspice: element `Z`, `.model ... nmf|pmf level=2|3|4` (`mesa/`). The Ytterdal MESA model: one table for the three levels, so `level` is the enum param `MesaLevel` (design 3.1 rule 2); its nodes: the primes of drain, source and gate and the two gate-junction nodes.

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `polarity` | `pmf`, `nmf` | `MesfetPolarity = MesfetPolarity::Nmf` | — | The type keyword of the model card: `pmf`, `nmf`. | default (ngspice has no default: the card names one) | none |
| `level` | `level` | `MesaLevel = MesaLevel::Level2` | — | The MESA level: 2, 3 or 4, one table for the three. | default (ngspice: 2) | none |
| `l` | `l` | `f64 = 1e-06` | m | Length of device. | default | none |
| `w` | `w` | `f64 = 2e-05` | m | Width of device. | default | none |
| `m` | `m` | `Option<f64>` | — | Parallel Multiplier. | option | none |
| `icvds` | `icvds` | `Option<f64>` | V | Initial D-S voltage. | computed | none |
| `icvgs` | `icvgs` | `Option<f64>` | V | Initial G-S voltage. | computed | none |
| `td` | `td` | `Option<f64>` | K | Instance drain temperature. | computed | none |
| `ts` | `ts` | `Option<f64>` | K | Instance source temperature. | computed | none |
| `dtemp` | `dtemp` | `f64 = 0.0` | K | Instance temperature difference. | default | none |
| `vto` | `vto` | `f64 = -1.26` | V | Pinch-off voltage. | default | none |
| `lambda` | `lambda` | `f64 = 0.045` | 1/V | Output conductance parameter. | default | none |
| `lambdahf` | `lambdahf` | `Option<f64>` | 1/V | Output conductance parameter at high frequencies. | computed | none |
| `beta` | `beta` | `f64 = 0.0085` | A/V^2 | Transconductance parameter. | default | none |
| `vs` | `vs` | `f64 = 150000.0` | m/s | Saturation velocity. | default | none |
| `rd` | `rd` | `f64 = 0.0` | Ω | Drain ohmic resistance. | default | none |
| `rs` | `rs` | `f64 = 0.0` | Ω | Source ohmic resistance. | default | none |
| `rg` | `rg` | `f64 = 0.0` | Ω | Gate ohmic resistance. | default | none |
| `ri` | `ri` | `f64 = 0.0` | Ω | Gate-source ohmic resistance. | default | none |
| `rf` | `rf` | `f64 = 0.0` | Ω | Gate-drain ohmic resistance. | default | none |
| `rdi` | `rdi` | `f64 = 0.0` | Ω | Intrinsic source ohmic resistance. | default | none |
| `rsi` | `rsi` | `f64 = 0.0` | Ω | Intrinsic drain ohmic resistance. | default | none |
| `phib` | `phib` | `Option<f64>` | J | Effective Schottky barrier height at room temperature. | computed | none |
| `phib1` | `phib1` | `f64 = 0.0` | J/K | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `astar` | `astar` | `f64 = 40000.0` | A/(m^2 K^2) | Effective Richardson constant. | default | none |
| `ggr` | `ggr` | `f64 = 40.0` | S | Reverse diode conductance. | default | none |
| `del` | `del` | `f64 = 0.04` | m | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `xchi` | `xchi` | `f64 = 0.033` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `n` | `n` | `f64 = 1.0` | — | Emission coefficient. | default | none |
| `eta` | `eta` | `f64 = 1.73` | — | Subthreshold ideality factor. | default | none |
| `m_knee` | `m` | `Option<f64>` | — | Knee shape parameter. | option | none |
| `mc` | `mc` | `f64 = 3.0` | — | Knee shape parameter. | default | none |
| `alpha` | `alpha` | `f64 = 0.0` | 1/V | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `sigma0` | `sigma0` | `f64 = 0.081` | — | Threshold voltage coefficient. | default | none |
| `vsigmat` | `vsigmat` | `f64 = 1.01` | V | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `vsigma` | `vsigma` | `f64 = 0.1` | V | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `mu` | `mu` | `f64 = 0.23` | cm^2/(V s) | Mobility. | default | none |
| `theta` | `theta` | `f64 = 0.0` | 1/V | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `mu1` | `mu1` | `f64 = 0.0` | cm^2/(V s) | Second mobility parameter. | default | none |
| `mu2` | `mu2` | `f64 = 0.0` | cm^2/(V s) | Third mobility parameter. | default | none |
| `d` | `d` | `f64 = 1.2e-07` | m | Depth of device. | default | none |
| `nd` | `nd` | `f64 = 2e23` | 1/m^3 | Doping density. | default | none |
| `du` | `du` | `f64 = 3.5e-08` | m | Depth of device. | default | none |
| `ndu` | `ndu` | `f64 = 1e22` | 1/m^3 | Doping density. | default | none |
| `th` | `th` | `f64 = 1e-08` | m | Thickness of delta doped layer. | default | none |
| `ndelta` | `ndelta` | `f64 = 6e24` | 1/m^2 | Delta doped layer doping density. | default | none |
| `delta` | `delta` | `f64 = 5.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `tc` | `tc` | `f64 = 0.0` | — | Transconductance compression factor. | default | none |
| `tvto` | `tvto` | `f64 = 0.0` | V/K | Temperature coefficient for vto. | default | none |
| `tlambda` | `tlambda` | `Option<f64>` | 1/K | Temperature coefficient for lambda. | computed | none |
| `teta0` | `teta0` | `Option<f64>` | 1/K | First temperature coefficient for eta. | computed | none |
| `teta1` | `teta1` | `f64 = 0.0` | 1/K^2 | Second temperature coefficient for eta. | default | none |
| `tmu` | `tmu` | `f64 = 300.15` | — | Temperature coefficient for mobility. | default | none |
| `xtm0` | `xtm0` | `f64 = 0.0` | — | First exponent for temp dependence of mobility. | default | none |
| `xtm1` | `xtm1` | `f64 = 0.0` | — | Second exponent for temp dependence of mobility. | default | none |
| `xtm2` | `xtm2` | `f64 = 0.0` | — | Third exponent for temp dependence of mobility. | default | none |
| `ks` | `ks` | `f64 = 0.0` | — | Sidegating coefficient. | default | none |
| `vsg` | `vsg` | `f64 = 0.0` | V | Sidegating voltage. | default | none |
| `tf` | `tf` | `Option<f64>` | s | Characteristic temperature determined by traps. | computed | none |
| `flo` | `flo` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `delfo` | `delfo` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `ag` | `ag` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rtc1` | `rtc1` | `f64 = 0.0` | 1/K | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rtc2` | `rtc2` | `f64 = 0.0` | 1/K^2 | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `zeta` | `zeta` | `f64 = 1.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `nmax` | `nmax` | `f64 = 2e16` | 1/m^2 | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `gamma` | `gamma` | `f64 = 3.0` | V^0.5 | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `epsi` | `epsi` | `Option<f64>` | F/m | No description in ngspice's parameter table; the quantity the load function reads under this name. | computed | none |
| `cas` | `cas` | `f64 = 1.0` | F | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `cbs` | `cbs` | `f64 = 1.0` | F | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |

## `Hfet1(d, g, s)`

ngspice: element `Z`, `.model ... nhfet|phfet level=5` (`hfet1/`). The Cappy HFET with the dual-junction gate: `m1d`, `m2d`, `m1s`, `m2s` are the exponents of the gate-drain and gate-source junctions.

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `polarity` | `nhfet`, `phfet` | `HfetPolarity = HfetPolarity::Nhfet` | — | The type keyword of the model card: `nhfet`, `phfet`. | default (ngspice has no default: the card names one) | none |
| `l` | `l` | `f64 = 1e-06` | m | Length of device. | default | none |
| `w` | `w` | `f64 = 2e-05` | m | Width of device. | default | none |
| `m` | `m` | `Option<f64>` | — | Parallel Multiplier. | option | none |
| `icvds` | `icvds` | `Option<f64>` | V | Initial D-S voltage. | computed | none |
| `icvgs` | `icvgs` | `Option<f64>` | V | Initial G-S voltage. | computed | none |
| `temp` | `temp` | `Option<f64>` | °C | Instance temperature. | option | none |
| `dtemp` | `dtemp` | `f64 = 0.0` | K | Instance temperature difference. | default | none |
| `vt0` | `vt0` | `Option<f64>` | V | Pinch-off voltage. | option | none |
| `lambda` | `lambda` | `f64 = 0.15` | 1/V | Output conductance parameter. | default | none |
| `rd` | `rd` | `f64 = 0.0` | Ω | Drain ohmic resistance. | default | none |
| `rs` | `rs` | `f64 = 0.0` | Ω | Source ohmic resistance. | default | none |
| `rg` | `rg` | `Option<f64>` | Ω | Gate ohmic resistance. | option | none |
| `rdi` | `rdi` | `f64 = 0.0` | Ω | Drain ohmic resistance. | default | none |
| `rsi` | `rsi` | `f64 = 0.0` | Ω | Source ohmic resistance. | default | none |
| `rgs` | `rgs` | `f64 = 90.0` | Ω | Gate-source ohmic resistance. | default | none |
| `rgd` | `rgd` | `f64 = 90.0` | Ω | Gate-drain ohmic resistance. | default | none |
| `ri` | `ri` | `f64 = 0.0` | Ω | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rf` | `rf` | `f64 = 0.0` | Ω | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `eta` | `eta` | `Option<f64>` | — | Subthreshold ideality factor. | option | none |
| `m_knee` | `m` | `Option<f64>` | — | Knee shape parameter. | option | none |
| `mc` | `mc` | `f64 = 3.0` | — | Knee shape parameter. | default | none |
| `gamma` | `gamma` | `f64 = 3.0` | V^0.5 | Knee shape parameter. | default | none |
| `sigma0` | `sigma0` | `f64 = 0.057` | — | Threshold voltage coefficient. | default | none |
| `vsigmat` | `vsigmat` | `f64 = 0.3` | V | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `vsigma` | `vsigma` | `f64 = 0.1` | V | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `mu` | `mu` | `Option<f64>` | cm^2/(V s) | Mobility. | option | none |
| `di` | `di` | `f64 = 4e-08` | m | Depth of device. | default | none |
| `delta` | `delta` | `f64 = 3.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `vs` | `vs` | `Option<f64>` | m/s | Saturation velocity. | option | none |
| `nmax` | `nmax` | `f64 = 2e16` | 1/m^2 | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `deltad` | `deltad` | `f64 = 4.5e-09` | m | Thickness correction. | default | none |
| `js1d` | `js1d` | `f64 = 1.0` | A/m^2 | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `js2d` | `js2d` | `f64 = 1150000.0` | A/m^2 | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `js1s` | `js1s` | `f64 = 1.0` | A/m^2 | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `js2s` | `js2s` | `f64 = 1150000.0` | A/m^2 | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `m1d` | `m1d` | `f64 = 1.32` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `m2d` | `m2d` | `f64 = 6.9` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `m1s` | `m1s` | `f64 = 1.32` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `m2s` | `m2s` | `f64 = 6.9` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `epsi` | `epsi` | `Option<f64>` | F/m | No description in ngspice's parameter table; the quantity the load function reads under this name. | computed | none |
| `p` | `p` | `f64 = 1.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `cm3` | `cm3` | `f64 = 0.17` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `a1` | `a1` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `a2` | `a2` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `mv1` | `mv1` | `f64 = 3.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `kappa` | `kappa` | `Option<f64>` | 1/V | No description in ngspice's parameter table; the quantity the load function reads under this name. | option | none |
| `delf` | `delf` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `fgds` | `fgds` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `tf` | `tf` | `Option<f64>` | s | No description in ngspice's parameter table; the quantity the load function reads under this name. | computed | none |
| `cds` | `cds` | `f64 = 0.0` | F | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `phib` | `phib` | `Option<f64>` | J | No description in ngspice's parameter table; the quantity the load function reads under this name. | computed | none |
| `talpha` | `talpha` | `f64 = 1200.0` | K | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `mt1` | `mt1` | `f64 = 3.5` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `mt2` | `mt2` | `f64 = 9.9` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `ck1` | `ck1` | `f64 = 1.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `ck2` | `ck2` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `cm1` | `cm1` | `f64 = 3.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `cm2` | `cm2` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `astar` | `astar` | `f64 = 40000.0` | A/(m^2 K^2) | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `eta1` | `eta1` | `f64 = 2.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `d1` | `d1` | `f64 = 3e-08` | m | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `vt1` | `vt1` | `Option<f64>` | V | No description in ngspice's parameter table; the quantity the load function reads under this name. | option | none |
| `eta2` | `eta2` | `Option<f64>` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | option | none |
| `d2` | `d2` | `Option<f64>` | m | No description in ngspice's parameter table; the quantity the load function reads under this name. | option | none |
| `vt2` | `vt2` | `Option<f64>` | V | No description in ngspice's parameter table; the quantity the load function reads under this name. | option | none |
| `ggr` | `ggr` | `f64 = 40.0` | S | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `del` | `del` | `f64 = 0.04` | m | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `gatemod` | `gatemod` | `i32`, required | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | unresolved: required | none |
| `klambda` | `klambda` | `Option<f64>` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | option | none |
| `kmu` | `kmu` | `Option<f64>` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | option | none |
| `kvto` | `kvto` | `Option<f64>` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | option | none |

## `Hfet2(d, g, s)`

ngspice: element `Z`, `.model ... nhfet|phfet level=6` (`hfet2/`). The HFET with a charge-control channel of its own; its parameter table is not `Hfet1`'s.

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `polarity` | `nhfet`, `phfet` | `HfetPolarity = HfetPolarity::Nhfet` | — | The type keyword of the model card: `nhfet`, `phfet`. | default (ngspice has no default: the card names one) | none |
| `l` | `l` | `Option<f64>` | m | Length of device. | option | none |
| `w` | `w` | `Option<f64>` | m | Width of device. | option | none |
| `m` | `m` | `Option<f64>` | — | Parallel Multiplier. | option | none |
| `icvds` | `icvds` | `Option<f64>` | V | Initial D-S voltage. | computed | none |
| `icvgs` | `icvgs` | `Option<f64>` | V | Initial G-S voltage. | computed | none |
| `temp` | `temp` | `Option<f64>` | °C | Instance temperature. | option | none |
| `dtemp` | `dtemp` | `f64 = 0.0` | K | Instance temperature difference. | default | none |
| `cf` | `cf` | `Option<f64>` | F | No description in ngspice's parameter table; the quantity the load function reads under this name. | option | none |
| `d1` | `d1` | `Option<f64>` | m | No description in ngspice's parameter table; the quantity the load function reads under this name. | option | none |
| `d2` | `d2` | `Option<f64>` | m | No description in ngspice's parameter table; the quantity the load function reads under this name. | option | none |
| `del` | `del` | `Option<f64>` | m | No description in ngspice's parameter table; the quantity the load function reads under this name. | option | none |
| `delta` | `delta` | `Option<f64>` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | option | none |
| `deltad` | `deltad` | `Option<f64>` | m | Thickness correction. | option | none |
| `di` | `di` | `Option<f64>` | m | Depth of device. | option | none |
| `epsi` | `epsi` | `Option<f64>` | F/m | No description in ngspice's parameter table; the quantity the load function reads under this name. | option | none |
| `eta` | `eta` | `Option<f64>` | — | Subthreshold ideality factor. | option | none |
| `eta1` | `eta1` | `Option<f64>` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | option | none |
| `eta2` | `eta2` | `Option<f64>` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | option | none |
| `gamma` | `gamma` | `Option<f64>` | V^0.5 | Knee shape parameter. | option | none |
| `ggr` | `ggr` | `Option<f64>` | S | No description in ngspice's parameter table; the quantity the load function reads under this name. | option | none |
| `js` | `js` | `Option<f64>` | A/m^2 | No description in ngspice's parameter table; the quantity the load function reads under this name. | option | none |
| `klambda` | `klambda` | `Option<f64>` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | option | none |
| `kmu` | `kmu` | `Option<f64>` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | option | none |
| `knmax` | `knmax` | `Option<f64>` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | option | none |
| `kvto` | `kvto` | `Option<f64>` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | option | none |
| `lambda` | `lambda` | `Option<f64>` | 1/V | Output conductance parameter. | option | none |
| `m_knee` | `m` | `Option<f64>` | — | Knee shape parameter. | option | none |
| `mc` | `mc` | `Option<f64>` | — | Knee shape parameter. | option | none |
| `mu` | `mu` | `Option<f64>` | cm^2/(V s) | Mobility. | option | none |
| `n` | `n` | `Option<f64>` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | option | none |
| `nmax` | `nmax` | `Option<f64>` | 1/m^2 | No description in ngspice's parameter table; the quantity the load function reads under this name. | option | none |
| `p` | `p` | `Option<f64>` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | option | none |
| `rd` | `rd` | `Option<f64>` | Ω | Drain ohmic resistance. | option | none |
| `rdi` | `rdi` | `Option<f64>` | Ω | Drain ohmic resistance. | option | none |
| `rs` | `rs` | `Option<f64>` | Ω | Source ohmic resistance. | option | none |
| `rsi` | `rsi` | `Option<f64>` | Ω | Source ohmic resistance. | option | none |
| `sigma0` | `sigma0` | `Option<f64>` | — | DIBL parameter. | option | none |
| `vs` | `vs` | `Option<f64>` | m/s | Saturation velocity. | option | none |
| `vsigma` | `vsigma` | `Option<f64>` | V | No description in ngspice's parameter table; the quantity the load function reads under this name. | option | none |
| `vsigmat` | `vsigmat` | `Option<f64>` | V | No description in ngspice's parameter table; the quantity the load function reads under this name. | option | none |
| `vt0` | `vt0` | `Option<f64>` | V | Pinch-off voltage. | option | none |
| `vt1` | `vt1` | `Option<f64>` | V | No description in ngspice's parameter table; the quantity the load function reads under this name. | option | none |
| `vt2` | `vt2` | `Option<f64>` | V | No description in ngspice's parameter table; the quantity the load function reads under this name. | option | none |

## Ngspice parameters with no param

| ngspice | Device | Row of design section 3.9 |
| --- | --- | --- |
| `ic` (the vector of initial conditions) | mes | `ic-vector`: the scalar params `icvds`, `icvgs`, ... |
| `nmf`, `pmf` | mes | `type-keyword`: the param `polarity` |
| `sens_*` | mes | `sens` |
| `pmf`, `nmf` | mesa | `type-keyword`: the param `polarity` |
| `sens_*` | mesa | `sens` |
| `nhfet`, `phfet` | hfet1 | `type-keyword`: the param `polarity` |
| `sens_*` | hfet1 | `sens` |
| `nhfet`, `phfet` | hfet2 | `type-keyword`: the param `polarity` |
| `sens_*` | hfet2 | `sens` |

## Decisions taken

1. **A real whose default is a constant and whose given-ness the setup does not read is `f64 = default`** (design 3.4 rule 1). **A real whose "given" flag the setup reads, whose default ngspice computes, or that has no default is `Option<f64>`** (rules 2 to 4): ngspice's `xti` of the JFET, for instance, adds a `pow` term only when it is given, so its default of 3 is not a default; the model task narrows an `Option` to `f64` where the read changes no value, and writes that in its notes.
2. **Selectors and counts are `i32`**, with the range the model accepts written by the model task as a `where` (design 3.3); flags are `bool`.
3. **`polarity`** is the enum of ngspice's type keywords, default the first (the n-type); ngspice has no default, the model card always names one (spec 22.13 rule 9).
4. **`tnom`** is `f64 = 27.0` degrees Celsius, ngspice's built-in nominal temperature (design 3.4 rule 6); `temp` and `dtemp` are as in the passive page (design 3.7 rule 1); `m` is `Option<f64>`, left out `multiplicity()`, else 1 (rule 4).
5. **`ic` and its vectors** are the scalar params `icvds`, `icvgs`, ... of the table: given, the branch is held at the value in the operating point of a transient (section 16 H7).
6. **The `where` column is `none` where ngspice's setup and temperature functions return no error for the parameter**; the model task adds the `where`s of the errors it finds when it reads the setup (design 3.5 rule 1) and lists them in its notes.
7. **Units** come from ngspice's manual and the load function: where ngspice's parameter table gives no description, the row says so and the unit is the one the quantity has in the equation that reads it.
8. **`area` is an instance param** as in the JFET; ngspice's alias `m` of `area` for the MESFET is not a param (design 3.2 rule 1).
9. **`Mesa` carries `level` as the enum `MesaLevel`** (levels 2, 3, 4 share one table, design 3.1 rule 2); the params of level-specific equations are `Option` or defaulted as the map says and the model task lists, per level, which it reads.
10. **`m` of `Mesa`, `Hfet1`, `Hfet2` is the model's knee exponent and is `m_knee`**; the instance `m` is the multiplier (design 3.2 rule 2).
11. **`Hfet1` and `Hfet2` are modules of their own**: ngspice's levels 5 and 6 have different tables. `Hfet1`'s `gatemod` is an `i32` selector.

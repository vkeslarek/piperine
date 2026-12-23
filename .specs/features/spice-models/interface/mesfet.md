# Interface page: mesfet (`std::spice::mesfet`)

The page of the family `mesfet`: one section per module, one row per param. Written by T55 from design 3, `interface-review.md`, `models/mesfet.md` and `models/parameters.tsv`, and the ngspice-47 setup, temperature and parameter files of each device, by `tools/interface.py` (the rules it applies are the list under "Decisions taken"). Columns as in `passive.md`: *Param* is the MSL name, *ngspice* the ngspice name, *Unit* is `—` for a pure number.

## `Mesfet(d, g, s)`

ngspice: element `Z`, `.model ... nmf|pmf level=1` (`mes/`). The Statz GaAs MESFET: the saturation voltage parameter `alpha`, the doping tail `b`, the gate junction as a diode; `rd` and `rs` above zero give the internal nodes.

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `polarity` | `nmf`, `pmf` | `MesfetPolarity = MesfetPolarity::Nmf` | — | The type keyword of the model card: `nmf`, `pmf`. | default (ngspice has no default: the card names one) | none |
| `off` | `off` | `bool = false` | — | Device initially off: the gate voltages start at 0 V in place of -1 V (`mesparam.c` 40-41, `mesload.c` 120-124). | flag | none |
| `area` | `area` | `f64 = 1.0` | — | Area factor. | default | none |
| `m` | `m` | `Option<f64>` | — | Parallel multiplier: an instance param of its own (`MES_M`, `mesparam.c` 28-30; `mesacl.c` 36 reads it), not an alias of `area`. | option | none |
| `icvds` | `icvds` | `Option<f64>` | V | Initial D-S voltage. | computed | none |
| `icvgs` | `icvgs` | `Option<f64>` | V | Initial G-S voltage. | computed | none |
| `vt0` | `vt0` | `f64 = -2.0` | V | Pinch-off voltage. | default | none |
| `alpha` | `alpha` | `f64 = 2.0` | 1/V | Saturation voltage parameter. | default | none |
| `beta` | `beta` | `f64 = 0.0025` | A/V^2 | Transconductance parameter. | default | none |
| `lambda` | `lambda` | `f64 = 0.0` | 1/V | Channel length modulation parm. | default | none |
| `b` | `b` | `f64 = 0.3` | 1/V | Doping tail extending parameter: `1 + b vgst` divides the current (`mesload.c` 270). | default | none |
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

ngspice: element `Z`, `.model ... nmf|pmf level=2|3|4` (`mesa/`). The Ytterdal MESA model: one table for the three levels, so `level` is the enum param `MesaLevel` (design 3.1 rule 2); its nodes: the primes of drain, source and gate and the two gate-junction nodes. Its ports are `d`, `g`, `s` (design 3.2 rule 5); the model's `d` (the depth) would clash with the port `d` (spec §8.2.11), so its param is `d_active` (design 3.2 rule 2; *PARA REVISÃO*).

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `polarity` | `pmf`, `nmf` | `MesfetPolarity = MesfetPolarity::Nmf` | — | The type keyword of the model card: `pmf`, `nmf`. | default (ngspice has no default: the card names one) | none |
| `level` | `level` | `MesaLevel = MesaLevel::Level2` | — | The MESA level: 2, 3 or 4, one table for the three. | default (ngspice: 2) | none |
| `off` | `off` | `bool = false` | — | Device initially off: the gate voltages start at 0 V in place of -1 V (`mesaparam.c` 44, `mesaload.c` 136-146). | flag | none |
| `l` | `l` | `f64 = 1e-06` | m | Length of device. | default | none |
| `w` | `w` | `f64 = 2e-05` | m | Width of device. | default | none |
| `m` | `m` | `Option<f64>` | — | Parallel Multiplier. | option | none |
| `icvds` | `icvds` | `Option<f64>` | V | Initial D-S voltage. | computed | none |
| `icvgs` | `icvgs` | `Option<f64>` | V | Initial G-S voltage. | computed | none |
| `td` | `td` | `Option<f64>` | °C | Instance drain temperature. | computed (left out, the run's temperature plus `dtemp`, `mesasetup.c` 246; a given value is read in °C, `mesaparam.c` 64 adds 273.15) | none |
| `ts` | `ts` | `Option<f64>` | °C | Instance source temperature. | computed (left out, the run's temperature plus `dtemp`, `mesasetup.c` 249; a given value is read in °C, `mesaparam.c` 68 adds 273.15) | none |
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
| `rdi` | `rdi` | `f64 = 0.0` | Ω | Intrinsic drain resistance of the channel: ngspice's table calls it the source's (`mesa.c` 60), but `mesatemp.c` 111 scales it with the drain temperature `td` and `mesaload.c` 478 reads it as `RD`. | default | none |
| `rsi` | `rsi` | `f64 = 0.0` | Ω | Intrinsic source resistance of the channel: ngspice's table calls it the drain's (`mesa.c` 61), but `mesatemp.c` 117 scales it with the source temperature `ts` and `mesaload.c` 477 reads it as `RS`. | default | none |
| `phib` | `phib` | `f64 = 0.5` | eV | Effective Schottky barrier height at room temperature; a given value is read in electron volts (`mesamparam.c` 65 multiplies it by the charge). | default (set by `mesasetup.c`: `0.5*CHARGE`) | none |
| `phib1` | `phib1` | `f64 = 0.0` | eV/K | No description in ngspice's parameter table: the fall of the barrier per kelvin above the nominal temperature (`mesatemp.c` 60), read in electron volts (`mesamparam.c` 69). | default | none |
| `astar` | `astar` | `f64 = 40000.0` | A/(m^2 K^2) | Effective Richardson constant. | default | none |
| `ggr` | `ggr` | `f64 = 40.0` | S/m^2 | Reverse diode conductance per gate area: `ggr l w exp(xchi (ts - tnom))` (`mesatemp.c` 96). | default | none |
| `del` | `del` | `f64 = 0.04` | — | No description in ngspice's parameter table: the decay of the reverse diode conductance, `exp(-vgs del / vt)` with `vt` the thermal voltage, a pure number (`mesaload.c` 293). | default | none |
| `xchi` | `xchi` | `f64 = 0.033` | 1/K | No description in ngspice's parameter table: the temperature coefficient of the reverse diode conductance, `exp(xchi (ts - tnom))` (`mesatemp.c` 96). | default | none |
| `n` | `n` | `f64 = 1.0` | — | Emission coefficient. | default | none |
| `eta` | `eta` | `f64 = 1.73` | — | Subthreshold ideality factor. | default | none |
| `m_knee` | `m` | `f64 = 2.5` | — | Knee shape parameter. | default (set by `mesasetup.c`) | none |
| `mc` | `mc` | `f64 = 3.0` | — | Knee shape parameter. | default | none |
| `alpha` | `alpha` | `f64 = 0.0` | 1/V | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `sigma0` | `sigma0` | `f64 = 0.081` | — | Threshold voltage coefficient. | default | none |
| `vsigmat` | `vsigmat` | `f64 = 1.01` | V | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `vsigma` | `vsigma` | `f64 = 0.1` | V | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `mu` | `mu` | `f64 = 0.23` | m^2/(V s) | Mobility. | default | none |
| `theta` | `theta` | `f64 = 0.0` | m^2/(V^2 s) | No description in ngspice's parameter table: the slope of the mobility of level 2 with the gate overdrive, `mu + theta vgt` (`mesaload.c` 578). | default | none |
| `mu1` | `mu1` | `f64 = 0.0` | m^2/(V s) | Second mobility parameter: summed with `mu` in the same unit (`mesatemp.c` 53). | default | none |
| `mu2` | `mu2` | `f64 = 0.0` | m^2/(V s) | Third mobility parameter: summed with `mu` in the same unit (`mesatemp.c` 53). | default | none |
| `d_active` | `d` | `f64 = 1.2e-07` | m | Depth of device. | default | none |
| `nd` | `nd` | `f64 = 2e23` | 1/m^3 | Doping density. | default | none |
| `du` | `du` | `f64 = 3.5e-08` | m | Depth of device. | default | none |
| `ndu` | `ndu` | `f64 = 1e22` | 1/m^3 | Doping density. | default | none |
| `th` | `th` | `f64 = 1e-08` | m | Thickness of delta doped layer. | default | none |
| `ndelta` | `ndelta` | `f64 = 6e24` | 1/m^2 | Delta doped layer doping density. | default | none |
| `delta` | `delta` | `f64 = 5.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `tc` | `tc` | `f64 = 0.0` | 1/V | Transconductance compression factor: `1 + tc vgte` (`mesaload.c` 603). | default | none |
| `tvto` | `tvto` | `f64 = 0.0` | V/K | Temperature coefficient for vto. | default | none |
| `tlambda` | `tlambda` | `Option<f64>` | °C | Temperature for lambda: `lambda (1 - ts / tlambda)` (`mesatemp.c` 72); a given value is read in °C (`mesamparam.c` 184 adds 273.15). | computed (`mesasetup.c` 150: `DBL_MAX`, no change) | none |
| `teta0` | `teta0` | `Option<f64>` | °C | Temperature for eta: `eta (1 + ts / teta0)` (`mesatemp.c` 70); a given value is read in °C (`mesamparam.c` 188 adds 273.15). | computed (`mesasetup.c` 153: `DBL_MAX`, no change) | none |
| `teta1` | `teta1` | `f64 = -273.15` | °C | Second temperature for eta: `+ teta1 / ts` (`mesatemp.c` 70-71); a given value is read in °C (`mesamparam.c` 192 adds 273.15), so ngspice's default 0 K (`mesasetup.c` 156) is -273.15 °C. | default | none |
| `tmu` | `tmu` | `f64 = 27.0` | °C | Reference temperature of the mobility: `mu (ts / tmu)^xtm0` (`mesatemp.c` 45-53); a given value is read in °C (`mesamparam.c` 196 adds 273.15), so ngspice's default 300.15 K (`mesasetup.c` 159) is 27 °C. | default | none |
| `xtm0` | `xtm0` | `f64 = 0.0` | — | First exponent for temp dependence of mobility. | default | none |
| `xtm1` | `xtm1` | `f64 = 0.0` | — | Second exponent for temp dependence of mobility. | default | none |
| `xtm2` | `xtm2` | `f64 = 0.0` | — | Third exponent for temp dependence of mobility. | default | none |
| `ks` | `ks` | `f64 = 0.0` | — | Sidegating coefficient. | default | none |
| `vsg` | `vsg` | `f64 = 0.0` | V | Sidegating voltage. | default | none |
| `tf` | `tf` | `Option<f64>` | °C | Characteristic temperature determined by traps: `flo` and `delfo` scale by `exp(ts / tf)` (`mesatemp.c` 107-109); a given value is read in °C (`mesamparam.c` 224 adds 273.15). | computed (`mesasetup.c`: `ckt->CKTtemp`) | none |
| `flo` | `flo` | `f64 = 0.0` | Hz | No description in ngspice's parameter table: the frequency of the move from `lambda` to `lambdahf`, `flo exp(ts / tf)` (`mesatemp.c` 108). | default | none |
| `delfo` | `delfo` | `f64 = 0.0` | Hz | No description in ngspice's parameter table: the width of the move from `lambda` to `lambdahf`, `delfo exp(ts / tf)` (`mesatemp.c` 109). | default | none |
| `ag` | `ag` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rtc1` | `rtc1` | `f64 = 0.0` | 1/K | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rtc2` | `rtc2` | `f64 = 0.0` | 1/K^2 | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `zeta` | `zeta` | `f64 = 1.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `nmax` | `nmax` | `f64 = 2e16` | 1/m^2 | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `gamma` | `gamma` | `f64 = 3.0` | — | No description in ngspice's parameter table: the exponent of the saturation of the sheet density and of the current of level 4, `pow(ns / nmax, gamma)` (`mesaload.c` 933, 942). | default | none |
| `epsi` | `epsi` | `f64 = 12.244 * 8.85418e-12` | F/m | No description in ngspice's parameter table; the quantity the load function reads under this name. | default (set by `mesasetup.c`) | none |
| `cas` | `cas` | `f64 = 1.0` | — | No description in ngspice's parameter table: the pure-number scale of the channel-side series capacitance of level 4, `1 / cas · d / epsi` (`mesaload.c` 950). | default | none |
| `cbs` | `cbs` | `f64 = 1.0` | — | No description in ngspice's parameter table: the pure-number scale of the barrier-side series capacitance of level 4 (`mesaload.c` 951). | default | none |
| `tnom` | `.options tnom` | `f64 = 27.0` | °C | Nominal temperature: ngspice has no model param and reads the circuit's `tnom` (`mesatemp.c` 60-61, 97, 111-149). | default (the option's built-in value, design 3.4 rule 6) | none |

## `Hfet1(d, g, s)`

ngspice: element `Z`, `.model ... nhfet|phfet level=5` (`hfet1/`). The Cappy HFET with the dual-junction gate: `m1d`, `m2d`, `m1s`, `m2s` are the exponents of the gate-drain and gate-source junctions.

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `polarity` | `nhfet`, `phfet` | `HfetPolarity = HfetPolarity::Nhfet` | — | The type keyword of the model card: `nhfet`, `phfet`. | default (ngspice has no default: the card names one) | none |
| `off` | `off` | `bool = false` | — | Device initially off: the gate voltages start at 0 V in place of -1 V (`hfetparam.c` 43, `hfetload.c` 115-121; `hfet.c` 14 lists it ask-only, but the instance parser does not check that flag). | flag | none |
| `l` | `l` | `f64 = 1e-06` | m | Length of device. | default | none |
| `w` | `w` | `f64 = 2e-05` | m | Width of device. | default | none |
| `m` | `m` | `Option<f64>` | — | Parallel Multiplier. | option | none |
| `icvds` | `icvds` | `Option<f64>` | V | Initial D-S voltage. | computed | none |
| `icvgs` | `icvgs` | `Option<f64>` | V | Initial G-S voltage. | computed | none |
| `temp` | `temp` | `Option<f64>` | °C | Instance temperature. | option | none |
| `dtemp` | `dtemp` | `f64 = 0.0` | K | Instance temperature difference. | default | none |
| `vt0` | `vt0` | `Option<f64>` | V | Pinch-off voltage. | computed (`hfetsetup.c`: `0.15 for Nhfet, -0.15 for Phfet`) | none |
| `lambda` | `lambda` | `f64 = 0.15` | 1/V | Output conductance parameter. | default | none |
| `rd` | `rd` | `f64 = 0.0` | Ω | Drain ohmic resistance. | default | none |
| `rs` | `rs` | `f64 = 0.0` | Ω | Source ohmic resistance. | default | none |
| `rg` | `rg` | `f64 = 0.0` | Ω | Gate ohmic resistance. | default (the setup does not set it: ngspice zero-allocates the model and reads `rg != 0`, `hfettemp.c` 36, `hfetsetup.c` 295; a card without it is 0) | none |
| `rdi` | `rdi` | `f64 = 0.0` | Ω | Drain ohmic resistance. | default | none |
| `rsi` | `rsi` | `f64 = 0.0` | Ω | Source ohmic resistance. | default | none |
| `rgs` | `rgs` | `f64 = 90.0` | Ω | Gate-source ohmic resistance. | default | none |
| `rgd` | `rgd` | `f64 = 90.0` | Ω | Gate-drain ohmic resistance. | default | none |
| `ri` | `ri` | `f64 = 0.0` | Ω | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `rf` | `rf` | `f64 = 0.0` | Ω | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `eta` | `eta` | `Option<f64>` | — | Subthreshold ideality factor. | computed (`hfetsetup.c`: `1.28 for Nhfet, 1.4 for Phfet`) | none |
| `m_knee` | `m` | `f64 = 3.0` | — | Knee shape parameter. | default (set by `hfetsetup.c`) | none |
| `mc` | `mc` | `f64 = 3.0` | — | Knee shape parameter. | default | none |
| `gamma` | `gamma` | `f64 = 3.0` | — | Knee shape parameter: the exponent `pow(ns / nmax, gamma)` (`hfetload.c` 616, 625). | default | none |
| `sigma0` | `sigma0` | `f64 = 0.057` | — | Threshold voltage coefficient. | default | none |
| `vsigmat` | `vsigmat` | `f64 = 0.3` | V | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `vsigma` | `vsigma` | `f64 = 0.1` | V | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `mu` | `mu` | `Option<f64>` | m^2/(V s) | Mobility. | computed (`hfetsetup.c`: `0.4 for Nhfet, 0.03 for Phfet`) | none |
| `di` | `di` | `f64 = 4e-08` | m | Depth of device. | default | none |
| `delta` | `delta` | `f64 = 3.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `vs` | `vs` | `Option<f64>` | m/s | Saturation velocity. | computed (`hfetsetup.c`: `1.5e5 for Nhfet, 0.8e5 for Phfet`) | none |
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
| `epsi` | `epsi` | `f64 = 12.244 * 8.85418e-12` | F/m | No description in ngspice's parameter table; the quantity the load function reads under this name. | default (set by `hfetsetup.c`) | none |
| `p` | `p` | `f64 = 1.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `cm3` | `cm3` | `f64 = 0.17` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `a1` | `a1` | `f64 = 0.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `a2` | `a2` | `f64 = 0.0` | 1/V^2 | No description in ngspice's parameter table: the drain-voltage factor of the correction current, `1 + a2 vgte vdse` (`hfetload.c` 762). | default | none |
| `mv1` | `mv1` | `f64 = 3.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `kappa` | `kappa` | `f64 = 0.0` | — | No description in ngspice's parameter table: the relative rise of the output conductance at high frequency, `gds (1 + kappa/2 (1 + tanh((f - fgds) / delf)))`, read in the small-signal sweep only when given and `delf` is not 0 (`hfetacl.c` 44-46). | default (set by `hfetsetup.c`) | none |
| `delf` | `delf` | `f64 = 0.0` | Hz | No description in ngspice's parameter table: the width of the frequency transition of `gds`, scaled by `exp(T / tf)` (`hfettemp.c` 91, `hfetacl.c` 46). | default | none |
| `fgds` | `fgds` | `f64 = 0.0` | Hz | No description in ngspice's parameter table: the frequency of the transition of `gds`, scaled by `exp(T / tf)` (`hfettemp.c` 90, `hfetacl.c` 46). | default | none |
| `tf` | `tf` | `Option<f64>` | °C | No description in ngspice's parameter table: the temperature scale of `delf` and `fgds`, `exp(T / tf)` (`hfettemp.c` 89); a temperature, not a time; a given value is read in °C (`hfetmpar.c` 182 adds 273.15). | computed (`hfetsetup.c` 165: the run's temperature) | none |
| `cds` | `cds` | `f64 = 0.0` | F | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `phib` | `phib` | `f64 = 0.5` | eV | No description in ngspice's parameter table: the height of the gate barrier, read in electron volts (`hfetmpar.c` 190 multiplies it by the charge). | default (set by `hfetsetup.c`: `0.5*CHARGE`) | none |
| `talpha` | `talpha` | `f64 = 1200.0` | K/V^2 | No description in ngspice's parameter table: the heating of the electrons by the drain voltage, `T + talpha vdse^2 / d` (`hfetload.c` 704). | default | none |
| `mt1` | `mt1` | `f64 = 3.5` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `mt2` | `mt2` | `f64 = 9.9` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `ck1` | `ck1` | `f64 = 1.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `ck2` | `ck2` | `f64 = 0.0` | V | No description in ngspice's parameter table: the offset of the knee of the electron temperature, `ck1 vsate + ck2` (`hfetload.c` 697). | default | none |
| `cm1` | `cm1` | `f64 = 3.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `cm2` | `cm2` | `f64 = 0.0` | V | No description in ngspice's parameter table: the offset of the knee of the thermionic gate-drain current, `cm1 vsate + cm2` (`hfetload.c` 698). | default | none |
| `astar` | `astar` | `f64 = 40000.0` | A/(m^2 K^2) | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `eta1` | `eta1` | `f64 = 2.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `d1` | `d1` | `f64 = 3e-08` | m | No description in ngspice's parameter table; the quantity the load function reads under this name. | default | none |
| `vt1` | `vt1` | `Option<f64>` | V | No description in ngspice's parameter table; the quantity the load function reads under this name. | option | none |
| `eta2` | `eta2` | `Option<f64>` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | option (`hfettemp.c` 76 and `hfetload.c` 601 read its given-ness: given together with `d2`, the second layer is in the channel; left out, 2, `hfetsetup.c` 207) | none |
| `d2` | `d2` | `Option<f64>` | m | No description in ngspice's parameter table; the quantity the load function reads under this name. | option (`hfetload.c` 601 reads its given-ness with `eta2`; left out, 0.2 µm, `hfetsetup.c` 210) | none |
| `vt2` | `vt2` | `Option<f64>` | V | No description in ngspice's parameter table; the quantity the load function reads under this name. | computed (left out, `vt0`, `hfettemp.c` 54-55) | none |
| `ggr` | `ggr` | `f64 = 40.0` | S/m^2 | No description in ngspice's parameter table: the recombination conductance of the gate junctions per gate area, `ggr l w / 2` (`hfettemp.c` 88). | default | none |
| `del` | `del` | `f64 = 0.04` | — | No description in ngspice's parameter table: the voltage factor of the recombination current, `exp(-vgs del / vt)` with `vt` the thermal voltage, a pure number (`hfetload.c` 283). | default | none |
| `gatemod` | `gatemod` | `i32 = 0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default (the setup does not set it: ngspice zero-allocates the model, `hfetload.c` 275 reads `gatemod == 0`; there is no error for a card without it) | none |
| `klambda` | `klambda` | `f64 = 0.0` | 1/(V K) | No description in ngspice's parameter table; the quantity the load function reads under this name. | default (set by `hfetsetup.c`) | none |
| `kmu` | `kmu` | `f64 = 0.0` | m^2/(V s K) | No description in ngspice's parameter table; the quantity the load function reads under this name. | default (set by `hfetsetup.c`) | none |
| `kvto` | `kvto` | `f64 = 0.0` | V/K | No description in ngspice's parameter table; the quantity the load function reads under this name. | default (set by `hfetsetup.c`) | none |
| `tnom` | `.options tnom` | `f64 = 27.0` | °C | Nominal temperature: ngspice has no model param and reads the circuit's `tnom` (`hfettemp.c` 71-73). | default (the option's built-in value, design 3.4 rule 6) | none |

## `Hfet2(d, g, s)`

ngspice: element `Z`, `.model ... nhfet|phfet level=6` (`hfet2/`). The HFET with a charge-control channel of its own; its parameter table is not `Hfet1`'s.

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `polarity` | `nhfet`, `phfet` | `HfetPolarity = HfetPolarity::Nhfet` | — | The type keyword of the model card: `nhfet`, `phfet`. | default (ngspice has no default: the card names one) | none |
| `off` | `off` | `bool = false` | — | Device initially off: the gate voltages start at 0 V in place of -1 V (`hfet2param.c` 33-34; `hfet2.c` 14 lists it ask-only, but the instance parser does not check that flag). | flag | none |
| `l` | `l` | `f64 = 1e-06` | m | Length of device. | default (set by `hfet2setup.c` 132-133) | none |
| `w` | `w` | `f64 = 2e-05` | m | Width of device. | default (set by `hfet2setup.c` 134-135) | none |
| `m` | `m` | `Option<f64>` | — | Parallel Multiplier. | option | none |
| `icvds` | `icvds` | `Option<f64>` | V | Initial D-S voltage. | computed | none |
| `icvgs` | `icvgs` | `Option<f64>` | V | Initial G-S voltage. | computed | none |
| `temp` | `temp` | `Option<f64>` | °C | Instance temperature. | option | none |
| `dtemp` | `dtemp` | `f64 = 0.0` | K | Instance temperature difference. | default | none |
| `cf` | `cf` | `f64 = 0.0` | F | No description in ngspice's parameter table; the quantity the load function reads under this name. | default (set by `hfet2setup.c`) | none |
| `d1` | `d1` | `f64 = 3e-08` | m | No description in ngspice's parameter table; the quantity the load function reads under this name. | default (set by `hfet2setup.c`) | none |
| `d2` | `d2` | `Option<f64>` | m | No description in ngspice's parameter table; the quantity the load function reads under this name. | option (`hfet2load.c` 402 reads its given-ness with `eta2`; left out, 0.2 µm, `hfet2setup.c` 30-31) | none |
| `del` | `del` | `f64 = 0.04` | — | No description in ngspice's parameter table: the voltage factor of the recombination current, `exp(-vgs del / vt)` with `vt` the thermal voltage, a pure number (`hfet2load.c` 193). | default (set by `hfet2setup.c`) | none |
| `delta` | `delta` | `f64 = 3.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default (set by `hfet2setup.c`) | none |
| `deltad` | `deltad` | `f64 = 4.5e-09` | m | Thickness correction. | default (set by `hfet2setup.c`) | none |
| `di` | `di` | `f64 = 4e-08` | m | Depth of device. | default (set by `hfet2setup.c`) | none |
| `epsi` | `epsi` | `f64 = 12.244 * 8.85418e-12` | F/m | No description in ngspice's parameter table; the quantity the load function reads under this name. | default (set by `hfet2setup.c`) | none |
| `eta` | `eta` | `Option<f64>` | — | Subthreshold ideality factor. | computed (`hfet2setup.c`: `1.28 for Nhfet, 1.4 for Phfet`) | none |
| `eta1` | `eta1` | `f64 = 2.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default (set by `hfet2setup.c`) | none |
| `eta2` | `eta2` | `Option<f64>` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | option (`hfet2temp.c` 58 and `hfet2load.c` 402 read its given-ness: given together with `d2`, the second layer is in the channel; left out, 2, `hfet2setup.c` 51) | none |
| `gamma` | `gamma` | `f64 = 3.0` | — | Knee shape parameter: the exponent `pow(ns / nmax, gamma)` (`hfet2load.c` 417, 426). | default (set by `hfet2setup.c`) | none |
| `ggr` | `ggr` | `f64 = 0.0` | S/m^2 | No description in ngspice's parameter table: the recombination conductance of the gate junctions per gate area, `ggr l w / 2` (`hfet2temp.c` 55). | default (set by `hfet2setup.c`) | none |
| `js` | `js` | `f64 = 0.0` | A/m^2 | No description in ngspice's parameter table; the quantity the load function reads under this name. | default (set by `hfet2setup.c`) | none |
| `klambda` | `klambda` | `f64 = 0.0` | 1/(V K) | No description in ngspice's parameter table; the quantity the load function reads under this name. | default (set by `hfet2setup.c`) | none |
| `kmu` | `kmu` | `f64 = 0.0` | m^2/(V s K) | No description in ngspice's parameter table; the quantity the load function reads under this name. | default (set by `hfet2setup.c`) | none |
| `knmax` | `knmax` | `f64 = 0.0` | 1/(m^2 K) | No description in ngspice's parameter table: the temperature coefficient of `nmax`, `nmax - knmax (T - tnom)` (`hfet2temp.c` 52). | default (set by `hfet2setup.c`) | none |
| `kvto` | `kvto` | `f64 = 0.0` | V/K | No description in ngspice's parameter table; the quantity the load function reads under this name. | default (set by `hfet2setup.c`) | none |
| `lambda` | `lambda` | `f64 = 0.15` | 1/V | Output conductance parameter. | default (set by `hfet2setup.c`) | none |
| `m_knee` | `m` | `f64 = 3.0` | — | Knee shape parameter. | default (set by `hfet2setup.c`) | none |
| `mc` | `mc` | `f64 = 3.0` | — | Knee shape parameter. | default (set by `hfet2setup.c`) | none |
| `mu` | `mu` | `Option<f64>` | m^2/(V s) | Mobility. | computed (`hfet2setup.c`: `0.4 for Nhfet, 0.03 for Phfet`) | none |
| `n` | `n` | `f64 = 5.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default (set by `hfet2setup.c`) | none |
| `nmax` | `nmax` | `f64 = 2e16` | 1/m^2 | No description in ngspice's parameter table; the quantity the load function reads under this name. | default (set by `hfet2setup.c`) | none |
| `p` | `p` | `f64 = 1.0` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | default (set by `hfet2setup.c`) | none |
| `rd` | `rd` | `f64 = 0.0` | Ω | Drain ohmic resistance. | default (set by `hfet2setup.c`) | none |
| `rdi` | `rdi` | `f64 = 0.0` | Ω | Drain ohmic resistance. | default (set by `hfet2setup.c`) | none |
| `rs` | `rs` | `f64 = 0.0` | Ω | Source ohmic resistance. | default (set by `hfet2setup.c`) | none |
| `rsi` | `rsi` | `f64 = 0.0` | Ω | Source ohmic resistance. | default (set by `hfet2setup.c`) | none |
| `sigma0` | `sigma0` | `f64 = 0.057` | — | DIBL parameter. | default (set by `hfet2setup.c`) | none |
| `vs` | `vs` | `Option<f64>` | m/s | Saturation velocity. | computed (`hfet2setup.c`: `1.5e5 for Nhfet, 0.8e5 for Phfet`) | none |
| `vsigma` | `vsigma` | `f64 = 0.1` | V | No description in ngspice's parameter table; the quantity the load function reads under this name. | default (set by `hfet2setup.c`) | none |
| `vsigmat` | `vsigmat` | `f64 = 0.3` | V | No description in ngspice's parameter table; the quantity the load function reads under this name. | default (set by `hfet2setup.c`) | none |
| `vt0` | `vt0` | `Option<f64>` | V | Pinch-off voltage. | computed (`hfet2setup.c`: `0.15 for Nhfet, -0.15 for Phfet`) | none |
| `vt1` | `vt1` | `Option<f64>` | V | No description in ngspice's parameter table; the quantity the load function reads under this name. | computed (left out, `vt0 + q nmax di / epsi`, `hfet2temp.c` 34-35) | none |
| `vt2` | `vt2` | `Option<f64>` | V | No description in ngspice's parameter table; the quantity the load function reads under this name. | computed (left out, `vt0`, `hfet2temp.c` 36-37) | none |
| `tnom` | `.options tnom` | `f64 = 27.0` | °C | Nominal temperature: ngspice has no model param and reads the circuit's `tnom` (`hfet2temp.c` 48). | default (the option's built-in value, design 3.4 rule 6) | none |

## Ngspice parameters with no param

| ngspice | Device | Row of design section 3.9 |
| --- | --- | --- |
| `ic` (the vector of initial conditions) | mes | `ic-vector`: the scalar params `icvds`, `icvgs` |
| `nmf`, `pmf` | mes | `type-keyword`: the param `polarity` |
| `sens_*` | mes | `sens` |
| `pmf`, `nmf` | mesa | `type-keyword`: the param `polarity` |
| `sens_*` | mesa | `sens` |
| `nhfet`, `phfet` | hfet1 | `type-keyword`: the param `polarity` |
| `sens_*` | hfet1 | `sens` |
| `nhfet`, `phfet` | hfet2 | `type-keyword`: the param `polarity` |
| `sens_*` | hfet2 | `sens` |

## Decisions taken

1. **A real whose default is a constant and whose given-ness the setup does not read is `f64 = default`** (design 3.4 rule 1). **A real whose "given" flag the setup reads, whose default ngspice computes, or that has no default is `Option<f64>`** (rules 2 to 4): the `tf` of `Hfet1` is the temperature of the run, so not a constant; the model task narrows an `Option` to `f64` where the read changes no value, and writes that in its notes.
2. **Selectors and counts are `i32`**, with the range the model accepts written by the model task as a `where` (design 3.3); flags are `bool`.
3. **`polarity`** is the enum of ngspice's type keywords, default the first (the n-type); ngspice has no default, the model card always names one (spec 22.13 rule 9).
4. **`tnom`** is `f64 = 27.0` degrees Celsius, ngspice's built-in nominal temperature (design 3.4 rule 6); `temp` and `dtemp` are as in the passive page (design 3.7 rule 1); `m` is `Option<f64>`, left out `multiplicity()`, else 1 (rule 4).
5. **`ic` and its vectors** are the scalar params `icvds`, `icvgs` of the table: given, the branch is held at the value in the operating point of a transient (section 16 H7).
6. **The `where` column is `none` where ngspice's setup and temperature functions return no error for the parameter**; the model task adds the `where`s of the errors it finds when it reads the setup (design 3.5 rule 1) and lists them in its notes.
7. **Units** come from ngspice's manual and the load function: where ngspice's parameter table gives no description, the row says so and the unit is the one the quantity has in the equation that reads it.
8. **`area` is an instance param** as in the JFET; the `m` of the MESFET is not an alias of `area` but the parallel multiplier, a parameter of its own (`MES_M`, `mesparam.c` 28-30), and is the param `m`. `off` is a flag of `Mesfet`, `Mesa`, `Hfet1` and `Hfet2` (`mesparam.c` 40, `mesaparam.c` 44, `hfetparam.c` 43, `hfet2param.c` 33).
9. **`Mesa` carries `level` as the enum `MesaLevel`** (levels 2, 3, 4 share one table, design 3.1 rule 2); the params of level-specific equations are `Option` or defaulted as the map says and the model task lists, per level, which it reads.
10. **`m` of `Mesa`, `Hfet1`, `Hfet2` is the model's knee exponent and is `m_knee`**; the instance `m` is the multiplier (design 3.2 rule 2).
11. **`Hfet1` and `Hfet2` are modules of their own**: ngspice's levels 5 and 6 have different tables. `Hfet1`'s `gatemod` is an `i32` selector, 0 when the card does not give it (ngspice zero-allocates the model and `hfetload.c` 275 tests `gatemod == 0`).
12. **The defaults the setup sets** (`messetup.c`, `mesasetup.c`, `hfetsetup.c`, `hfet2setup.c`) are read from the C files into `models/setup_defaults.tsv` (`tools/interface.py --refresh-defaults`): a constant is the param's default and the param is `f64 = value` (design 3.4 rule 1; the table lists each, e.g. `klambda`, `kmu`, `kvto`, `kappa` 0, `eta1` 2); a param whose given-ness the temperature or load function reads keeps the `Option<f64>` though the setup gives it a constant (`eta2` and `d2` of `Hfet1` and `Hfet2`, `hfetload.c` 601, `hfet2load.c` 402); a default that depends on the polarity (`vt0` 0.15 or -0.15, `eta` 1.28 or 1.4, `mu`, `vs` of `Hfet1` and `Hfet2`) or on the run (`tf` the temperature of the run, `tlambda` and `teta0` the sentinel `DBL_MAX` that `mesatemp.c` replaces, `phib` 0.5 q) keeps the `Option<f64>` and the table's given-ness column states the setup's text.
13. **A temperature a model card gives is in °C wherever ngspice adds 273.15 when it reads it**: `td`, `ts`, `tf`, `tlambda`, `teta0`, `teta1`, `tmu` of `Mesa` (`mesaparam.c` 64, 68; `mesamparam.c` 184-196, 224) and `tf` of `Hfet1` (`hfetmpar.c` 182). A default ngspice writes in kelvin is stated in °C (`tmu` 300.15 K is 27 °C; `teta1` 0 K is -273.15 °C).
14. **`Mesa`'s ports are `d`, `g`, `s`** (design 3.2 rule 5): the model's `d` (the depth of the device) would clash with the port `d` (spec §8.2.11), so the param is `d_active` (a word, like `m_knee` and `ps_sat`; a trailing `_` is only for a keyword), a row of the rename table of design 3.2 rule 2 and spec §22.13 rule 6 (`d` to `d_active`, MESA; *PARA REVISÃO*, pending user review).

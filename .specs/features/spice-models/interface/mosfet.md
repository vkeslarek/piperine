# Interface page: mosfet (`std::spice::mosfet`)

The page of the family `mosfet`: one section per module, one row per param. Written by T67 from design 3, `interface-review.md`, `models/mosfet.md` and `models/parameters.tsv`, and the ngspice-47 setup, temperature and parameter files of each device, by `tools/interface.py` (the rules it applies are the list under "Decisions taken"). Columns as in `passive.md`: *Param* is the MSL name, *ngspice* the ngspice name, *Unit* is `—` for a pure number.

## `Mos1(d, g, s, b)`

ngspice: element `M`, `.model ... nmos|pmos level=1` (`mos1/`). Shichman-Hodges with the Meyer gate capacitances; `rd`, `rs` (or `rsh` with `nrd`, `nrs`) give the internal drain and source nodes.

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `polarity` | `nmos`, `pmos` | `MosfetPolarity = MosfetPolarity::Nmos` | — | The type keyword of the model card: `nmos`, `pmos`. | default (ngspice has no default: the card names one) | none |
| `m` | `m` | `Option<f64>` | — | Multiplier. | option | none |
| `l` | `l` | `Option<f64>` | m | Length. | option | none |
| `w` | `w` | `Option<f64>` | m | Width. | option | none |
| `ad` | `ad` | `Option<f64>` | m^2 | Drain area. | computed | none |
| `as_` | `as` | `Option<f64>` | m^2 | Source area. | computed | none |
| `pd` | `pd` | `f64 = 0.0` | m | Drain perimeter. | default | none |
| `ps` | `ps` | `f64 = 0.0` | m | Source perimeter. | default | none |
| `nrd` | `nrd` | `f64 = 1.0` | — | Drain squares. | default | none |
| `nrs` | `nrs` | `f64 = 1.0` | — | Source squares. | default | none |
| `off` | `off` | `bool = false` | — | Device initially off. | flag | none |
| `icvds` | `icvds` | `Option<f64>` | V | Initial D-S voltage. | option | none |
| `icvgs` | `icvgs` | `Option<f64>` | V | Initial G-S voltage. | option | none |
| `icvbs` | `icvbs` | `Option<f64>` | V | Initial B-S voltage. | option | none |
| `temp` | `temp` | `Option<f64>` | °C | Instance temperature. | option | none |
| `dtemp` | `dtemp` | `f64 = 0.0` | K | Instance temperature difference. | default | none |
| `vto` | `vto` | `Option<f64>` | V | Threshold voltage. | option | none |
| `kp` | `kp` | `Option<f64>` | A/V^2 | Transconductance parameter. | option | none |
| `gamma` | `gamma` | `Option<f64>` | V^0.5 | Bulk threshold parameter. | option | none |
| `phi` | `phi` | `Option<f64>` | V | Surface potential. | option | none |
| `lambda` | `lambda` | `f64 = 0.0` | 1/V | Channel length modulation. | default | none |
| `rd` | `rd` | `Option<f64>` | Ω | Drain ohmic resistance. | option | none |
| `rs` | `rs` | `Option<f64>` | Ω | Source ohmic resistance. | option | none |
| `cbd` | `cbd` | `Option<f64>` | F | B-D junction capacitance. | option | none |
| `cbs` | `cbs` | `Option<f64>` | F | B-S junction capacitance. | option | none |
| `is` | `is` | `f64 = 1e-14` | A | Bulk junction sat. current. | default | none |
| `pb` | `pb` | `f64 = 0.8` | V | Bulk junction potential. | default | none |
| `cgso` | `cgso` | `f64 = 0.0` | F/m | Gate-source overlap cap. | default | none |
| `cgdo` | `cgdo` | `f64 = 0.0` | F/m | Gate-drain overlap cap. | default | none |
| `cgbo` | `cgbo` | `f64 = 0.0` | F/m | Gate-bulk overlap cap. | default | none |
| `rsh` | `rsh` | `Option<f64>` | Ω/□ | Sheet resistance. | option | none |
| `cj` | `cj` | `Option<f64>` | F/m^2 | Bottom junction cap per area. | option | none |
| `mj` | `mj` | `f64 = 0.5` | — | Bottom grading coefficient. | default | none |
| `cjsw` | `cjsw` | `Option<f64>` | F/m | Side junction cap per area. | option | none |
| `mjsw` | `mjsw` | `f64 = 0.5` | — | Side grading coefficient. | default | none |
| `js` | `js` | `f64 = 0.0` | A/m^2 | Bulk jct. sat. current density. | default | none |
| `tox` | `tox` | `Option<f64>` | m | Oxide thickness. | option | none |
| `ld` | `ld` | `f64 = 0.0` | m | Lateral diffusion. | default | none |
| `u0` | `u0` | `f64 = 600.0` | cm^2/(V s) | Surface mobility. | default | none |
| `fc` | `fc` | `f64 = 0.5` | — | Forward bias jct. fit parm. | default | none |
| `nsub` | `nsub` | `Option<f64>` | 1/cm^3 | Substrate doping. | option | none |
| `tpg` | `tpg` | `i32 = 1` | — | Gate type. | default | the values the model accepts (the model task writes the range) |
| `nss` | `nss` | `f64 = 0.0` | 1/cm^2 | Surface state density. | default | none |
| `tnom` | `tnom` | `f64 = 27.0` | °C | Parameter measurement temperature. | computed (ngspice: the run's nominal temperature, design 3.4 rule 6) | none |
| `kf` | `kf` | `f64 = 0.0` | — | Flicker noise coefficient. | default | none |
| `af` | `af` | `f64 = 1.0` | — | Flicker noise exponent. | default | none |
| `nlev` | `nlev` | `i32 = 2` | — | Noise model selection. | default | the values the model accepts (the model task writes the range) |
| `gdsnoi` | `gdsnoi` | `f64 = 1.0` | — | Channel shot noise coefficient. | default | none |

## `Mos2(d, g, s, b)`

ngspice: element `M`, `level=2` (`mos2/`). The Grove-Frohman model with the saturation voltage from the solution of a quartic, the narrow-channel and short-channel corrections, and the Meyer capacitances.

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `polarity` | `nmos`, `pmos` | `MosfetPolarity = MosfetPolarity::Nmos` | — | The type keyword of the model card: `nmos`, `pmos`. | default (ngspice has no default: the card names one) | none |
| `m` | `m` | `Option<f64>` | — | Multiplier. | option | none |
| `l` | `l` | `Option<f64>` | m | Length. | option | none |
| `w` | `w` | `Option<f64>` | m | Width. | option | none |
| `ad` | `ad` | `Option<f64>` | m^2 | Drain area. | computed | none |
| `as_` | `as` | `Option<f64>` | m^2 | Source area. | computed | none |
| `pd` | `pd` | `f64 = 0.0` | m | Drain perimeter. | default | none |
| `ps` | `ps` | `f64 = 0.0` | m | Source perimeter. | default | none |
| `nrd` | `nrd` | `f64 = 1.0` | — | Drain squares. | default | none |
| `nrs` | `nrs` | `f64 = 1.0` | — | Source squares. | default | none |
| `off` | `off` | `bool = false` | — | Device initially off. | flag | none |
| `icvds` | `icvds` | `Option<f64>` | V | Initial D-S voltage. | option | none |
| `icvgs` | `icvgs` | `Option<f64>` | V | Initial G-S voltage. | option | none |
| `icvbs` | `icvbs` | `Option<f64>` | V | Initial B-S voltage. | option | none |
| `temp` | `temp` | `Option<f64>` | °C | Instance operating temperature. | option | none |
| `dtemp` | `dtemp` | `f64 = 0.0` | K | Instance temperature difference. | default | none |
| `vto` | `vto` | `Option<f64>` | V | Threshold voltage. | option | none |
| `kp` | `kp` | `Option<f64>` | A/V^2 | Transconductance parameter. | computed | none |
| `gamma` | `gamma` | `Option<f64>` | V^0.5 | Bulk threshold parameter. | option | none |
| `phi` | `phi` | `Option<f64>` | V | Surface potential. | option | none |
| `lambda` | `lambda` | `f64 = 0.0` | 1/V | Channel length modulation. | default | none |
| `rd` | `rd` | `Option<f64>` | Ω | Drain ohmic resistance. | option | none |
| `rs` | `rs` | `Option<f64>` | Ω | Source ohmic resistance. | option | none |
| `cbd` | `cbd` | `Option<f64>` | F | B-D junction capacitance. | option | none |
| `cbs` | `cbs` | `Option<f64>` | F | B-S junction capacitance. | option | none |
| `is` | `is` | `f64 = 1e-14` | A | Bulk junction sat. current. | default | none |
| `pb` | `pb` | `f64 = 0.8` | V | Bulk junction potential. | default | none |
| `cgso` | `cgso` | `f64 = 0.0` | F/m | Gate-source overlap cap. | default | none |
| `cgdo` | `cgdo` | `f64 = 0.0` | F/m | Gate-drain overlap cap. | default | none |
| `cgbo` | `cgbo` | `f64 = 0.0` | F/m | Gate-bulk overlap cap. | default | none |
| `rsh` | `rsh` | `Option<f64>` | Ω/□ | Sheet resistance. | option | none |
| `cj` | `cj` | `Option<f64>` | F/m^2 | Bottom junction cap per area. | option | none |
| `mj` | `mj` | `f64 = 0.5` | — | Bottom grading coefficient. | default | none |
| `cjsw` | `cjsw` | `Option<f64>` | F/m | Side junction cap per area. | option | none |
| `mjsw` | `mjsw` | `f64 = 0.33` | — | Side grading coefficient. | default | none |
| `js` | `js` | `f64 = 0.0` | A/m^2 | Bulk jct. sat. current density. | default | none |
| `tox` | `tox` | `f64 = 1e-07` | m | Oxide thickness. | default | none |
| `ld` | `ld` | `f64 = 0.0` | m | Lateral diffusion. | default | none |
| `u0` | `u0` | `f64 = 600.0` | cm^2/(V s) | Surface mobility. | default | none |
| `fc` | `fc` | `f64 = 0.5` | — | Forward bias jct. fit parm. | default | none |
| `nsub` | `nsub` | `Option<f64>` | 1/cm^3 | Substrate doping. | option | none |
| `tpg` | `tpg` | `i32 = 1` | — | Gate type. | default | the values the model accepts (the model task writes the range) |
| `nss` | `nss` | `f64 = 0.0` | 1/cm^2 | Surface state density. | default | none |
| `delta` | `delta` | `f64 = 0.0` | — | Width effect on threshold. | default | none |
| `uexp` | `uexp` | `f64 = 0.0` | — | Crit. field exp for mob. deg. | default | none |
| `ucrit` | `ucrit` | `f64 = 10000.0` | V/cm | Crit. field for mob. degradation. | default | none |
| `vmax` | `vmax` | `f64 = 0.0` | m/s | Maximum carrier drift velocity. | default | none |
| `xj` | `xj` | `f64 = 0.0` | m | Junction depth. | default | none |
| `neff` | `neff` | `f64 = 1.0` | — | Total channel charge coeff. | default | none |
| `nfs` | `nfs` | `f64 = 0.0` | 1/(cm^2 V) | Fast surface state density. | default | none |
| `tnom` | `tnom` | `f64 = 27.0` | °C | Parameter measurement temperature. | computed (ngspice: the run's nominal temperature, design 3.4 rule 6) | none |
| `kf` | `kf` | `f64 = 0.0` | — | Flicker noise coefficient. | default | none |
| `af` | `af` | `f64 = 1.0` | — | Flicker noise exponent. | default | none |
| `nlev` | `nlev` | `i32 = 2` | — | Noise model selection. | default | the values the model accepts (the model task writes the range) |
| `gdsnoi` | `gdsnoi` | `f64 = 1.0` | — | Channel shot noise coefficient. | default | none |

## `Mos3(d, g, s, b)`

ngspice: element `M`, `level=3` (`mos3/`). The semi-empirical short-channel model: `eta`, `theta`, `kappa`, `delta` and the Meyer capacitances.

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `polarity` | `nmos`, `pmos` | `MosfetPolarity = MosfetPolarity::Nmos` | — | The type keyword of the model card: `nmos`, `pmos`. | default (ngspice has no default: the card names one) | none |
| `m` | `m` | `Option<f64>` | — | Multiplier. | option | none |
| `l` | `l` | `Option<f64>` | m | Length. | option | none |
| `w` | `w` | `Option<f64>` | m | Width. | option | none |
| `ad` | `ad` | `Option<f64>` | m^2 | Drain area. | computed | none |
| `as_` | `as` | `Option<f64>` | m^2 | Source area. | computed | none |
| `pd` | `pd` | `f64 = 0.0` | m | Drain perimeter. | default | none |
| `ps` | `ps` | `f64 = 0.0` | m | Source perimeter. | default | none |
| `nrd` | `nrd` | `f64 = 1.0` | — | Drain squares. | default | none |
| `nrs` | `nrs` | `f64 = 1.0` | — | Source squares. | default | none |
| `off` | `off` | `bool = false` | — | Device initially off. | flag | none |
| `icvds` | `icvds` | `Option<f64>` | V | Initial D-S voltage. | option | none |
| `icvgs` | `icvgs` | `Option<f64>` | V | Initial G-S voltage. | option | none |
| `icvbs` | `icvbs` | `Option<f64>` | V | Initial B-S voltage. | option | none |
| `temp` | `temp` | `Option<f64>` | °C | Instance operating temperature. | option | none |
| `dtemp` | `dtemp` | `f64 = 0.0` | K | Instance temperature difference. | default | none |
| `vto` | `vto` | `Option<f64>` | V | Threshold voltage. | option | none |
| `kp` | `kp` | `Option<f64>` | A/V^2 | Transconductance parameter. | option | none |
| `gamma` | `gamma` | `Option<f64>` | V^0.5 | Bulk threshold parameter. | option | none |
| `phi` | `phi` | `Option<f64>` | V | Surface potential. | option | none |
| `rd` | `rd` | `Option<f64>` | Ω | Drain ohmic resistance. | option | none |
| `rs` | `rs` | `Option<f64>` | Ω | Source ohmic resistance. | option | none |
| `cbd` | `cbd` | `Option<f64>` | F | B-D junction capacitance. | option | none |
| `cbs` | `cbs` | `Option<f64>` | F | B-S junction capacitance. | option | none |
| `is` | `is` | `f64 = 1e-14` | A | Bulk junction sat. current. | default | none |
| `pb` | `pb` | `f64 = 0.8` | V | Bulk junction potential. | default | none |
| `cgso` | `cgso` | `f64 = 0.0` | F/m | Gate-source overlap cap. | default | none |
| `cgdo` | `cgdo` | `f64 = 0.0` | F/m | Gate-drain overlap cap. | default | none |
| `cgbo` | `cgbo` | `f64 = 0.0` | F/m | Gate-bulk overlap cap. | default | none |
| `rsh` | `rsh` | `Option<f64>` | Ω/□ | Sheet resistance. | option | none |
| `cj` | `cj` | `Option<f64>` | F/m^2 | Bottom junction cap per area. | option | none |
| `mj` | `mj` | `f64 = 0.5` | — | Bottom grading coefficient. | default | none |
| `cjsw` | `cjsw` | `Option<f64>` | F/m | Side junction cap per area. | option | none |
| `mjsw` | `mjsw` | `f64 = 0.33` | — | Side grading coefficient. | default | none |
| `js` | `js` | `f64 = 0.0` | A/m^2 | Bulk jct. sat. current density. | default | none |
| `tox` | `tox` | `f64 = 1e-07` | m | Oxide thickness. | default | none |
| `ld` | `ld` | `f64 = 0.0` | m | Lateral diffusion. | default | none |
| `xl` | `xl` | `f64 = 0.0` | m | Length mask adjustment. | default | none |
| `wd` | `wd` | `f64 = 0.0` | m | Width Narrowing (Diffusion). | default | none |
| `xw` | `xw` | `f64 = 0.0` | m | Width mask adjustment. | default | none |
| `delvto` | `delvto` | `f64 = 0.0` | V | Threshold voltage Adjust. | default | none |
| `u0` | `u0` | `f64 = 600.0` | cm^2/(V s) | Surface mobility. | default | none |
| `fc` | `fc` | `f64 = 0.5` | — | Forward bias jct. fit parm. | default | none |
| `nsub` | `nsub` | `Option<f64>` | 1/cm^3 | Substrate doping. | option | none |
| `tpg` | `tpg` | `i32 = 1` | — | Gate type. | default | the values the model accepts (the model task writes the range) |
| `nss` | `nss` | `f64 = 0.0` | 1/cm^2 | Surface state density. | default | none |
| `vmax` | `vmax` | `f64 = 0.0` | m/s | Maximum carrier drift velocity. | default | none |
| `xj` | `xj` | `f64 = 0.0` | m | Junction depth. | default | none |
| `nfs` | `nfs` | `f64 = 0.0` | 1/(cm^2 V) | Fast surface state density. | default | none |
| `xd` | `xd` | `Option<f64>` | m | Depletion layer width. | option | none |
| `alpha` | `alpha` | `Option<f64>` | — | Alpha. | option | none |
| `eta` | `eta` | `f64 = 0.0` | — | Vds dependence of threshold voltage. | default | none |
| `delta` | `delta` | `f64 = 0.0` | — | Width effect on threshold. | default | none |
| `input_delta` | `input_delta` | `Option<f64>` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | option | none |
| `theta` | `theta` | `f64 = 0.0` | 1/V | Vgs dependence on mobility. | default | none |
| `kappa` | `kappa` | `f64 = 0.2` | 1/V | Kappa. | default | none |
| `tnom` | `tnom` | `f64 = 27.0` | °C | Parameter measurement temperature. | computed (ngspice: the run's nominal temperature, design 3.4 rule 6) | none |
| `kf` | `kf` | `f64 = 0.0` | — | Flicker noise coefficient. | default | none |
| `af` | `af` | `f64 = 1.0` | — | Flicker noise exponent. | default | none |
| `nlev` | `nlev` | `i32 = 2` | — | Noise model selection. | default | the values the model accepts (the model task writes the range) |
| `gdsnoi` | `gdsnoi` | `f64 = 1.0` | — | Channel shot noise coefficient. | default | none |

## `Mos6(d, g, s, b)`

ngspice: element `M`, `level=6` (`mos6/`). The N-th power law model; ngspice has no noise and no AC entry for it (design 5.2: the library has AC by construction and no noise).

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `polarity` | `nmos`, `pmos` | `MosfetPolarity = MosfetPolarity::Nmos` | — | The type keyword of the model card: `nmos`, `pmos`. | default (ngspice has no default: the card names one) | none |
| `l` | `l` | `Option<f64>` | m | Length. | computed | none |
| `w` | `w` | `Option<f64>` | m | Width. | computed | none |
| `m` | `m` | `Option<f64>` | — | Parallel Multiplier. | option | none |
| `ad` | `ad` | `Option<f64>` | m^2 | Drain area. | computed | none |
| `as_` | `as` | `Option<f64>` | m^2 | Source area. | computed | none |
| `pd` | `pd` | `f64 = 0.0` | m | Drain perimeter. | default | none |
| `ps_sat` | `ps` | `f64 = 0.0` | m | Source perimeter. | default | none |
| `nrd` | `nrd` | `Option<f64>` | — | Drain squares. | option | none |
| `nrs` | `nrs` | `Option<f64>` | — | Source squares. | option | none |
| `off` | `off` | `bool = false` | — | Device initially off. | flag | none |
| `icvds` | `icvds` | `Option<f64>` | V | Initial D-S voltage. | option | none |
| `icvgs` | `icvgs` | `Option<f64>` | V | Initial G-S voltage. | option | none |
| `icvbs` | `icvbs` | `Option<f64>` | V | Initial B-S voltage. | option | none |
| `temp` | `temp` | `Option<f64>` | °C | Instance temperature. | option | none |
| `dtemp` | `dtemp` | `f64 = 0.0` | K | Instance temperature difference. | default | none |
| `vto` | `vto` | `Option<f64>` | V | Threshold voltage. | option | none |
| `kv` | `kv` | `f64 = 2.0` | — | Saturation voltage factor. | default | none |
| `nv` | `nv` | `f64 = 0.5` | — | Saturation voltage coeff. | default | none |
| `kc` | `kc` | `Option<f64>` | — | Saturation current factor. | option | none |
| `nc` | `nc` | `f64 = 1.0` | — | Saturation current coeff. | default | none |
| `nvth` | `nvth` | `f64 = 0.5` | — | Threshold voltage coeff. | default | none |
| `gamma` | `gamma` | `Option<f64>` | V^0.5 | Bulk threshold parameter. | option | none |
| `gamma1` | `gamma1` | `Option<f64>` | V^0.5 | Bulk threshold parameter 1. | option | none |
| `sigma` | `sigma` | `f64 = 0.0` | — | Static feedback effect par. | default | none |
| `phi` | `phi` | `Option<f64>` | V | Surface potential. | option | none |
| `lambda` | `lambda` | `Option<f64>` | 1/V | Channel length modulation param. | option | none |
| `lambda0` | `lambda0` | `f64 = 0.0` | 1/V | Channel length modulation param. 0. | default | none |
| `lambda1` | `lambda1` | `f64 = 0.0` | 1/V^2 | Channel length modulation param. 1. | default | none |
| `rd` | `rd` | `Option<f64>` | Ω | Drain ohmic resistance. | option | none |
| `rs` | `rs` | `Option<f64>` | Ω | Source ohmic resistance. | option | none |
| `cbd` | `cbd` | `Option<f64>` | F | B-D junction capacitance. | option | none |
| `cbs` | `cbs` | `Option<f64>` | F | B-S junction capacitance. | option | none |
| `is` | `is` | `f64 = 1e-14` | A | Bulk junction sat. current. | default | none |
| `pb` | `pb` | `f64 = 0.8` | V | Bulk junction potential. | default | none |
| `cgso` | `cgso` | `f64 = 0.0` | F/m | Gate-source overlap cap. | default | none |
| `cgdo` | `cgdo` | `f64 = 0.0` | F/m | Gate-drain overlap cap. | default | none |
| `cgbo` | `cgbo` | `f64 = 0.0` | F/m | Gate-bulk overlap cap. | default | none |
| `rsh` | `rsh` | `Option<f64>` | Ω/□ | Sheet resistance. | option | none |
| `cj` | `cj` | `Option<f64>` | F/m^2 | Bottom junction cap per area. | option | none |
| `mj` | `mj` | `f64 = 0.5` | — | Bottom grading coefficient. | default | none |
| `cjsw` | `cjsw` | `Option<f64>` | F/m | Side junction cap per area. | option | none |
| `mjsw` | `mjsw` | `f64 = 0.5` | — | Side grading coefficient. | default | none |
| `js` | `js` | `f64 = 0.0` | A/m^2 | Bulk jct. sat. current density. | default | none |
| `ld` | `ld` | `f64 = 0.0` | m | Lateral diffusion. | default | none |
| `tox` | `tox` | `Option<f64>` | m | Oxide thickness. | option | none |
| `u0` | `u0` | `f64 = 600.0` | cm^2/(V s) | Surface mobility. | default | none |
| `fc` | `fc` | `f64 = 0.5` | — | Forward bias jct. fit parm. | default | none |
| `tpg` | `tpg` | `i32 = 1` | — | Gate type. | default | the values the model accepts (the model task writes the range) |
| `nsub` | `nsub` | `Option<f64>` | 1/cm^3 | Substrate doping. | option | none |
| `nss` | `nss` | `f64 = 0.0` | 1/cm^2 | Surface state density. | default | none |
| `tnom` | `tnom` | `f64 = 27.0` | °C | Parameter measurement temperature. | computed (ngspice: the run's nominal temperature, design 3.4 rule 6) | none |

## `Mos9(d, g, s, b)`

ngspice: element `M`, `level=9` (`mos9/`). The modified level-3 model with the Meyer capacitances.

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `polarity` | `nmos`, `pmos` | `MosfetPolarity = MosfetPolarity::Nmos` | — | The type keyword of the model card: `nmos`, `pmos`. | default (ngspice has no default: the card names one) | none |
| `m` | `m` | `Option<f64>` | — | Multiplier. | option | none |
| `l` | `l` | `Option<f64>` | m | Length. | option | none |
| `w` | `w` | `Option<f64>` | m | Width. | option | none |
| `ad` | `ad` | `Option<f64>` | m^2 | Drain area. | computed | none |
| `as_` | `as` | `Option<f64>` | m^2 | Source area. | computed | none |
| `pd` | `pd` | `f64 = 0.0` | m | Drain perimeter. | default | none |
| `ps` | `ps` | `f64 = 0.0` | m | Source perimeter. | default | none |
| `nrd` | `nrd` | `f64 = 1.0` | — | Drain squares. | default | none |
| `nrs` | `nrs` | `f64 = 1.0` | — | Source squares. | default | none |
| `off` | `off` | `bool = false` | — | Device initially off. | flag | none |
| `icvds` | `icvds` | `Option<f64>` | V | Initial D-S voltage. | option | none |
| `icvgs` | `icvgs` | `Option<f64>` | V | Initial G-S voltage. | option | none |
| `icvbs` | `icvbs` | `Option<f64>` | V | Initial B-S voltage. | option | none |
| `temp` | `temp` | `Option<f64>` | °C | Instance operating temperature. | option | none |
| `dtemp` | `dtemp` | `f64 = 0.0` | K | Instance operating temperature difference. | default | none |
| `vto` | `vto` | `Option<f64>` | V | Threshold voltage. | option | none |
| `kp` | `kp` | `Option<f64>` | A/V^2 | Transconductance parameter. | option | none |
| `gamma` | `gamma` | `Option<f64>` | V^0.5 | Bulk threshold parameter. | option | none |
| `phi` | `phi` | `Option<f64>` | V | Surface potential. | option | none |
| `rd` | `rd` | `Option<f64>` | Ω | Drain ohmic resistance. | option | none |
| `rs` | `rs` | `Option<f64>` | Ω | Source ohmic resistance. | option | none |
| `cbd` | `cbd` | `Option<f64>` | F | B-D junction capacitance. | option | none |
| `cbs` | `cbs` | `Option<f64>` | F | B-S junction capacitance. | option | none |
| `is` | `is` | `f64 = 1e-14` | A | Bulk junction sat. current. | default | none |
| `pb` | `pb` | `f64 = 0.8` | V | Bulk junction potential. | default | none |
| `cgso` | `cgso` | `f64 = 0.0` | F/m | Gate-source overlap cap. | default | none |
| `cgdo` | `cgdo` | `f64 = 0.0` | F/m | Gate-drain overlap cap. | default | none |
| `cgbo` | `cgbo` | `f64 = 0.0` | F/m | Gate-bulk overlap cap. | default | none |
| `rsh` | `rsh` | `Option<f64>` | Ω/□ | Sheet resistance. | option | none |
| `cj` | `cj` | `Option<f64>` | F/m^2 | Bottom junction cap per area. | option | none |
| `mj` | `mj` | `f64 = 0.5` | — | Bottom grading coefficient. | default | none |
| `cjsw` | `cjsw` | `Option<f64>` | F/m | Side junction cap per area. | option | none |
| `mjsw` | `mjsw` | `f64 = 0.33` | — | Side grading coefficient. | default | none |
| `js` | `js` | `f64 = 0.0` | A/m^2 | Bulk jct. sat. current density. | default | none |
| `tox` | `tox` | `f64 = 1e-07` | m | Oxide thickness. | default | none |
| `ld` | `ld` | `f64 = 0.0` | m | Lateral diffusion. | default | none |
| `xl` | `xl` | `f64 = 0.0` | m | Length mask adjustment. | default | none |
| `wd` | `wd` | `f64 = 0.0` | m | Width Narrowing (Diffusion). | default | none |
| `xw` | `xw` | `f64 = 0.0` | m | Width mask adjustment. | default | none |
| `delvto` | `delvto` | `f64 = 0.0` | V | Threshold voltage Adjust. | default | none |
| `u0` | `u0` | `f64 = 600.0` | cm^2/(V s) | Surface mobility. | default | none |
| `fc` | `fc` | `f64 = 0.5` | — | Forward bias jct. fit parm. | default | none |
| `nsub` | `nsub` | `Option<f64>` | 1/cm^3 | Substrate doping. | option | none |
| `tpg` | `tpg` | `i32 = 1` | — | Gate type. | default | the values the model accepts (the model task writes the range) |
| `nss` | `nss` | `f64 = 0.0` | 1/cm^2 | Surface state density. | default | none |
| `vmax` | `vmax` | `f64 = 0.0` | m/s | Maximum carrier drift velocity. | default | none |
| `xj` | `xj` | `f64 = 0.0` | m | Junction depth. | default | none |
| `nfs` | `nfs` | `f64 = 0.0` | 1/(cm^2 V) | Fast surface state density. | default | none |
| `xd` | `xd` | `Option<f64>` | m | Depletion layer width. | option | none |
| `alpha` | `alpha` | `Option<f64>` | — | Alpha. | option | none |
| `eta` | `eta` | `f64 = 0.0` | — | Vds dependence of threshold voltage. | default | none |
| `delta` | `delta` | `f64 = 0.0` | — | Width effect on threshold. | default | none |
| `input_delta` | `input_delta` | `Option<f64>` | — | No description in ngspice's parameter table; the quantity the load function reads under this name. | option | none |
| `theta` | `theta` | `f64 = 0.0` | 1/V | Vgs dependence on mobility. | default | none |
| `kappa` | `kappa` | `f64 = 0.2` | 1/V | Kappa. | default | none |
| `tnom` | `tnom` | `f64 = 27.0` | °C | Parameter measurement temperature. | computed (ngspice: the run's nominal temperature, design 3.4 rule 6) | none |
| `kf` | `kf` | `f64 = 0.0` | — | Flicker noise coefficient. | default | none |
| `af` | `af` | `f64 = 1.0` | — | Flicker noise exponent. | default | none |

## Ngspice parameters with no param

| ngspice | Device | Row of design section 3.9 |
| --- | --- | --- |
| `ic` (the vector of initial conditions) | mos1 | `ic-vector`: the scalar params `icvds`, `icvgs`, ... |
| `nmos`, `pmos` | mos1 | `type-keyword`: the param `polarity` |
| `sens_*` | mos1 | `sens` |
| `ic` (the vector of initial conditions) | mos2 | `ic-vector`: the scalar params `icvds`, `icvgs`, ... |
| `nmos`, `pmos` | mos2 | `type-keyword`: the param `polarity` |
| `sens_*` | mos2 | `sens` |
| `ic` (the vector of initial conditions) | mos3 | `ic-vector`: the scalar params `icvds`, `icvgs`, ... |
| `nmos`, `pmos` | mos3 | `type-keyword`: the param `polarity` |
| `sens_*` | mos3 | `sens` |
| `ic` (the vector of initial conditions) | mos6 | `ic-vector`: the scalar params `icvds`, `icvgs`, ... |
| `nmos`, `pmos` | mos6 | `type-keyword`: the param `polarity` |
| `sens_*` | mos6 | `sens` |
| `ic` (the vector of initial conditions) | mos9 | `ic-vector`: the scalar params `icvds`, `icvgs`, ... |
| `nmos`, `pmos` | mos9 | `type-keyword`: the param `polarity` |
| `sens_*` | mos9 | `sens` |

## Decisions taken

1. **A real whose default is a constant and whose given-ness the setup does not read is `f64 = default`** (design 3.4 rule 1). **A real whose "given" flag the setup reads, whose default ngspice computes, or that has no default is `Option<f64>`** (rules 2 to 4): ngspice's `xti` of the JFET, for instance, adds a `pow` term only when it is given, so its default of 3 is not a default; the model task narrows an `Option` to `f64` where the read changes no value, and writes that in its notes.
2. **Selectors and counts are `i32`**, with the range the model accepts written by the model task as a `where` (design 3.3); flags are `bool`.
3. **`polarity`** is the enum of ngspice's type keywords, default the first (the n-type); ngspice has no default, the model card always names one (spec 22.13 rule 9).
4. **`tnom`** is `f64 = 27.0` degrees Celsius, ngspice's built-in nominal temperature (design 3.4 rule 6); `temp` and `dtemp` are as in the passive page (design 3.7 rule 1); `m` is `Option<f64>`, left out `multiplicity()`, else 1 (rule 4).
5. **`ic` and its vectors** are the scalar params `icvds`, `icvgs`, ... of the table: given, the branch is held at the value in the operating point of a transient (section 16 H7).
6. **The `where` column is `none` where ngspice's setup and temperature functions return no error for the parameter**; the model task adds the `where`s of the errors it finds when it reads the setup (design 3.5 rule 1) and lists them in its notes.
7. **Units** come from ngspice's manual and the load function: where ngspice's parameter table gives no description, the row says so and the unit is the one the quantity has in the equation that reads it.
8. **Which of `vto`, `kp`, `gamma`, `phi` is computed when left out**, per level (`mos*temp.c`, `mos*setup.c`): `phi` from `nsub` (and `tox`), `gamma` from `nsub` and `tox`, `kp` from `u0` and `tox`, `vto` from `nsub`, `tox`, `nss`, `tpg`; each is `Option<f64>` and the body computes it in ngspice's order.
9. **The model's `ps` of level 6 is `ps_sat`** and the instance `ps` is the source perimeter (design 3.2 rule 2); `as` is `as_`.
10. **`l` and `w` are `Option<f64>`**: left out they are ngspice's built-in `defl` and `defw` (100 µm), written in the body (design 3.4 rule 6); `ad` and `as_` are `Option<f64>`, left out 0.
11. **The Meyer capacitances and the bulk junctions** are shared functions of the family (T68); `mjsw` and `cjsw` follow the table.

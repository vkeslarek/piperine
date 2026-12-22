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
| `kp` | `kp` | `Option<f64>` | A/V^2 | Transconductance parameter. | computed: from `u0` (600 left out) and `tox` as `u0 cox 1e-4` only when `tox` is given and non-zero (`mos1temp.c` 61-70); otherwise 2e-5 | none |
| `gamma` | `gamma` | `Option<f64>` | V^0.5 | Bulk threshold parameter. | option | none |
| `phi` | `phi` | `Option<f64>` | V | Surface potential. | option | `phi.is_none() \|\| phi.unwrap_or(1.0) > 0.0` ("Phi is not positive", `mos1temp.c` 55-58) |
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
| `nsub` | `nsub` | `Option<f64>` | 1/cm^3 | Substrate doping. | option | `nsub.is_none() \|\| tox.unwrap_or(0.0) == 0.0 \|\| nsub.unwrap_or(0.0) * 1e6 > INTRINSIC_CONCENTRATION`: with `tox` given and not zero, `nsub` must exceed 1.45e10 cm^-3 ("Nsub < Ni", `mos1temp.c` 61, 74, 106-110) |
| `tpg` | `tpg` | `i32 = 1` | — | Gate type. | default | none (ngspice raises no error for any value; ruling 2026-12-22) |
| `nss` | `nss` | `f64 = 0.0` | 1/cm^2 | Surface state density. | default | none |
| `tnom` | `tnom` | `f64 = 27.0` | °C | Parameter measurement temperature. | computed (ngspice: the run's nominal temperature, design 3.4 rule 6) | none |
| `kf` | `kf` | `f64 = 0.0` | — | Flicker noise coefficient. | default | none |
| `af` | `af` | `f64 = 1.0` | — | Flicker noise exponent. | default | none |
| `nlev` | `nlev` | `i32 = 2` | — | Noise model selection. | default | none (ngspice raises no error for any value; ruling 2026-12-22) |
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
| `kp` | `kp` | `Option<f64>` | A/V^2 | Transconductance parameter. | computed: `tox` is 1e-7 left out (`mos2temp.c` 62), so `u0 cox 1e-4` always (`u0` 600 left out) | none |
| `gamma` | `gamma` | `Option<f64>` | V^0.5 | Bulk threshold parameter. | option | none |
| `phi` | `phi` | `Option<f64>` | V | Surface potential. | option | `phi.is_none() \|\| phi.unwrap_or(1.0) > 0.0` ("Phi is not positive", `mos2temp.c` 56-59) |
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
| `nsub` | `nsub` | `Option<f64>` | 1/cm^3 | Substrate doping. | option | `nsub.is_none() \|\| nsub.unwrap_or(0.0) * 1e6 > INTRINSIC_DENSITY`: `nsub` must exceed 1.45e10 cm^-3 ("Nsub < Ni", `mos2temp.c` 74, 109-113) |
| `tpg` | `tpg` | `i32 = 1` | — | Gate type. | default | none (ngspice raises no error for any value; ruling 2026-12-22) |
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
| `nlev` | `nlev` | `i32 = 2` | — | Noise model selection. | default | none (ngspice raises no error for any value; ruling 2026-12-22) |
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
| `kp` | `kp` | `Option<f64>` | A/V^2 | Transconductance parameter. | computed: `tox` is 1e-7 left out (`mos3set.c` 133), so `u0 cox 1e-4` always (`u0` 600 left out) | none |
| `gamma` | `gamma` | `Option<f64>` | V^0.5 | Bulk threshold parameter. | option | none |
| `phi` | `phi` | `Option<f64>` | V | Surface potential. | option | `phi.unwrap_or(DEFAULT_SURFACE_POTENTIAL) > 0.0` ("Phi is not positive", `mos3temp.c` 56-59) |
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
| `xl` | `xl` | `f64 = 0.0` | m | Length mask adjustment. | default | `l.unwrap_or(DEFAULT_LENGTH) - 2.0 * ld + xl > 0.0` ("effective channel length less than zero", `mos3temp.c` 198-203) |
| `wd` | `wd` | `f64 = 0.0` | m | Width Narrowing (Diffusion). | default | none |
| `xw` | `xw` | `f64 = 0.0` | m | Width mask adjustment. | default | `w.unwrap_or(DEFAULT_WIDTH) - 2.0 * wd + xw > 0.0` ("effective channel width less than zero", `mos3temp.c` 206-211) |
| `delvto` | `delvto` | `f64 = 0.0` | V | Threshold voltage Adjust. | default | none |
| `u0` | `u0` | `f64 = 600.0` | cm^2/(V s) | Surface mobility. | default | none |
| `fc` | `fc` | `f64 = 0.5` | — | Forward bias jct. fit parm. | default | none |
| `nsub` | `nsub` | `Option<f64>` | 1/cm^3 | Substrate doping. | option | none |
| `tpg` | `tpg` | `i32 = 1` | — | Gate type. | default | none (ngspice raises no error for any value; ruling 2026-12-22) |
| `nss` | `nss` | `f64 = 0.0` | 1/cm^2 | Surface state density. | default | none |
| `vmax` | `vmax` | `f64 = 0.0` | m/s | Maximum carrier drift velocity. | default | none |
| `xj` | `xj` | `f64 = 0.0` | m | Junction depth. | default | none |
| `nfs` | `nfs` | `f64 = 0.0` | 1/(cm^2 V) | Fast surface state density. | default | none |
| `xd` | `xd` | `Option<f64>` | m/V^0.5 | Depletion layer width coefficient: **not settable**; ngspice computes it from `nsub` (`sqrt(alpha)`) and `mos3mpar.c` has no case for it, so a card that sets it fails with `E_BADPARM` (`inpgmod.c` 148-150). | not settable | `xd.is_none()` |
| `alpha` | `alpha` | `Option<f64>` | m^2/V | Alpha, the depletion factor `2 eps_si / (q nsub)`: **not settable**; ngspice computes it from `nsub` and `mos3mpar.c` has no case for it, so a card that sets it fails with `E_BADPARM` (`inpgmod.c` 148-150). | not settable | `alpha.is_none()` |
| `eta` | `eta` | `f64 = 0.0` | — | Vds dependence of threshold voltage. | default | none |
| `delta` | `delta` | `f64 = 0.0` | — | Width effect on threshold. | default | none |
| `input_delta` | `input_delta` | `Option<f64>` | — | No description in ngspice's parameter table; the quantity the load function reads under this name (`delta`). **Not settable**: `mos3mpar.c` has no case for it, so a card that sets it fails with `E_BADPARM` (`inpgmod.c` 148-150). | not settable | `input_delta.is_none()` |
| `theta` | `theta` | `f64 = 0.0` | 1/V | Vgs dependence on mobility. | default | none |
| `kappa` | `kappa` | `f64 = 0.2` | 1/V | Kappa. | default | none |
| `tnom` | `tnom` | `f64 = 27.0` | °C | Parameter measurement temperature. | computed (ngspice: the run's nominal temperature, design 3.4 rule 6) | `nsub.is_none() \|\| nsub.unwrap_or(0.0) * 1e6 > intrinsic_carrier_density(tnom + CELSIUS_TO_KELVIN)`: a given `nsub` must exceed the intrinsic density at `tnom` ("Nsub < Ni", `mos3temp.c` 51-54, 70, 105-109) |
| `kf` | `kf` | `f64 = 0.0` | — | Flicker noise coefficient. | default | none |
| `af` | `af` | `f64 = 1.0` | — | Flicker noise exponent. | default | none |
| `nlev` | `nlev` | `i32 = 2` | — | Noise model selection. | default | none (ngspice raises no error for any value; ruling 2026-12-22) |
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
| `ps` | `ps` | `f64 = 0.0` | m | Source perimeter (the instance `ps`). | default | none |
| `nrd` | `nrd` | `Option<f64>` | — | Drain squares. | option | none |
| `nrs` | `nrs` | `Option<f64>` | — | Source squares. | option | none |
| `off` | `off` | `bool = false` | — | Device initially off. | flag | none |
| `icvds` | `icvds` | `Option<f64>` | V | Initial D-S voltage. | option | none |
| `icvgs` | `icvgs` | `Option<f64>` | V | Initial G-S voltage. | option | none |
| `icvbs` | `icvbs` | `Option<f64>` | V | Initial B-S voltage. | option | none |
| `temp` | `temp` | `Option<f64>` | °C | Instance temperature. | option | none |
| `dtemp` | `dtemp` | `f64 = 0.0` | K | Instance temperature difference. | default | none |
| `vto` | `vto` | `Option<f64>` | V | Threshold voltage. | option | none |
| `kv` | `kv` | `f64 = 2.0` | V^(1-nv) | Saturation voltage factor: `vdsat = kv vgst^nv` (`mos6load.c` 511). | default | none |
| `nv` | `nv` | `f64 = 0.5` | — | Saturation voltage coeff. | default | none |
| `kc` | `kc` | `Option<f64>` | A/V^nc | Saturation current factor: `idsat = kc (w/l) vgst^nc` (`mos6load.c` 145, 512). | computed: `0.5 u0 cox 1e-4` (`u0` 600 left out) only when `tox` is given and non-zero (`mos6temp.c` 60-70); otherwise 5e-5. Level 6 has no `kp` | none |
| `nc` | `nc` | `f64 = 1.0` | — | Saturation current coeff. | default | none |
| `nvth` | `nvth` | `f64 = 0.5` | — | Threshold voltage coeff.; ngspice-47 reads it in no equation (`mos6load.c`, `mos6temp.c`). | default | none |
| `ps_sat` | `ps` (model) | `f64 = 0.0` | — | Sat. current modification par. (the model `ps`); ngspice-47 reads it in no equation (`mos6load.c`, `mos6temp.c`). | default | none |
| `gamma` | `gamma` | `Option<f64>` | V^0.5 | Bulk threshold parameter. | option | none |
| `gamma1` | `gamma1` | `Option<f64>` | — | Bulk threshold parameter 1: it multiplies `vbs` itself, not its root (`mos6load.c` 483-485). | option | none |
| `sigma` | `sigma` | `f64 = 0.0` | — | Static feedback effect par. | default | none |
| `phi` | `phi` | `Option<f64>` | V | Surface potential. | option | `phi.is_none() \|\| phi.unwrap_or(DEFAULT_SURFACE_POTENTIAL) > 0.0` ("Phi is not positive", `mos6temp.c` 54-57) |
| `lambda` | `lambda` | `Option<f64>` | 1/V | Channel length modulation param. | option: read only as the `lambda0` of a card that leaves `lambda0` out (`mos6set.c` 93-98) | none |
| `lambda0` | `lambda0` | `Option<f64>` | 1/V | Channel length modulation param. 0. | option: left out, `lambda` when given, else 0 (`mos6set.c` 93-98) | none |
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
| `tpg` | `tpg` | `i32 = 1` | — | Gate type. | default | none (ngspice raises no error for any value; ruling 2026-12-22) |
| `nsub` | `nsub` | `Option<f64>` | 1/cm^3 | Substrate doping. | option | `nsub.is_none() \|\| oxide_capacitance(tox) == 0.0 \|\| nsub.unwrap_or(0.0) * 1e6 > INTRINSIC_DENSITY`: with `tox` given and not zero, `nsub` must exceed 1.45e10 cm^-3 ("Nsub < Ni", `mos6temp.c` 60, 73, 108-112) |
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
| `kp` | `kp` | `Option<f64>` | A/V^2 | Transconductance parameter. | computed: `tox` is 1e-7 left out (`mos9set.c` 133), so `u0 cox 1e-4` always (`u0` 600 left out) | none |
| `gamma` | `gamma` | `Option<f64>` | V^0.5 | Bulk threshold parameter. | option | none |
| `phi` | `phi` | `Option<f64>` | V | Surface potential. | option | `phi.unwrap_or(DEFAULT_SURFACE_POTENTIAL) > 0.0` ("Phi is not positive", `mos9temp.c` 57-60) |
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
| `xl` | `xl` | `f64 = 0.0` | m | Length mask adjustment. | default | `l.unwrap_or(DEFAULT_LENGTH) - 2.0 * ld + xl >= MINIMUM_EFFECTIVE_SIZE` (1 µm, `mos9temp.c` 203-208) |
| `wd` | `wd` | `f64 = 0.0` | m | Width Narrowing (Diffusion). | default | none |
| `xw` | `xw` | `f64 = 0.0` | m | Width mask adjustment. | default | `w.unwrap_or(DEFAULT_WIDTH) - 2.0 * wd + xw >= MINIMUM_EFFECTIVE_SIZE` (1 µm, `mos9temp.c` 211-216) |
| `delvto` | `delvto` | `f64 = 0.0` | V | Threshold voltage Adjust. | default | none |
| `u0` | `u0` | `f64 = 600.0` | cm^2/(V s) | Surface mobility. | default | none |
| `fc` | `fc` | `f64 = 0.5` | — | Forward bias jct. fit parm. | default | none |
| `nsub` | `nsub` | `Option<f64>` | 1/cm^3 | Substrate doping. | option | none |
| `tpg` | `tpg` | `i32 = 1` | — | Gate type. | default | none (ngspice raises no error for any value; ruling 2026-12-22) |
| `nss` | `nss` | `f64 = 0.0` | 1/cm^2 | Surface state density. | default | none |
| `vmax` | `vmax` | `f64 = 0.0` | m/s | Maximum carrier drift velocity. | default | none |
| `xj` | `xj` | `f64 = 0.0` | m | Junction depth. | default | none |
| `nfs` | `nfs` | `f64 = 0.0` | 1/(cm^2 V) | Fast surface state density. | default | none |
| `xd` | `xd` | `Option<f64>` | m/V^0.5 | Depletion layer width coefficient: **not settable**; ngspice computes it from `nsub` (`sqrt(alpha)`) and `mos9mpar.c` has no case for it, so a card that sets it fails with `E_BADPARM` (`inpgmod.c` 148-150). | not settable | `xd.is_none()` |
| `alpha` | `alpha` | `Option<f64>` | m^2/V | Alpha, the depletion factor `2 eps_si / (q nsub)`: **not settable**; ngspice computes it from `nsub` and `mos9mpar.c` has no case for it, so a card that sets it fails with `E_BADPARM` (`inpgmod.c` 148-150). | not settable | `alpha.is_none()` |
| `eta` | `eta` | `f64 = 0.0` | — | Vds dependence of threshold voltage. | default | none |
| `delta` | `delta` | `f64 = 0.0` | — | Width effect on threshold. | default | none |
| `input_delta` | `input_delta` | `Option<f64>` | — | No description in ngspice's parameter table; the quantity the load function reads under this name (`delta`). **Not settable**: `mos9mpar.c` has no case for it, so a card that sets it fails with `E_BADPARM` (`inpgmod.c` 148-150). | not settable | `input_delta.is_none()` |
| `theta` | `theta` | `f64 = 0.0` | 1/V | Vgs dependence on mobility. | default | none |
| `kappa` | `kappa` | `f64 = 0.2` | 1/V | Kappa. | default | none |
| `tnom` | `tnom` | `f64 = 27.0` | °C | Parameter measurement temperature. | computed (ngspice: the run's nominal temperature, design 3.4 rule 6) | `nsub.is_none() \|\| nsub.unwrap_or(0.0) * 1e6 > intrinsic_carrier_density(tnom + CELSIUS_TO_KELVIN)`: a given `nsub` must exceed the intrinsic density at `tnom` ("Nsub < Ni", `mos9temp.c` 52-55, 71, 109-113) |
| `kf` | `kf` | `f64 = 0.0` | — | Flicker noise coefficient. | default | none |
| `af` | `af` | `f64 = 1.0` | — | Flicker noise exponent. | default | none |

## `Vdmos(d, g, s)`

ngspice: element `M`, `.model ... vdmos|vdmosn|vdmosp` (`vdmos/`). The power MOSFET on the level-1 channel with the body diode, the gate-drain and drain-source capacitances and the quasi-saturation of the drift region. Ports `d, g, s`; `VdmosSelfHeating` below adds the thermal ports `tj, tcase`.

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `polarity` | `vdmosn`, `vdmosp`, `vdmos` (also `nchan`, `pchan`, rewritten by `inpcom.c` 8661-8682) | `VdmosPolarity = VdmosPolarity::Vdmosn` | — | The type keyword of the model card: `vdmosn` (or `vdmos`), `vdmosp`. | default: ngspice takes the n-type when the card names none (`vdmosset.c` 31-32) | none |
| `m` | `m` | `Option<f64>` | — | Multiplier. | option | none |
| `off` | `off` | `bool = false` | — | Device initially off. | flag | none |
| `icvds` | `icvds` | `Option<f64>` | V | Initial D-S voltage. | option | none |
| `icvgs` | `icvgs` | `Option<f64>` | V | Initial G-S voltage. | option | none |
| `temp` | `temp` | `Option<f64>` | °C | Instance temperature. | option | none |
| `dtemp` | `dtemp` | `f64 = 0.0` | K | Instance temperature difference. | default | none |
| `vto` | `vto` | `Option<f64>` | V | Threshold voltage. | computed | none |
| `kp` | `kp` | `Option<f64>` | A/V^2 | Transconductance parameter. | computed | none |
| `phi` | `phi` | `f64 = 0.6` | V | Surface potential. | default | `phi > 0.0` ("Phi is not positive", `vdmosset.c` 227-230) |
| `lambda` | `lambda` | `f64 = 0.0` | 1/V | Channel length modulation. | default | none |
| `theta` | `theta` | `f64 = 0.0` | 1/V | Vgs dependence on mobility. | default | none |
| `rd` | `rd` | `f64 = 0.0` | Ω | Drain ohmic resistance. | default | none |
| `rs` | `rs` | `f64 = 0.0` | Ω | Source ohmic resistance. | default | none |
| `rg` | `rg` | `f64 = 0.0` | Ω | Gate ohmic resistance. | default | none |
| `tnom` | `tnom` | `f64 = 27.0` | °C | Parameter measurement temperature. | computed (ngspice: the run's nominal temperature, design 3.4 rule 6) | none |
| `kf` | `kf` | `f64 = 0.0` | — | Flicker noise coefficient. | default | none |
| `af` | `af` | `f64 = 1.0` | — | Flicker noise exponent. | default | none |
| `rq` | `rq` | `Option<f64>` | Ω | Quasi saturation resistance fitting parameter. | option: read only when `vq` is given too (`vdmosset.c` 217-220) | none |
| `vq` | `vq` | `Option<f64>` | V | Quasi saturation voltage fitting parameter. | option: read only when `rq` is given too (`vdmosset.c` 217-220) | none |
| `mtriode` | `mtriode` | `f64 = 1.0` | — | Conductance multiplier in triode region. | default | none |
| `tcvth` | `tcvth` | `f64 = 0.0` | V/K | Linear Vth0 temperature coefficient. | default | none |
| `mu` | `mu` | `f64 = -1.5` | — | Exponent of gain temperature dependency: `kp (T/tnom)^mu` (`vdmostemp.c` 46-47). | default | none |
| `texp0` | `texp0` | `Option<f64>` | — | Drain resistance rd0 temperature exponent. | option: ngspice reads `texp0Given` (`vdmostemp.c` 54-55) | none |
| `texp1` | `texp1` | `f64 = 0.3` | — | Drain resistance rd1 temperature exponent. | default | none |
| `trd1` | `trd1` | `f64 = 0.0` | 1/K | Drain resistance linear temperature coefficient. | default | none |
| `trd2` | `trd2` | `f64 = 0.0` | 1/K^2 | Drain resistance quadratic temperature coefficient. | default | none |
| `trg1` | `trg1` | `f64 = 0.0` | 1/K | Gate resistance linear temperature coefficient. | default | none |
| `trg2` | `trg2` | `f64 = 0.0` | 1/K^2 | Gate resistance quadratic temperature coefficient. | default | none |
| `trs1` | `trs1` | `f64 = 0.0` | 1/K | Source resistance linear temperature coefficient. | default | none |
| `trs2` | `trs2` | `f64 = 0.0` | 1/K^2 | Source resistance quadratic temperature coefficient. | default | none |
| `trb1` | `trb1` | `f64 = 0.0` | 1/K | Body resistance linear temperature coefficient. | default | none |
| `trb2` | `trb2` | `f64 = 0.0` | 1/K^2 | Body resistance quadratic temperature coefficient. | default | none |
| `subshift` | `subshift` | `f64 = 0.0` | V | Shift of weak inversion plot on the vgs axis. | default | none |
| `ksubthres` | `ksubthres` | `f64 = 0.1` | V | Slope of weak inversion log current versus vgs: `exp((vgst - subshift) / ksubthres)` (`vdmosload.c` 371). | default | none |
| `tksubthres1` | `tksubthres1` | `f64 = 0.0` | 1/K | Linear temperature coefficient of ksubthres. | default | none |
| `tksubthres2` | `tksubthres2` | `f64 = 0.0` | 1/K^2 | Quadratic temperature coefficient of ksubthres. | default | none |
| `bv` | `bv` | `Option<f64>` | V | Vds breakdown voltage. | option | none |
| `ibv` | `ibv` | `f64 = 1e-10` | A | Current at Vds=bv. | default | none |
| `nbv` | `nbv` | `f64 = 1.0` | — | Vds breakdown emission coefficient. | default | none |
| `rds` | `rds` | `Option<f64>` | Ω | Drain-source shunt resistance. | option | none |
| `rb` | `rb` | `f64 = 0.0` | Ω | Body diode ohmic resistance. | default | none |
| `n` | `n` | `f64 = 1.0` | — | Body diode emission coefficient. | default | none |
| `tt` | `tt` | `f64 = 0.0` | s | Body diode transit time. | default | none |
| `eg` | `eg` | `f64 = 1.11` | eV | Body diode activation energy for temperature effect on Is. | default | none |
| `xti` | `xti` | `f64 = 3.0` | — | Body diode saturation current temperature exponent. | default | none |
| `is` | `is` | `f64 = 1e-14` | A | Body diode saturation current. | default | none |
| `vj` | `vj` | `f64 = 0.8` | V | Body diode junction potential. | default | none |
| `vp` | `vp` | `Option<f64>` | — | Soft reverse recovery parameter: a pure number, read as `(1 - vp) / tt` (`vdmosload.c` 1040-1049). | option | none |
| `cjo` | `cjo` | `f64 = 5e-10` | F | Zero-bias body diode junction capacitance. | default | none |
| `mj` | `m` | `f64 = 0.5` | — | Body diode grading coefficient. | default | none |
| `fc` | `fc` | `f64 = 0.5` | — | Body diode coefficient for forward-bias depletion capacitance formula. | default | none |
| `cgdmin` | `cgdmin` | `f64 = 2e-11` | F | Minimum non-linear G-D capacitance. | default | none |
| `cgdmax` | `cgdmax` | `f64 = 2e-09` | F | Maximum non-linear G-D capacitance. | default | none |
| `a` | `a` | `f64 = 1.0` | 1/V | Non-linear Cgd capacitance parameter: `tanh(a vgd)`, `atan(a vgd)` (`devsup.c` 661-663). | default | none |
| `cgs` | `cgs` | `f64 = 1.4e-09` | F | Gate-source capacitance. | default | none |
| `rthjc` | `rthjc` | `Option<f64>` | K/W | Self-heating thermal resistance, junction-to-case. | option | none |
| `rthca` | `rthca` | `f64 = 23.0` | K/W | Self-heating thermal resistance, case-to-ambient. | default | none |
| `cthj` | `cthj` | `f64 = 1e-05` | J/K | Self-heating thermal capacitance. | default | none |
| `vgs_max` | `vgs_max` | `f64 = 1e99` | V | Maximum voltage G-S branch. | default | none |
| `vgd_max` | `vgd_max` | `f64 = 1e99` | V | Maximum voltage G-D branch. | default | none |
| `vds_max` | `vds_max` | `f64 = 1e99` | V | Maximum voltage D-S branch. | default | none |
| `vgsr_max` | `vgsr_max` | `Option<f64>` | V | Maximum voltage G-S branch. | option | none |
| `vgdr_max` | `vgdr_max` | `Option<f64>` | V | Maximum voltage G-D branch. | option | none |
| `pd_max` | `pd_max` | `Option<f64>` | W | Maximum device power dissipation. | option | none |
| `id_max` | `id_max` | `Option<f64>` | A | Maximum drain/source current. | option | none |
| `idr_max` | `idr_max` | `Option<f64>` | A | Maximum drain/source reverse current. | option | none |
| `te_max` | `te_max` | `Option<f64>` | °C | Maximum temperature: compared with the case temperature in °C (`vdmossoachk.c` 195-199). | option | none |
| `rth_ext` | `rth_ext` | `Option<f64>` | K/W | Thermal resistance case to ambient, incl. heat sink. | option: left out, ngspice sets it to `rthca` (`vdmosset.c` 208-209) and reads it in no equation and no check | none |
| `derating` | `derating` | `Option<f64>` | W/K | Thermal derating for power. | option | none |

## `VdmosSelfHeating(d, g, s, tj, tcase)`

The same params as `Vdmos` (the table above, row for row); the module exists because a carrier port is never optional (design 3.1 rule 4). It computes the temperature from `device_kelvin(...) + potential(tj)` and gives the dissipated power to `tj`; `rthjc`, `rthca`, `cthj`, `rth_ext`, `derating` are the thermal network of the model and are read by this module only.

## Ngspice parameters with no param

| ngspice | Device | Row of design section 3.9 |
| --- | --- | --- |
| `ic` (the vector of initial conditions) | mos1 | `ic-vector`: the scalar params `icvds`, `icvgs`, `icvbs` |
| `nmos`, `pmos` | mos1 | `type-keyword`: the param `polarity` |
| `sens_*` | mos1 | `sens` |
| `ic` (the vector of initial conditions) | mos2 | `ic-vector`: the scalar params `icvds`, `icvgs`, `icvbs` |
| `nmos`, `pmos` | mos2 | `type-keyword`: the param `polarity` |
| `sens_*` | mos2 | `sens` |
| `ic` (the vector of initial conditions) | mos3 | `ic-vector`: the scalar params `icvds`, `icvgs`, `icvbs` |
| `nmos`, `pmos` | mos3 | `type-keyword`: the param `polarity` |
| `sens_*` | mos3 | `sens` |
| `ic` (the vector of initial conditions) | mos6 | `ic-vector`: the scalar params `icvds`, `icvgs`, `icvbs` |
| `nmos`, `pmos` | mos6 | `type-keyword`: the param `polarity` |
| `sens_*` | mos6 | `sens` |
| `ic` (the vector of initial conditions) | mos9 | `ic-vector`: the scalar params `icvds`, `icvgs`, `icvbs` |
| `nmos`, `pmos` | mos9 | `type-keyword`: the param `polarity` |
| `sens_*` | mos9 | `sens` |
| `ic` (the vector of initial conditions) | vdmos | `ic-vector`: the scalar params `icvds`, `icvgs` |
| `vdmosn`, `vdmosp`, `vdmos` (and `nchan`, `pchan`, rewritten by `inpcom.c` 8661-8682) | vdmos | `type-keyword`: the param `polarity` |
| `thermal` | vdmos | `thermal-flag`: the `...SelfHeating` module |
| `sens_*` | vdmos | `sens` |

## Decisions taken

1. **A real whose default is a constant and whose given-ness the setup does not read is `f64 = default`** (design 3.4 rule 1). **A real whose "given" flag the setup reads, whose default ngspice computes, or that has no default is `Option<f64>`** (rules 2 to 4): ngspice's `kp` is computed from `u0` and `tox` when it is not given, so its default of 2e-5 is not a default; the model task narrows an `Option` to `f64` where the read changes no value, and writes that in its notes.
2. **Selectors and counts are `i32`** (design 3.3); flags are `bool`. `tpg` and `nlev` have no `where`: ngspice computes with any integer and raises no error for either (ruling 2026-12-22; `mos1temp.c` 84-88; the `switch` on `nlev` of `mos1noi.c` 156 has no `default`).
3. **`polarity`** is the enum of ngspice's type keywords, default the first (the n-type); for `Mos1` to `Mos9` the model card always names one (`nmos`, `pmos`; spec 22.13 rule 9); `Vdmos` takes the n-type when the card names none (`vdmosset.c` 31-32), as the default does.
4. **`tnom`** is `f64 = 27.0` degrees Celsius, ngspice's built-in nominal temperature (design 3.4 rule 6); `temp` and `dtemp` are as in the passive page (design 3.7 rule 1); `m` is `Option<f64>`, left out `multiplicity()`, else 1 (rule 4).
5. **`ic` and its vectors** are the scalar params `icvds`, `icvgs`, `icvbs` of the table: given, the branch is held at the value in the operating point of a transient (section 16 H7).
6. **The `where` column is `none` where ngspice's setup and temperature functions return no error for the parameter**; the model task adds the `where`s of the errors it finds when it reads the setup (design 3.5 rule 1) and lists them in its notes.
7. **Units** come from ngspice's manual and the load function: where ngspice's parameter table gives no description, the row says so and the unit is the one the quantity has in the equation that reads it.
8. **`Vdmos` has the model `m` renamed `mj`** (the body-diode grading) and keeps the instance `m` as the multiplier; its `vdmos`, `vdmosn`, `vdmosp` keywords are the enum `VdmosPolarity`.
9. **Which of `vto`, `kp`, `gamma`, `phi` is computed when left out**, per level (`mos*temp.c`, `mos*set.c`); each is `Option<f64>` and the body computes it in ngspice's order. `Mos1`: only when `tox` is given and non-zero (`mos1temp.c` 61): then `kp = u0 cox 1e-4` (`u0` 600 left out) and, when `nsub` is given and above 1.45e10 cm^-3 (ngspice writes `nsub*1e6 > 1.45e16`, the doping in m^-3; `mos1temp.c` 74), `phi` from `nsub`, `gamma` from `nsub` and `cox`, `vto` from `phi`, `gamma`, `nss`, `tpg`; with `tox` left out or 0 none is computed and `kp` is 2e-5. `Mos6`: the same, but its transconductance is `kc = 0.5 u0 cox 1e-4` (default 5e-5), and it has no `kp`. `Mos2`, `Mos3`, `Mos9`: `tox` is 1e-7 left out (`mos2temp.c` 62, `mos3set.c` 133, `mos9set.c` 133), so `kp` is always computed from `u0` (600 left out) and `phi`, `gamma`, `vto` from `nsub` when it is given (above 1.45e10 cm^-3 in `Mos2`, `mos2temp.c` 74; above the intrinsic density at `tnom`, `1.45e10 cm^-3` scaled by `nifact`, in `Mos3` and `Mos9`, `mos3temp.c` 51-54 and 70, `mos9temp.c` 52-55 and 71). A doping at or below that bound is refused ("Nsub < Ni"): the `where` of `nsub` (`Mos1`, `Mos2`, `Mos6`) or of `tnom` (`Mos3`, `Mos9`).
10. **The model's `ps` of level 6 is `ps_sat`** and the instance `ps` is the source perimeter (design 3.2 rule 2): both are params, two rows of the table; `as` is `as_`.
11. **`l` and `w` are `Option<f64>`**: left out they are ngspice's built-in `defl` and `defw` (100 µm), written in the body (design 3.4 rule 6); `ad` and `as_` are `Option<f64>`, left out 0.
12. **The Meyer capacitances and the bulk junctions** are shared functions of the family (T68); `mjsw` and `cjsw` follow the table.
13. **`xd`, `alpha` and `input_delta` of `Mos3` and `Mos9` are not settable**: `mos3.c` 150-154 and `mos9.c` 151-155 list them, but `mos3mpar.c` and `mos9mpar.c` have no case for them (`default: return(E_BADPARM)`, `mos3mpar.c` 202-203, `mos9mpar.c` 194-195), so a card that sets one fails (`inpgmod.c` 148-150). Each is an `Option<f64>` with the `where` `x.is_none()`, so the module refuses it as ngspice does.

# Appendix I. The SPICE model library

This appendix is normative. It is the catalogue of record of `std::spice` (§22.13): every namespace, constant, function and module of the library, each module with its ports and each param with its type, default, `where` condition and meaning. It is generated from the library's sources (`crates/piperine-language/std/spice/`) by the test `spice::skeleton::appendix_i_is_fresh`, which fails when this page and the sources differ; to change a row, change the source and generate the page again with `PIPERINE_WRITE_APPENDIX_I=1`.

## I.1 `std::spice`

The SPICE model library (§22.13): the devices of ngspice-47 as ordinary MSL modules, one namespace per kind of device, and the shared namespaces `constants` and `temperature`. No item of `std::spice` is in the prelude: a design names the path (`use std::spice::passive::Resistor;`), which is also what reads the namespace's file (§3.6.2).

| Constant | Type | Value | Meaning |
| --- | --- | --- | --- |
| `NGSPICE_VERSION` | `str` | `"ngspice-47"` | The version of ngspice the library is written from and the parity targets run against. |

## I.2 `std::spice::constants`

ngspice-47's physical constants (`src/include/ngspice/const.h`, `src/main.c`), with ngspice's digits: they differ from `std::constants` in the last places, and a thermal voltage computed from these is ngspice's. The constants of the library are the ones of ngspice's digits; the other constants a model uses (`PI`, `CELSIUS_TO_KELVIN`, ...) are `std`'s, and no name is in both: `use std::spice::constants::CHARGE;`.

| Constant | Type | Value | Meaning |
| --- | --- | --- | --- |
| `CHARGE` | `f64` | `1.6021766208e-19` | The electron charge, C (`CHARGE`). |
| `BOLTZMANN` | `f64` | `1.38064852e-23` | Boltzmann's constant, J/K (`CONSTboltz`). |
| `PLANCK` | `f64` | `6.626070040e-34` | Planck's constant, J s (`CONSTplanck`). |
| `VACUUM_PERMEABILITY` | `f64` | `4.0 * PI * 1e-7` | The permeability of vacuum, H/m (`CONSTmuZero`). |
| `VACUUM_PERMITTIVITY` | `f64` | `1.0 / (VACUUM_PERMEABILITY * SPEED_OF_LIGHT * SPEED_OF_LIGHT)` | The permittivity of vacuum, F/m (`CONSTepsZero`). |
| `SILICON_DIOXIDE_RELATIVE_PERMITTIVITY` | `f64` | `3.9` | The relative permittivity of silicon dioxide (`CONSTepsrSiO2`). |
| `SILICON_DIOXIDE_PERMITTIVITY` | `f64` | `SILICON_DIOXIDE_RELATIVE_PERMITTIVITY * VACUUM_PERMITTIVITY` | The permittivity of silicon dioxide, F/m (`CONSTepsSiO2`). |
| `REFERENCE_TEMPERATURE` | `f64` | `27.0 + CELSIUS_TO_KELVIN` | 27 degrees Celsius in kelvin, ngspice's default temperature (`REFTEMP`). |
| `BOLTZMANN_OVER_CHARGE` | `f64` | `BOLTZMANN / CHARGE` | Boltzmann's constant over the electron charge, V/K (`CONSTKoverQ`). |
| `VT0` | `f64` | `BOLTZMANN * REFERENCE_TEMPERATURE / CHARGE` | The thermal voltage at the reference temperature, V (`CONSTvt0`). |

## I.3 `std::spice::temperature`

The instance temperature of a device of `std::spice`, by ngspice's rule (§22.13 rule 10). A model that reads a temperature calls `device_kelvin` and never `temperature()`.

| Function | Meaning |
| --- | --- |
| `fn device_kelvin(temp: Option<f64>, dtemp: f64) -> f64` | The temperature of a device instance, kelvin. `temp` (degrees Celsius), when given, is the temperature and `dtemp` is not used; else it is the run's temperature (27 degrees Celsius when the run sets none) plus `dtemp`, kelvin. |

## I.4 `std::spice::multiplicity`

The multiplicity of the devices of `std::spice` that implement `InstanceMultiplicity` (§8.5.6, §22.13 rule 11).

| Function | Meaning |
| --- | --- |
| `fn parallel_count(m: Option<f64>) -> f64` | The number of copies of a device in parallel: its `m` param, else the run's `multiplicity()`, else `DEFAULT_MULTIPLICITY`. |

## I.5 `std::spice::junction`

The functions every junction of `std::spice` shares: the temperature laws of the junction potential, the capacitance and the saturation current, the depletion charge with its linearization above `fc`, the critical voltage, the breakdown matching and `limitlog`. Each is a pure function that restates lines of ngspice's `diotemp.c`, `bjttemp.c` or `devsup.c` in their order; a device passes its own parameters. The one `limit` form of a junction, `pnjlim`, is `std`'s.

| Constant | Type | Value | Meaning |
| --- | --- | --- | --- |
| `RELATIVE_TOLERANCE` | `f64` | `1e-3` | ngspice's default relative tolerance of the simulator (`RELTOL`, 1e-3): the tolerance of the breakdown matching of `diotemp.c` is `ckt->CKTreltol` times the breakdown current. |

| Function | Meaning |
| --- | --- |
| `fn thermal_voltage(kelvin: f64) -> f64` | The thermal voltage `k T / q` at `kelvin` [V] (`CONSTKoverQ * Temp`). From ngspice-47 `src/spicelib/devices/dio/diotemp.c`; see `std/spice/NOTICE`. |
| `fn band_gap_energy(activation: f64, first: f64, second: f64, kelvin: f64) -> f64` | The band-gap energy at `kelvin` [eV]: `activation - first * T^2 / (T + second)`. ngspice's silicon law (`tlev` 0 and 1 of a diode, every temperature law of the bipolar transistor) is `activation = 1.16`, `first = 7.02e-4`, `second = 1108`; the law `tlev` 2 of a diode takes the model's `eg`, `gap1` and `gap2`. From ngspice-47 `src/spicelib/devices/dio/diotemp.c`, `src/spicelib/devices/bjt/bjttemp.c`; see `std/spice/NOTICE`. |
| `fn built_in_potential_shift(kelvin: f64, band_gap: f64) -> f64` | The shift of the built-in potential at `kelvin` for a band gap of `band_gap` [V]: `pbfact` of `diotemp.c`, with the constant 1.1150877 of ngspice (the band gap of silicon at 300 K in its law). From ngspice-47 `src/spicelib/devices/dio/diotemp.c`, `src/spicelib/devices/bjt/bjttemp.c`; see `std/spice/NOTICE`. |
| `fn reference_potential(potential: f64, nominal: f64, nominal_gap: f64) -> f64` | The potential of the junction at the reference temperature, from the one given at `nominal` kelvin: `pbo` of `diotemp.c`. From ngspice-47 `src/spicelib/devices/dio/diotemp.c`; see `std/spice/NOTICE`. |
| `fn potential_at_temperature(potential: f64, nominal: f64, kelvin: f64, nominal_gap: f64, gap: f64) -> f64` | The junction potential at `kelvin` by the law of `tlevc` 0 (`tJctPot`): `pbfact + fact2 * pbo`. From ngspice-47 `src/spicelib/devices/dio/diotemp.c`; see `std/spice/NOTICE`. |
| `fn capacitance_at_temperature(capacitance: f64, grading: f64, potential: f64, nominal: f64, kelvin: f64, nominal_gap: f64, gap: f64) -> f64` | The zero-bias capacitance at `kelvin` by the law of `tlevc` 0 (`tJctCap`): the value at `nominal` is first brought to the reference temperature through the grading coefficient and the potential, then to `kelvin`. The factor 400e-6 is ngspice's (4e-4 in `bjttemp.c`). From ngspice-47 `src/spicelib/devices/dio/diotemp.c`, `src/spicelib/devices/bjt/bjttemp.c`; see `std/spice/NOTICE`. |
| `fn linear_potential(potential: f64, coefficient: f64, kelvin: f64) -> f64` | The junction potential at `kelvin` by the law of `tlevc` 1: linear in the distance from the reference temperature. From ngspice-47 `src/spicelib/devices/dio/diotemp.c`; see `std/spice/NOTICE`. |
| `fn linear_capacitance(capacitance: f64, coefficient: f64, kelvin: f64) -> f64` | The zero-bias capacitance at `kelvin` by the law of `tlevc` 1. From ngspice-47 `src/spicelib/devices/dio/diotemp.c`; see `std/spice/NOTICE`. |
| `fn saturation_factor_linear(kelvin: f64, nominal: f64, activation: f64, emission: f64, exponent: f64) -> f64` | The factor of a saturation current from `nominal` to `kelvin` by the law of `tlev` 0 and 1: `exp(arg1 + arg2)` with `arg1 = (T / Tn - 1) * activation / (emission * vt)` and `arg2 = exponent / emission * ln(T / Tn)`. From ngspice-47 `src/spicelib/devices/dio/diotemp.c`; see `std/spice/NOTICE`. |
| `fn saturation_factor_band_gap(kelvin: f64, nominal: f64, nominal_gap: f64, gap: f64, emission: f64, exponent: f64) -> f64` | The factor of a saturation current from `nominal` to `kelvin` by the law of `tlev` 2: `exp(arg0 - arg1 + arg2)` with the band gaps `nominal_gap` and `gap` in place of the activation energy. The tunnelling currents pass their gaps multiplied by `keg`. From ngspice-47 `src/spicelib/devices/dio/diotemp.c`; see `std/spice/NOTICE`. |
| `fn critical_voltage(emission_voltage: f64, saturation_current: f64) -> f64` | The critical voltage of a junction, from its emission voltage `emission_voltage` (`n * vt`) and its saturation current: `vte * ln(vte / (sqrt(2) * is))`, the first iterate of the limiting and the seed of `limit`. From ngspice-47 `src/spicelib/devices/dio/diotemp.c`; see `std/spice/NOTICE`. |
| `fn depletion_charge(voltage: f64, capacitance: f64, potential: f64, grading: f64, coefficient: f64) -> f64` | The depletion charge of a junction at `voltage`: `czero * pot * (1 - arg^(1 - m)) / (1 - m)` below `coefficient * pot`, and its linearization above it, `czero * f1 + czero / f2 * (f3 * (v - fc pot) + m / (2 pot) * (v^2 - (fc pot)^2))`. From ngspice-47 `src/spicelib/devices/dio/diotemp.c`, `src/spicelib/devices/dio/dioload.c`; see `std/spice/NOTICE`. |
| `fn depletion_capacitance(voltage: f64, capacitance: f64, potential: f64, grading: f64, coefficient: f64) -> f64` | The depletion capacitance at `voltage`: `czero * arg^(-m)` below `coefficient * pot`, and `czero / f2 * (f3 + m v / pot)` above. From ngspice-47 `src/spicelib/devices/dio/diotemp.c`, `src/spicelib/devices/dio/dioload.c`; see `std/spice/NOTICE`. |
| `fn matched_breakdown_voltage(breakdown: f64, current: f64, saturation: f64, thermal: f64, emission: f64) -> f64` | The breakdown voltage a diode's reverse exponential must have for its current to meet the forward one at `current` (`ibv`): the 25-step fixed-point iteration of `diotemp.c`, stopped when the current is within `RELATIVE_TOLERANCE` of `current`. `breakdown` is the breakdown voltage at the device's temperature, `saturation` the total saturation current, `thermal` the thermal voltage and `emission` the breakdown emission coefficient. When `current` is below `saturation * breakdown / thermal` the two regions cannot be matched and `breakdown` itself is returned, as ngspice does. From ngspice-47 `src/spicelib/devices/dio/diotemp.c`; see `std/spice/NOTICE`. |
| `fn limitlog(new: f64, old: f64, tolerance: f64) -> f64` | The logarithmic damping of a temperature rise: beyond `tolerance` from `old`, `new` is brought back by the base-10 logarithm of how far it went (`DEVlimitlog`); a NaN on either side gives 0. `limitlog(x, x, t) == x`, as `limit` asks. From ngspice-47 `src/spicelib/devices/devsup.c`; see `std/spice/NOTICE`. |

## I.6 `std::spice::passive`

The SPICE passive: resistors, capacitors, inductors and the mutual inductor (ngspice R, C, L, K). The capacitors and the inductors are delivered.

## I.7 `std::spice::passive::capacitor`

The capacitors of ngspice (`C`): a capacitor by its value and a capacitor by its geometry.

### `Capacitor`

A capacitor by its value: the branch current of one copy is the derivative of the capacitance times the voltage, and `m` copies stand in parallel. Given `ic`, the branch is held at it in the operating point of a transient and released at the first step (§16 H7). From ngspice-47 `src/spicelib/devices/cap/capload.c, src/spicelib/devices/cap/capparam.c, src/spicelib/devices/cap/capsetup.c, src/spicelib/devices/cap/capsoachk.c, src/spicelib/devices/cap/captemp.c`; see `std/spice/NOTICE`.

| Port | Type |
| --- | --- |
| `p` | `Electrical` |
| `n` | `Electrical` |

| Param | Type | Default | Where | Meaning |
| --- | --- | --- | --- | --- |
| `c` | `f64` | required | — | Capacitance at `tnom` [F] (ngspice: `capacitance`, `cap`, `c`). |
| `ic` | `Option<f64>` | required | — | Initial voltage [V]: given, the branch is held at it in the operating point of a transient. |
| `temp` | `Option<f64>` | required | — | Temperature of this instance [°C]. |
| `dtemp` | `f64` | `0.0` | — | Added to the run's temperature when `temp` is not given [K]. |
| `m` | `Option<f64>` | required | — | Parallel multiplier. |
| `scale` | `f64` | `1.0` | — | Multiplies the capacitance. |
| `tc1` | `f64` | `0.0` | — | First-order temperature coefficient [1/K]. |
| `tc2` | `f64` | `0.0` | — | Second-order temperature coefficient [1/K²]. |
| `tnom` | `f64` | `27.0` | — | Temperature at which `c` holds [°C]. |
| `bv_max` | `Option<f64>` | required | — | Safe-operating-area limit of the branch voltage [V]; exceeded, a warning record is written. |

### `SemiconductorCapacitor`

A capacitor by its geometry: `c`, when given, is the capacitance; else it is `cj` over the area plus `cjsw` over the perimeter, each with the width and the length corrected by `narrow` and `short` (`del` gives both, doubled, when they are not given). `cj`, left out, is the permittivity of the insulator (`di` times that of vacuum, or the oxide's) over `thick`. From ngspice-47 `src/spicelib/devices/cap/capload.c, src/spicelib/devices/cap/capparam.c, src/spicelib/devices/cap/capsetup.c, src/spicelib/devices/cap/capsoachk.c, src/spicelib/devices/cap/captemp.c`; see `std/spice/NOTICE`.

| Port | Type |
| --- | --- |
| `p` | `Electrical` |
| `n` | `Electrical` |

| Param | Type | Default | Where | Meaning |
| --- | --- | --- | --- | --- |
| `c` | `Option<f64>` | required | — | Capacitance at `tnom` [F]; given, the geometry is not used (ngspice: `capacitance`, `cap`, `c`). |
| `cj` | `Option<f64>` | required | — | Bottom capacitance per area [F/m²] (ngspice: `cj`, `cox`); left out, from `di` and `thick`, else 0. |
| `cjsw` | `f64` | `0.0` | — | Sidewall capacitance per length [F/m] (ngspice: `cjsw`, `capsw`). |
| `l` | `f64` | `0.0` | — | Drawn length [m] (ngspice: instance `l`, model `defl`). |
| `w` | `f64` | `10u` | — | Drawn width [m] (ngspice: instance `w`, model `defw`). |
| `narrow` | `Option<f64>` | required | — | Width correction [m]: the effective width is `w - narrow`; left out it is `2 del`. |
| `short` | `Option<f64>` | required | — | Length correction [m]: the effective length is `l - short`; left out it is `2 del`. |
| `del` | `f64` | `0.0` | — | Length and width correction [m]: the default of `narrow` and `short` is twice it. |
| `di` | `Option<f64>` | required | — | Relative dielectric constant of the insulator, with `thick`. |
| `thick` | `f64` | `0.0` | — | Insulator thickness [m]. |
| `ic` | `Option<f64>` | required | — | Initial voltage [V]: given, the branch is held at it in the operating point of a transient. |
| `temp` | `Option<f64>` | required | — | Temperature of this instance [°C]. |
| `dtemp` | `f64` | `0.0` | — | Added to the run's temperature when `temp` is not given [K]. |
| `m` | `Option<f64>` | required | — | Parallel multiplier. |
| `scale` | `f64` | `1.0` | — | Multiplies the capacitance. |
| `tc1` | `f64` | `0.0` | — | First-order temperature coefficient [1/K]. |
| `tc2` | `f64` | `0.0` | — | Second-order temperature coefficient [1/K²]. |
| `tnom` | `f64` | `27.0` | — | Temperature at which the capacitance holds [°C]. |
| `bv_max` | `Option<f64>` | required | — | Safe-operating-area limit of the branch voltage [V]; exceeded, a warning record is written. |

## I.8 `std::spice::passive::inductor`

The inductors of ngspice (`L`) and their coupling (`K`): an inductor by its value, an inductor by its coil geometry and the mutual inductor.

### struct `LinkedCurrent`

The potential of a `FluxLink`: `sqrt(l)` times the branch current of an inductor.

| Field | Type | Meaning |
| --- | --- | --- |

### struct `CoupledFlux`

The flow into a `FluxLink`: what the mutual inductors push, `sqrt(l)` times which is the coupled flux.

| Field | Type | Meaning |
| --- | --- | --- |

### `Inductor`

An inductor by its value: the voltage of the branch is the derivative of the flux, `l / m` times the current plus the flux coupled in through `link`. Given `ic`, the branch current is held at it in the operating point of a transient and released at the first step (§16 H7). From ngspice-47 `src/spicelib/devices/ind/indload.c, src/spicelib/devices/ind/indparam.c, src/spicelib/devices/ind/indsetup.c, src/spicelib/devices/ind/indtemp.c, src/spicelib/devices/ind/mutparam.c, src/spicelib/devices/ind/muttemp.c`; see `std/spice/NOTICE`.

| Port | Type |
| --- | --- |
| `p` | `Electrical` |
| `n` | `Electrical` |

| Param | Type | Default | Where | Meaning |
| --- | --- | --- | --- | --- |
| `l` | `f64` | required | — | Inductance at `tnom` [H] (ngspice: `inductance`, `ind`). |
| `ic` | `Option<f64>` | required | — | Initial current [A]: given, the branch is held at it in the operating point of a transient. |
| `temp` | `Option<f64>` | required | — | Temperature of this instance [°C]. |
| `dtemp` | `f64` | `0.0` | — | Added to the run's temperature when `temp` is not given [K]. |
| `m` | `Option<f64>` | required | — | Parallel multiplier: the branch is the inductance over `m`. |
| `scale` | `f64` | `1.0` | — | Multiplies the inductance. |
| `tc1` | `f64` | `0.0` | — | First-order temperature coefficient [1/K]. |
| `tc2` | `f64` | `0.0` | — | Second-order temperature coefficient [1/K²]. |
| `tnom` | `f64` | `27.0` | — | Temperature at which `l` holds [°C]. |

### `GeometricInductor`

An inductor by its coil geometry: `l`, when given, is the inductance; else it is `nt²` times the inductance of one turn of the solenoid (`mu`, `csect` or `dia`, `length`, with Nagaoka's coefficient). The rest is as `Inductor`. From ngspice-47 `src/spicelib/devices/ind/indload.c, src/spicelib/devices/ind/indparam.c, src/spicelib/devices/ind/indsetup.c, src/spicelib/devices/ind/indtemp.c, src/spicelib/devices/ind/mutparam.c, src/spicelib/devices/ind/muttemp.c`; see `std/spice/NOTICE`.

| Port | Type |
| --- | --- |
| `p` | `Electrical` |
| `n` | `Electrical` |

| Param | Type | Default | Where | Meaning |
| --- | --- | --- | --- | --- |
| `l` | `Option<f64>` | required | — | Inductance at `tnom` [H]; given, the geometry is not used (ngspice: `inductance`, `ind`). |
| `nt` | `Option<f64>` | required | — | Number of turns (ngspice: `nt`, instance and model); left out, 0. |
| `mu` | `f64` | `1.0` | — | Relative permeability of the core. |
| `csect` | `f64` | `0.0` | — | Cross section [m²]; left out while `dia` is given, `π dia² / 4`. |
| `dia` | `Option<f64>` | required | — | Coil diameter [m]; it takes preference over `csect`. |
| `length` | `f64` | `0.0` | — | Coil length [m]; the one-turn inductance is 0 when it is not positive. |
| `ic` | `Option<f64>` | required | — | Initial current [A]: given, the branch is held at it in the operating point of a transient. |
| `temp` | `Option<f64>` | required | — | Temperature of this instance [°C]. |
| `dtemp` | `f64` | `0.0` | — | Added to the run's temperature when `temp` is not given [K]. |
| `m` | `Option<f64>` | required | — | Parallel multiplier: the branch is the inductance over `m`. |
| `scale` | `f64` | `1.0` | — | Multiplies the inductance. |
| `tc1` | `f64` | `0.0` | — | First-order temperature coefficient [1/K]. |
| `tc2` | `f64` | `0.0` | — | Second-order temperature coefficient [1/K²]. |
| `tnom` | `f64` | `27.0` | — | Temperature at which the inductance holds [°C]. |

### `MutualInductor`

A coupling between two inductors, the `link` nodes `a` and `b`: the mutual inductance is `k sqrt(l1 l2)`, which each inductor sees as `k` times the other's `sqrt(l) i` pushed into its own link. From ngspice-47 `src/spicelib/devices/ind/indload.c, src/spicelib/devices/ind/indparam.c, src/spicelib/devices/ind/indsetup.c, src/spicelib/devices/ind/indtemp.c, src/spicelib/devices/ind/mutparam.c, src/spicelib/devices/ind/muttemp.c`; see `std/spice/NOTICE`.

| Port | Type |
| --- | --- |
| `a` | `FluxLink` |
| `b` | `FluxLink` |

| Param | Type | Default | Where | Meaning |
| --- | --- | --- | --- | --- |
| `k` | `f64` | required | `k.abs() <= 1.0` | Coupling coefficient (ngspice: `k`, `coefficient`). |

## I.9 `std::spice::source`

The SPICE source: independent and behavioural sources and their waveforms (V, I, B). The independent sources are delivered.

## I.10 `std::spice::source::voltage_source`

The independent voltage source of ngspice (`V`).

### `VoltageSource<W: Waveform + Fn() -> f64 = no_waveform>`

An independent voltage source. In the operating point and a DC sweep it forces `dc` scaled by source stepping when `dc` is given; in every other case it forces the `waveform` value (its value at time 0 in the operating point of a transient), else `dc`, else 0. The small-signal stimulus is `acmag` at the angle `acphase` (degrees); `acmag`, left out while `acphase` is given, is 1. From ngspice-47 `src/spicelib/devices/vsrc/vsrcacld.c, src/spicelib/devices/vsrc/vsrcload.c, src/spicelib/devices/vsrc/vsrcpar.c, src/spicelib/devices/vsrc/vsrctemp.c`; see `std/spice/NOTICE`.

| Port | Type |
| --- | --- |
| `p` | `Electrical` |
| `n` | `Electrical` |

| Param | Type | Default | Where | Meaning |
| --- | --- | --- | --- | --- |
| `waveform` | `W` | `no_waveform {}` | — | The transient waveform: a template of `pulse`, `sine`, …, placed in `analog`; left out, `no_waveform`, none. |
| `dc` | `Option<f64>` | required | — | DC value [V] of the operating point and the DC sweep, scaled by source stepping; left out, the waveform's value at time 0, else 0. In a transient the waveform replaces it: the `DC` an ngspice card writes beside `TRNOISE` or `TRRANDOM` is added to those waveforms, so a translation gives it as the `dc` of `transient_noise` or `transient_random`, not as this param, which a transient drops. |
| `acmag` | `Option<f64>` | required | — | Small-signal magnitude [V] (ngspice: `acmag`, `ac`); left out while `acphase` is given, 1; left out with neither, 0. |
| `acphase` | `Option<f64>` | required | — | Small-signal phase [degrees] (ngspice: `acphase`, `ac`); left out, 0. |

## I.11 `std::spice::source::current_source`

The independent current source of ngspice (`I`).

### `CurrentSource<W: Waveform + Fn() -> f64 = no_waveform>`

An independent current source; the current flows from `p` through the source to `n`. The value is as the voltage source's (`dc` scaled by source stepping in the operating point and the DC sweep, else the `waveform` value, else `dc` scaled), and `m` scales the DC, transient and small-signal values. From ngspice-47 `src/spicelib/devices/isrc/isrcacld.c, src/spicelib/devices/isrc/isrcload.c, src/spicelib/devices/isrc/isrcpar.c, src/spicelib/devices/isrc/isrctemp.c`; see `std/spice/NOTICE`.

| Port | Type |
| --- | --- |
| `p` | `Electrical` |
| `n` | `Electrical` |

| Param | Type | Default | Where | Meaning |
| --- | --- | --- | --- | --- |
| `waveform` | `W` | `no_waveform {}` | — | The transient waveform: a template of `pulse`, `sine`, …, placed in `analog`; left out, `no_waveform`, none. |
| `dc` | `Option<f64>` | required | — | DC value [A] of the operating point and the DC sweep, scaled by source stepping; left out, the waveform's value at time 0, else 0. In a transient the waveform replaces it: the `DC` an ngspice card writes beside `TRNOISE` or `TRRANDOM` is added to those waveforms, so a translation gives it as the `dc` of `transient_noise` or `transient_random`, not as this param, which a transient drops. |
| `acmag` | `Option<f64>` | required | — | Small-signal magnitude [A] (ngspice: `acmag`, `ac`); left out while `acphase` is given, 1; left out with neither, 0. |
| `acphase` | `Option<f64>` | required | — | Small-signal phase [degrees] (ngspice: `acphase`, `ac`); left out, 0. |
| `m` | `Option<f64>` | required | — | Parallel multiplier; left out, `multiplicity()`, else 1. |

## I.12 `std::spice::source::waveform`

The waveforms of the independent sources of ngspice (`PULSE`, `SIN`, `EXP`, `PWL`, `SFFM`, `AM`, `TRNOISE`, `TRRANDOM`): each a result module that implements `Waveform` and is the `waveform` template of a `VoltageSource` or a `CurrentSource`.

| Constant | Type | Value | Meaning |
| --- | --- | --- | --- |
| `FLICKER_SECTIONS` | `usize` | `24` | The number of first-order sections the 1/f noise of `transient_noise` is a sum of. |
| `FLICKER_MARGIN` | `f64` | `50.0` | How far under the angle of `nfmin` the lowest width of the 1/f noise lies: the lowest width is `2 sin(w/2)` of that angle over this. It bounds the error of the mass below the lowest width (`flicker_end_factor`) by `FLICKER_MARGIN^-2`. |
| `FLICKER_TOP` | `f64` | `400.0` | The highest width of the 1/f noise, in `x = 2 sin(w/2)`, which is at most 2: it bounds the error of the mass above it (`flicker_end_factor`) by `(2 / FLICKER_TOP)^2`. |

| Function | Meaning |
| --- | --- |
| `fn flicker_width(section: f64, lowest: f64, log_step: f64) -> f64` | The width of the Lorentzian of section `section` of the 1/f noise, in the variable `x = 2 sin(w/2)` of the angle `w` per sample: `lowest` times the section number steps of `log_step` in the logarithm. A first-order section of pole `p` has the density `s^2 / (1 - 2 p cos(w) + p^2) = (s^2 / p) / (x^2 + b^2)` with `b = (1 - p) / sqrt(p) = 2 sinh(-ln(p) / 2)`. |
| `fn flicker_lowest(floor: f64) -> f64` | The lowest width of the 1/f noise whose density is held from the angle `floor` per sample (that of `nfmin`) up: `2 sin(floor / 2) / FLICKER_MARGIN`. |
| `fn flicker_log_step(lowest: f64) -> f64` | The step of the widths in the logarithm, from `lowest` to `FLICKER_TOP` in 23 steps. |
| `fn flicker_pole(width: f64) -> f64` | The pole of the section of width `width`: `p = exp(-w)` where `2 sinh(w / 2) = width`. |
| `fn flicker_end_factor(section: f64, exponent: f64, log_step: f64) -> f64` | The factor of the weight of section `section` that carries the widths past the ends of the bank: the lowest section takes the sections `lowest e^(-k log_step)` for every `k >= 1` as well, a geometric sum `1 / (1 - e^(-(2 - exponent) log_step))`; the highest takes those above it, whose Lorentzians are white where `x <= 2`, `1 / (1 - e^(-exponent log_step))`; the others 1. So the bank is the whole infinite sum of `flicker_deviation`, the ends lumped: the mass below moved up to the lowest width is off by at most `(lowest / x)^2` of itself, at most `FLICKER_MARGIN^-(4 - exponent)` of the density from the angle of `nfmin` up; the mass above, by at most `(x / FLICKER_TOP)^2` of itself, at most `(2 / FLICKER_TOP)^(2 + exponent)`. |
| `fn flicker_deviation(section: f64, lowest: f64, log_step: f64, exponent: f64, amplitude: f64) -> f64` | The deviation of the white sequence that drives section `section`, of width `flicker_width(section, lowest, log_step)`. The target is Kasdin's discrete density `amplitude^2 / \|2 sin(w/2)\|^exponent = amplitude^2 x^-exponent`; sections of the weights `c = K b^(2 - exponent) log_step` in the Lorentzians `c / (x^2 + b^2)`, over every width `b` of the grid, sum to it, `K = amplitude^2 / I` with `I = pi / (2 sin(pi exponent / 2))` the integral of `u^(1 - exponent) / (1 + u^2)` over `u`: the sum is the trapezoid rule of that integral in the logarithm of the width. Its error, by the Poisson summation formula, is the transform of `e^((2 - exponent) v) / (1 + e^(2 v))` at `2 pi / log_step`, at most `2 sin(pi exponent / 2) / sinh(pi^2 / log_step) / (1 - e^(-pi^2 / log_step))` of the density at every `x`. The ends are lumped by `flicker_end_factor`, and `s^2 = c p` of the section. No fitting. |
| `fn flicker_density(angle: f64, floor: f64, exponent: f64, amplitude: f64) -> f64` | The density of the sum of the sections at the angle `angle` per sample, when the density is held from the angle `floor` (that of `nfmin`) up, from the sections' own poles and deviations: what a long run of `transient_noise` has as its periodogram, per sample. |

### trait `Waveform`

A waveform a `VoltageSource` or a `CurrentSource` places in its `analog` block as its `waveform` template (§22.13 rule 15).

| Constant | Type | Meaning |
| --- | --- | --- |
| `GIVEN` | `bool` | Whether the waveform gives the source's value: `false` only for `no_waveform`, whose source falls back to `dc`. |

| Implemented for | Constants |
| --- | --- |
| `no_waveform` | `GIVEN = false` |
| `pulse` | `GIVEN = true` |
| `sine` | `GIVEN = true` |
| `exponential` | `GIVEN = true` |
| `piecewise_linear<N>` | `GIVEN = true` |
| `frequency_modulated` | `GIVEN = true` |
| `amplitude_modulated` | `GIVEN = true` |
| `transient_random` | `GIVEN = true` |
| `transient_noise` | `GIVEN = true` |

### `no_waveform`

No waveform: the default `waveform` of a source, which then forces `dc`, else 0. Its value is 0. From ngspice-47 `src/frontend/trannoise/1-f-code.c, src/include/ngspice/1-f-code.h, src/maths/misc/randnumb.c, src/spicelib/devices/vsrc/vsrcacct.c, src/spicelib/devices/vsrc/vsrcload.c`; see `std/spice/NOTICE`.

| Port | Type |
| --- | --- |

### `pulse`

A pulse train: `v1` before `td` and between pulses, a linear rise to `v2` over `tr`, `v2` for `pw`, a linear fall over `tf`, repeating every `per`, `np` times. `pw` left out, the pulse does not fall; `per` left out, it does not repeat. Every corner is a time point: `corner` counts the corners passed and the next is scheduled with `at`. From ngspice-47 `src/frontend/trannoise/1-f-code.c, src/include/ngspice/1-f-code.h, src/maths/misc/randnumb.c, src/spicelib/devices/vsrc/vsrcacct.c, src/spicelib/devices/vsrc/vsrcload.c`; see `std/spice/NOTICE`.

| Port | Type |
| --- | --- |

| Param | Type | Default | Where | Meaning |
| --- | --- | --- | --- | --- |
| `v1` | `f64` | required | — | Initial value [V or A] (ngspice: `v1`). |
| `v2` | `f64` | required | — | Pulsed value [V or A] (ngspice: `v2`). |
| `td` | `f64` | `0.0` | — | Delay [s] (ngspice: `td`). |
| `tr` | `f64` | required | `tr > 0.0` | Rise time [s] (ngspice: `tr`; the print step when 0 or left out). |
| `tf` | `f64` | required | `tf > 0.0` | Fall time [s] (ngspice: `tf`; the print step when 0 or left out). |
| `pw` | `Option<f64>` | required | `pw.is_none() \|\| pw.unwrap_or(0.0) >= 0.0` | Pulse width [s] (ngspice: `pw`); left out, the pulse does not fall. |
| `per` | `Option<f64>` | required | `per.is_none() \|\| per.unwrap_or(1.0) > 0.0` | Period [s] (ngspice: `per`); left out, the pulse does not repeat. |
| `np` | `Option<u32>` | required | — | Number of pulses (ngspice: `np`, its seventh position); after them the value is `v1`. |

### `sine`

A damped sine: `vo + va sin(2 pi freq (t - td) + phase) exp(-(t - td) theta)` after `td`, `vo + va sin(phase)` before. `td` is a time point. From ngspice-47 `src/frontend/trannoise/1-f-code.c, src/include/ngspice/1-f-code.h, src/maths/misc/randnumb.c, src/spicelib/devices/vsrc/vsrcacct.c, src/spicelib/devices/vsrc/vsrcload.c`; see `std/spice/NOTICE`.

| Port | Type |
| --- | --- |

| Param | Type | Default | Where | Meaning |
| --- | --- | --- | --- | --- |
| `vo` | `f64` | required | — | Offset [V or A] (ngspice: `vo`). |
| `va` | `f64` | required | — | Amplitude [V or A] (ngspice: `va`). |
| `freq` | `f64` | required | `freq != 0.0` | Frequency [Hz] (ngspice: `freq`; 1 over the stop time when 0 or left out). |
| `td` | `f64` | `0.0` | — | Delay [s] (ngspice: `td`). |
| `theta` | `f64` | `0.0` | — | Damping factor [1/s] (ngspice: `theta`). |
| `phase` | `f64` | `0.0` | — | Phase [degrees] (ngspice: `phase`). |

### `exponential`

A rise and a fall by exponentials: `v1` until `td1`, `v1 + (v2 - v1)(1 - e^(-(t - td1)/tau1))` until `td2`, then that plus `(v1 - v2)(1 - e^(-(t - td2)/tau2))`. `td1` and `td2` are time points. From ngspice-47 `src/frontend/trannoise/1-f-code.c, src/include/ngspice/1-f-code.h, src/maths/misc/randnumb.c, src/spicelib/devices/vsrc/vsrcacct.c, src/spicelib/devices/vsrc/vsrcload.c`; see `std/spice/NOTICE`.

| Port | Type |
| --- | --- |

| Param | Type | Default | Where | Meaning |
| --- | --- | --- | --- | --- |
| `v1` | `f64` | required | — | Initial value [V or A] (ngspice: `v1`). |
| `v2` | `f64` | required | — | Pulsed value [V or A] (ngspice: `v2`). |
| `td1` | `f64` | `0.0` | — | Rise delay [s] (ngspice: `td1`; the print step when 0 or left out). |
| `tau1` | `f64` | required | `tau1 > 0.0` | Rise time constant [s] (ngspice: `tau1`; the print step when 0). |
| `td2` | `f64` | required | `td2 >= td1` | Fall delay [s] (ngspice: `td2`; `td1` plus the print step when 0). |
| `tau2` | `f64` | required | `tau2 > 0.0` | Fall time constant [s] (ngspice: `tau2`; the print step when 0). |

### `piecewise_linear<const N: usize>`

A piecewise-linear waveform: the first value up to the first time, straight lines between the corners, the last value after the last. Given `r`, it repeats from the corner at time `r` of the list; `td` delays the whole. Every corner is a time point: `corner` counts the corners passed, which chooses the line, and the next is scheduled with `at`. From ngspice-47 `src/frontend/trannoise/1-f-code.c, src/include/ngspice/1-f-code.h, src/maths/misc/randnumb.c, src/spicelib/devices/vsrc/vsrcacct.c, src/spicelib/devices/vsrc/vsrcload.c`; see `std/spice/NOTICE`.

| Port | Type |
| --- | --- |

| Param | Type | Default | Where | Meaning |
| --- | --- | --- | --- | --- |
| `points` | `[(f64, f64); N]` | required | `corners_increase(points)` | The corners, time and value (ngspice: the list), the times increasing. |
| `r` | `Option<f64>` | required | `r.is_none() \|\| corners_hold_time(points, r.unwrap_or(0.0))` | Repeat from this time of the list, one of its times but the last (ngspice: `r`); left out, no repeat. |
| `td` | `f64` | `0.0` | — | Delay of the whole list [s] (ngspice: `td`). |

### `frequency_modulated`

A carrier modulated in frequency: `vo + va sin(2 pi fc (t - td) + phasec + mdi sin(2 pi fm (t - td) + phasem))` after `td`, 0 before it. `mdi` is limited to `fc / fm` and not below 0. `td` is a time point. From ngspice-47 `src/frontend/trannoise/1-f-code.c, src/include/ngspice/1-f-code.h, src/maths/misc/randnumb.c, src/spicelib/devices/vsrc/vsrcacct.c, src/spicelib/devices/vsrc/vsrcload.c`; see `std/spice/NOTICE`.

| Port | Type |
| --- | --- |

| Param | Type | Default | Where | Meaning |
| --- | --- | --- | --- | --- |
| `vo` | `f64` | required | — | Offset [V or A] (ngspice: `vo`). |
| `va` | `f64` | required | — | Amplitude [V or A] (ngspice: `va`). |
| `fc` | `f64` | required | — | Carrier frequency [Hz] (ngspice: `fc`; 5 over the stop time when left out). |
| `mdi` | `f64` | `90.0` | — | Modulation index (ngspice: `mdi`). |
| `fm` | `f64` | required | `fm != 0.0` | Signal frequency [Hz] (ngspice: `fm`; 500 over the stop time when 0). |
| `td` | `f64` | `0.0` | — | Delay [s] (ngspice: `td`). |
| `phasem` | `f64` | `0.0` | — | Phase of the signal [degrees] (ngspice: `phasem`). |
| `phasec` | `f64` | `0.0` | — | Phase of the carrier [degrees] (ngspice: `phasec`). |

### `amplitude_modulated`

A carrier modulated in amplitude: `vo + (vmo + vma sin(2 pi fm (t - td) + phasem)) sin(2 pi fc (t - td) + phasec)` after `td`, 0 before it. `td` is a time point. From ngspice-47 `src/frontend/trannoise/1-f-code.c, src/include/ngspice/1-f-code.h, src/maths/misc/randnumb.c, src/spicelib/devices/vsrc/vsrcacct.c, src/spicelib/devices/vsrc/vsrcload.c`; see `std/spice/NOTICE`.

| Port | Type |
| --- | --- |

| Param | Type | Default | Where | Meaning |
| --- | --- | --- | --- | --- |
| `vo` | `f64` | required | — | Offset [V or A] (ngspice: `vo`). |
| `vmo` | `f64` | required | — | Modulation offset [V or A] (ngspice: `vmo`). |
| `vma` | `f64` | `1.0` | — | Modulation amplitude [V or A] (ngspice: `vma`). |
| `fm` | `f64` | required | — | Signal frequency [Hz] (ngspice: `fm`; 5 over the stop time when left out). |
| `fc` | `f64` | required | — | Carrier frequency [Hz] (ngspice: `fc`; 500 over the stop time when left out). |
| `td` | `f64` | `0.0` | — | Delay [s] (ngspice: `td`). |
| `phasem` | `f64` | `0.0` | — | Phase of the signal [degrees] (ngspice: `phasem`). |
| `phasec` | `f64` | `0.0` | — | Phase of the carrier [degrees] (ngspice: `phasec`). |

### `transient_random`

A value held for `ts` and redrawn from a distribution at each step of `ts`, after the delay `td`; before the first draw it is `param2`. A run is reproducible: the generator starts from `seed` (ngspice seeds from the clock). Every draw that changes the value is a time point. From ngspice-47 `src/frontend/trannoise/1-f-code.c, src/include/ngspice/1-f-code.h, src/maths/misc/randnumb.c, src/spicelib/devices/vsrc/vsrcacct.c, src/spicelib/devices/vsrc/vsrcload.c`; see `std/spice/NOTICE`.

| Port | Type |
| --- | --- |

| Param | Type | Default | Where | Meaning |
| --- | --- | --- | --- | --- |
| `kind` | `RandomKind` | required | — | The distribution (ngspice: `type`). |
| `ts` | `f64` | required | `ts > 0.0` | Time step of the draws [s] (ngspice: `ts`). |
| `td` | `f64` | `0.0` | — | Delay [s] (ngspice: `td`). |
| `param1` | `f64` | `1.0` | — | First parameter: the range, the deviation, the mean or the mean count (ngspice: `param1`). |
| `param2` | `f64` | `0.0` | — | Second parameter: the offset, or the mean of the normal (ngspice: `param2`). |
| `seed` | `u64` | `1` | — | Seed of the generator (not an ngspice parameter: ngspice seeds from the clock). |
| `dc` | `f64` | `0.0` | — | A value added to the waveform: the `DC` of the card of ngspice, which adds it to `TRRANDOM` (`vsrcload.c`). |

### `transient_noise`

A noise in time: a white noise of deviation `na`, drawn every `nt` and joined by straight lines, and a random telegraph signal of amplitude `rtsam`, high from a capture to an emission, the waiting times exponential of mean `rtscapt` and `rtsemt`. The value at time 0 is 0. The 1/f part (`nalpha`, `namp`) has Kasdin's density `namp^2 / |2 sin(w/2)|^nalpha` per sample at the angle `w` (ngspice-47's FFTW build mixes real and imaginary parts in the product, `1-f-code.c` lines 77-78, and has more) from the angle of `nfmin` to pi, within a relative 7.7e-4 (`flicker_deviation`, `flicker_end_factor`), made by 24 first-order sections whose Lorentzian widths are spread evenly in the logarithm from `FLICKER_MARGIN` under the angle of `nfmin` to `FLICKER_TOP`, the widths past both ends lumped into the end sections, each section drawn from its stationary state at time 0; under `nfmin` the density is not held (it bends to flat under `nfmin / FLICKER_MARGIN`). A run is reproducible: the generator starts from `seed`. From ngspice-47 `src/frontend/trannoise/1-f-code.c, src/include/ngspice/1-f-code.h, src/maths/misc/randnumb.c, src/spicelib/devices/vsrc/vsrcacct.c, src/spicelib/devices/vsrc/vsrcload.c`; see `std/spice/NOTICE`.

| Port | Type |
| --- | --- |

| Param | Type | Default | Where | Meaning |
| --- | --- | --- | --- | --- |
| `na` | `f64` | required | — | Deviation of the white noise [V or A] (ngspice: `na`). |
| `nt` | `f64` | required | `nt > 0.0` | Time step of the noise samples [s] (ngspice: `nt`). |
| `nalpha` | `Option<f64>` | required | `nalpha.is_none() \|\| (nalpha.unwrap_or(1.0) > 0.0 && nalpha.unwrap_or(1.0) < 2.0)` | Exponent of the 1/f noise (ngspice: `nalpha`), above 0 and below 2; with `namp`, makes the 1/f part. |
| `namp` | `Option<f64>` | required | `namp.is_none() \|\| namp.unwrap_or(1.0) > 0.0` | Amplitude of the 1/f noise [V or A] (ngspice: `namp`), the deviation of the white sequence it filters. |
| `nfmin` | `Option<f64>` | required | `nfmin.is_none() \|\| (nfmin.unwrap_or(1.0) * nt >= 1e-7 && nfmin.unwrap_or(1.0) * nt < 0.5)` | The lowest frequency the 1/f part follows [Hz]; ngspice's noise has no such limit but the length of the run, so the inverse of the run is the value to give; left out, 1/(10^4 nt) per second. From `1e-7 / nt` (a run of 10^7 samples, where the step of the widths in the logarithm is at most 1.05 and the spacing error 3.4e-4) to under `0.5 / nt` (the Nyquist frequency); outside, the bank cannot hold the density and the value is refused. |
| `rtsam` | `Option<f64>` | required | — | Amplitude of the random telegraph signal [V or A] (ngspice: `rtsam`); left out or not positive, none. |
| `rtscapt` | `f64` | `0.0` | — | Mean capture time [s] (ngspice: `rtscapt`). |
| `rtsemt` | `f64` | `0.0` | — | Mean emission time [s] (ngspice: `rtsemt`). |
| `seed` | `u64` | `1` | — | Seed of the generator (not an ngspice parameter: ngspice seeds from the clock). |
| `dc` | `f64` | `0.0` | — | A value added to the waveform: the `DC` of the card of ngspice, which adds it to `TRNOISE` (`vsrcload.c`). |

## I.13 `std::spice::source::behavioral`

The behavioural sources of ngspice (`B`): a voltage or a current that is an expression over the node voltages of the design, the law the source takes as its param `value` and calls over its controls.

### struct `BehavioralEnvironment`

What the law of a behavioural source may read besides its controls: the time of the solve, the run's temperature and the frequency of the sweep point (ngspice's `time`, `temper` and `hertz`).

| Field | Type | Meaning |
| --- | --- | --- |
| `time` | `f64` | The time of the solve [s]. |
| `temper` | `f64` | The temperature of the run [°C], not the instance's: a source's `temp` and `dtemp` scale its coefficients alone, as ngspice-47 reads `temper` from the circuit (`ifeval.c`). |
| `hertz` | `f64` | The frequency of the sweep point [Hz]. |

### `BehavioralVoltageSource<const V: usize, F: Fn([Electrical; V], BehavioralEnvironment) -> f64>`

A voltage that is a law over the controls: `v(p, n)` is `value(controls, environment)` times the factor of `asrcload.c`, and times the source-stepping factor in the operating point of a transient. From ngspice-47 `src/spicelib/devices/asrc/asrcacld.c, src/spicelib/devices/asrc/asrcload.c, src/spicelib/devices/asrc/asrcpar.c, src/spicelib/devices/asrc/asrctemp.c`; see `std/spice/NOTICE`.

| Port | Type |
| --- | --- |
| `p` | `Electrical` |
| `n` | `Electrical` |
| `controls` | `[Electrical; V]` |

| Param | Type | Default | Where | Meaning |
| --- | --- | --- | --- | --- |
| `value` | `F` | required | — | The law: a function, closure or module with a result over the controls and the environment, called in `analog`. |
| `temp` | `Option<f64>` | required | — | Temperature of this instance [°C]. |
| `dtemp` | `f64` | `0.0` | — | Added to the run's temperature when `temp` is not given [K]. |
| `tc1` | `f64` | `0.0` | — | First-order temperature coefficient [1/K]. |
| `tc2` | `f64` | `0.0` | — | Second-order temperature coefficient [1/K²]. |
| `reciproctc` | `bool` | `false` | — | The temperature factor divides instead of multiplies. |
| `m` | `Option<f64>` | required | — | Multiplier; left out, `multiplicity()`, else 1. |
| `reciprocm` | `bool` | `false` | — | The multiplier divides instead of multiplies. |

### `BehavioralCurrentSource<const V: usize, F: Fn([Electrical; V], BehavioralEnvironment) -> f64>`

A current that is a law over the controls: `i(p, n)` is `value(controls, environment)` times the factor of `asrcload.c`, from `p` through the source to `n`, and times the source-stepping factor in the operating point of a transient. From ngspice-47 `src/spicelib/devices/asrc/asrcacld.c, src/spicelib/devices/asrc/asrcload.c, src/spicelib/devices/asrc/asrcpar.c, src/spicelib/devices/asrc/asrctemp.c`; see `std/spice/NOTICE`.

| Port | Type |
| --- | --- |
| `p` | `Electrical` |
| `n` | `Electrical` |
| `controls` | `[Electrical; V]` |

| Param | Type | Default | Where | Meaning |
| --- | --- | --- | --- | --- |
| `value` | `F` | required | — | The law: a function, closure or module with a result over the controls and the environment, called in `analog`. |
| `temp` | `Option<f64>` | required | — | Temperature of this instance [°C]. |
| `dtemp` | `f64` | `0.0` | — | Added to the run's temperature when `temp` is not given [K]. |
| `tc1` | `f64` | `0.0` | — | First-order temperature coefficient [1/K]. |
| `tc2` | `f64` | `0.0` | — | Second-order temperature coefficient [1/K²]. |
| `reciproctc` | `bool` | `false` | — | The temperature factor divides instead of multiplies. |
| `m` | `Option<f64>` | required | — | Multiplier; left out, `multiplicity()`, else 1. |
| `reciprocm` | `bool` | `false` | — | The multiplier divides instead of multiplies. |

### `SensingBehavioralVoltageSource<const V: usize, const I: usize, F: Fn([Electrical; V], [Electrical; I], [Electrical; I], BehavioralEnvironment) -> f64>`

[`BehavioralVoltageSource`] with branch currents for its law: each pair `(sense_p[k], sense_n[k])` is a branch the device owns, a short (0 V) whose flow the law reads as `i(sense_p[k], sense_n[k])`. From ngspice-47 `src/spicelib/devices/asrc/asrcacld.c, src/spicelib/devices/asrc/asrcload.c, src/spicelib/devices/asrc/asrcpar.c, src/spicelib/devices/asrc/asrctemp.c`; see `std/spice/NOTICE`.

| Port | Type |
| --- | --- |
| `p` | `Electrical` |
| `n` | `Electrical` |
| `controls` | `[Electrical; V]` |
| `sense_p` | `[Electrical; I]` |
| `sense_n` | `[Electrical; I]` |

| Param | Type | Default | Where | Meaning |
| --- | --- | --- | --- | --- |
| `value` | `F` | required | — | The law: a function, closure or module with a result over the controls, the two ends of each sensed branch and the environment, called in `analog`. |
| `temp` | `Option<f64>` | required | — | Temperature of this instance [°C]. |
| `dtemp` | `f64` | `0.0` | — | Added to the run's temperature when `temp` is not given [K]. |
| `tc1` | `f64` | `0.0` | — | First-order temperature coefficient [1/K]. |
| `tc2` | `f64` | `0.0` | — | Second-order temperature coefficient [1/K²]. |
| `reciproctc` | `bool` | `false` | — | The temperature factor divides instead of multiplies. |
| `m` | `Option<f64>` | required | — | Multiplier; left out, `multiplicity()`, else 1. |
| `reciprocm` | `bool` | `false` | — | The multiplier divides instead of multiplies. |

### `SensingBehavioralCurrentSource<const V: usize, const I: usize, F: Fn([Electrical; V], [Electrical; I], [Electrical; I], BehavioralEnvironment) -> f64>`

[`BehavioralCurrentSource`] with branch currents for its law: each pair `(sense_p[k], sense_n[k])` is a branch the device owns, a short (0 V) whose flow the law reads as `i(sense_p[k], sense_n[k])`. From ngspice-47 `src/spicelib/devices/asrc/asrcacld.c, src/spicelib/devices/asrc/asrcload.c, src/spicelib/devices/asrc/asrcpar.c, src/spicelib/devices/asrc/asrctemp.c`; see `std/spice/NOTICE`.

| Port | Type |
| --- | --- |
| `p` | `Electrical` |
| `n` | `Electrical` |
| `controls` | `[Electrical; V]` |
| `sense_p` | `[Electrical; I]` |
| `sense_n` | `[Electrical; I]` |

| Param | Type | Default | Where | Meaning |
| --- | --- | --- | --- | --- |
| `value` | `F` | required | — | The law: a function, closure or module with a result over the controls, the two ends of each sensed branch and the environment, called in `analog`. |
| `temp` | `Option<f64>` | required | — | Temperature of this instance [°C]. |
| `dtemp` | `f64` | `0.0` | — | Added to the run's temperature when `temp` is not given [K]. |
| `tc1` | `f64` | `0.0` | — | First-order temperature coefficient [1/K]. |
| `tc2` | `f64` | `0.0` | — | Second-order temperature coefficient [1/K²]. |
| `reciproctc` | `bool` | `false` | — | The temperature factor divides instead of multiplies. |
| `m` | `Option<f64>` | required | — | Multiplier; left out, `multiplicity()`, else 1. |
| `reciprocm` | `bool` | `false` | — | The multiplier divides instead of multiplies. |

## I.14 `std::spice::controlled`

The SPICE controlled: the linear controlled sources (E, G, F, H). All four are delivered.

## I.15 `std::spice::controlled::voltage_controlled_voltage_source`

The voltage-controlled voltage source of ngspice (`E`).

### `VoltageControlledVoltageSource`

A voltage-controlled voltage source: `v(p, n) = gain * v(cp, cn)`. From ngspice-47 `src/spicelib/devices/vcvs/vcvsload.c, src/spicelib/devices/vcvs/vcvspar.c, src/spicelib/devices/vcvs/vcvsset.c, src/spicelib/devices/vcvs/vcvssacl.c`; see `std/spice/NOTICE`.

| Port | Type |
| --- | --- |
| `p` | `Electrical` |
| `n` | `Electrical` |
| `cp` | `Electrical` |
| `cn` | `Electrical` |

| Param | Type | Default | Where | Meaning |
| --- | --- | --- | --- | --- |
| `gain` | `f64` | required | — | Voltage gain. |

## I.16 `std::spice::controlled::voltage_controlled_current_source`

The voltage-controlled current source of ngspice (`G`).

### `VoltageControlledCurrentSource`

A voltage-controlled current source: the current `m * gain * v(cp, cn)` flows from `p` through the source to `n`. From ngspice-47 `src/spicelib/devices/vccs/vccsload.c, src/spicelib/devices/vccs/vccspar.c, src/spicelib/devices/vccs/vccsset.c, src/spicelib/devices/vccs/vccssacl.c`; see `std/spice/NOTICE`.

| Port | Type |
| --- | --- |
| `p` | `Electrical` |
| `n` | `Electrical` |
| `cp` | `Electrical` |
| `cn` | `Electrical` |

| Param | Type | Default | Where | Meaning |
| --- | --- | --- | --- | --- |
| `gain` | `f64` | required | — | Transconductance [S]. |
| `m` | `Option<f64>` | required | — | Parallel multiplier; left out, `multiplicity()`, else 1. |

## I.17 `std::spice::controlled::current_controlled_current_source`

The current-controlled current source of ngspice (`F`).

### `CurrentControlledCurrentSource`

A current-controlled current source: the device owns its sensing branch `(sp, sn)`, a short (0 V) whose flow is the control; the current `m * gain * i(sp, sn)` flows from `p` through the source to `n`. From ngspice-47 `src/spicelib/devices/cccs/cccsload.c, src/spicelib/devices/cccs/cccspar.c, src/spicelib/devices/cccs/cccsset.c, src/spicelib/devices/cccs/cccssacl.c`; see `std/spice/NOTICE`.

| Port | Type |
| --- | --- |
| `p` | `Electrical` |
| `n` | `Electrical` |
| `sp` | `Electrical` |
| `sn` | `Electrical` |

| Param | Type | Default | Where | Meaning |
| --- | --- | --- | --- | --- |
| `gain` | `f64` | required | — | Current gain. |
| `m` | `Option<f64>` | required | — | Parallel multiplier; left out, `multiplicity()`, else 1. |

## I.18 `std::spice::controlled::current_controlled_voltage_source`

The current-controlled voltage source of ngspice (`H`).

### `CurrentControlledVoltageSource`

A current-controlled voltage source: the device owns its sensing branch `(sp, sn)`, a short (0 V) whose flow is the control; `v(p, n) = gain * i(sp, sn)`. From ngspice-47 `src/spicelib/devices/ccvs/ccvsload.c, src/spicelib/devices/ccvs/ccvspar.c, src/spicelib/devices/ccvs/ccvsset.c, src/spicelib/devices/ccvs/ccvssacl.c`; see `std/spice/NOTICE`.

| Port | Type |
| --- | --- |
| `p` | `Electrical` |
| `n` | `Electrical` |
| `sp` | `Electrical` |
| `sn` | `Electrical` |

| Param | Type | Default | Where | Meaning |
| --- | --- | --- | --- | --- |
| `gain` | `f64` | required | — | Transresistance [ohm]. |

## I.19 `std::spice::switch`

The SPICE switch: the voltage- and current-controlled switches (S, W). No module is delivered yet.

## I.20 `std::spice::line`

The SPICE line: the transmission lines (T, O, Y, P, U). The lossless line is delivered.

## I.21 `std::spice::line::lossless`

The lossless transmission line of ngspice (`T`).

### `LosslessTransmissionLine`

A lossless line by the method of characteristics: the wave that leaves each end, `v - z0 i` with `i` into the line, is the wave that entered the other end `td` ago, `v + z0 i`. In AC the transfer is `exp(-jω td)`; in DC the two ends are one node and their currents are opposite. The delay is `td`, else `nl / f`. From ngspice-47 `src/spicelib/devices/tra/traacld.c, src/spicelib/devices/tra/traload.c, src/spicelib/devices/tra/trasetup.c, src/spicelib/devices/tra/tratemp.c`; see `std/spice/NOTICE`.

| Port | Type |
| --- | --- |
| `p1` | `Electrical` |
| `n1` | `Electrical` |
| `p2` | `Electrical` |
| `n2` | `Electrical` |

| Param | Type | Default | Where | Meaning |
| --- | --- | --- | --- | --- |
| `z0` | `f64` | required | `z0 > 0.0` | Characteristic impedance [Ω] (ngspice: `z0`, `zo`). |
| `td` | `Option<f64>` | required | `td.is_none() \|\| td.unwrap_or(1.0) > 0.0` | Transmission delay [s]; left out, `nl / f`. |
| `f` | `f64` | `1e9` | `f > 0.0` | Frequency at which `nl` is given [Hz]. |
| `nl` | `f64` | `0.25` | `nl > 0.0` | Normalized length at `f`, in wavelengths. |
| `v1` | `Option<f64>` | required | — | Initial voltage at end 1 [V]: given, any of the four, the wave that arrives before one delay is the one the initial conditions say (`v + z0 i` of the far end), the held start of ngspice's `uic`. |
| `i1` | `Option<f64>` | required | — | Initial current at end 1 [A]. |
| `v2` | `Option<f64>` | required | — | Initial voltage at end 2 [V]. |
| `i2` | `Option<f64>` | required | — | Initial current at end 2 [A]. |

## I.22 `std::spice::diode`

The SPICE diode: the diodes (D). The DC current of the junction diode with its temperature update is delivered.

## I.23 `std::spice::diode::diode`

The junction diodes of ngspice (`D`): the DC current of a diode by its area and perimeter, with the temperature update of its quantities. The functions of this file restate `dioload.c` region by region; the temperature laws are those of `std::spice::junction`.

### `Diode`

A junction diode by its area and perimeter (ngspice level 1): the DC current of the bottom junction and of the sidewall, with recombination, tunnelling, the high-injection knees, breakdown matched to `ibv`, the series resistances with their internal nodes, and the temperature update of `diotemp.c`. `rs` above zero gives an internal anode node; `rsw` given gives the sidewall its own junction behind a second node. From ngspice-47 `src/spicelib/devices/dio/dioload.c, src/spicelib/devices/dio/diosetup.c, src/spicelib/devices/dio/diotemp.c`; see `std/spice/NOTICE`.

| Port | Type |
| --- | --- |
| `a` | `Electrical` |
| `k` | `Electrical` |

| Param | Type | Default | Where | Meaning |
| --- | --- | --- | --- | --- |
| `off` | `bool` | `false` | — | Initially off: the first iterate of the junction is 0 V and not the critical voltage. |
| `temp` | `Option<f64>` | required | — | Temperature of this instance [°C]. |
| `dtemp` | `f64` | `0.0` | — | Added to the run's temperature when `temp` is not given [K]. |
| `ic` | `Option<f64>` | required | — | Initial voltage of the junction [V]: given, the junction is held at it in the operating point of a transient. |
| `m` | `Option<f64>` | required | — | Parallel multiplier. |
| `area` | `f64` | `1.0` | `area > 0.0` | Area factor. |
| `pj` | `f64` | `0.0` | — | Perimeter factor, with `jsw`, `ikp`. |
| `is` | `f64` | `1e-14` | — | Saturation current of the bottom junction [A] (ngspice: `is`, `js`); floored at 1e-28. |
| `jsw` | `f64` | `0.0` | — | Saturation current of the sidewall per unit of `pj` [A] (ngspice: `jsw`, `isw`); zero is no sidewall term. |
| `tnom` | `f64` | `27.0` | — | Temperature at which the parameters hold [°C] (ngspice: `tnom`, `tref`). |
| `rs` | `f64` | `0.0` | `rs >= 0.0` | Ohmic resistance of the bottom junction [Ω]; zero is no internal node. |
| `rsw` | `Option<f64>` | required | `rsw.is_none() \|\| (rsw.unwrap_or(1.0) >= 0.0)` | Ohmic resistance of the sidewall [Ω]; given, the sidewall is a separate diode behind its own node. |
| `trs` | `f64` | `0.0` | — | First-order temperature coefficient of `rs` and `rsw` [1/K] (ngspice: `trs`, `trs1`). |
| `trs2` | `f64` | `0.0` | — | Second-order temperature coefficient of `rs` and `rsw` [1/K²]. |
| `n` | `f64` | `1.0` | `n > 0.0` | Emission coefficient of the bottom junction. |
| `ns` | `Option<f64>` | required | `ns.is_none() \|\| ns.unwrap_or(1.0) > 0.0` | Emission coefficient of the sidewall: given, the sidewall has a characteristic of its own. |
| `vj` | `f64` | `1.0` | — | Junction potential of the bottom junction [V] (ngspice: `vj`, `pb`). |
| `mj` | `f64` | `0.5` | — | Grading coefficient of the bottom junction (ngspice: model `m`, `mj`). |
| `tm1` | `f64` | `0.0` | — | First-order temperature coefficient of `mj` [1/K]. |
| `tm2` | `f64` | `0.0` | — | Second-order temperature coefficient of `mj` [1/K²]. |
| `ikf` | `Option<f64>` | required | — | Forward knee current of the bottom junction per unit of `area` [A] (ngspice: `ikf`, `ik`); below 1e-28 no knee. |
| `ikr` | `Option<f64>` | required | — | Reverse knee current of the bottom junction per unit of `area` [A]; below 1e-28 no knee. |
| `ikp` | `Option<f64>` | required | — | Forward knee current of the sidewall per unit of `pj` [A]; below 1e-28 no knee. |
| `nbv` | `Option<f64>` | required | `nbv.is_none() \|\| nbv.unwrap_or(1.0) > 0.0` | Emission coefficient in breakdown; left out, `n`. |
| `tlev` | `i32` | `0` | `tlev >= 0 && tlev <= 2` | Temperature law of the currents: 0 and 1 the SPICE law, 2 the band-gap law with `eg`, `gap1`, `gap2`; also the form of the breakdown coefficient `tcv`. |
| `tlevc` | `i32` | `0` | `tlevc >= 0 && tlevc <= 1` | Temperature law of the capacitances and potentials: 0 the SPICE law, 1 the linear law with `tpb`. |
| `eg` | `Option<f64>` | required | — | Activation energy [eV]; left out, 1.11 eV, or 1.16 eV when `tlev` is 2. |
| `gap1` | `f64` | `7.02e-4` | — | First band-gap correction factor [eV/K] (`tlev` 2). |
| `gap2` | `f64` | `1108.0` | — | Second band-gap correction factor [K] (`tlev` 2). |
| `xti` | `f64` | `3.0` | — | Exponent of the saturation current with temperature. |
| `tpb` | `f64` | `0.0` | — | Temperature coefficient of `vj` [V/K] (ngspice: `tpb`, `tvj`; `tlevc` 1). |
| `jtun` | `f64` | `0.0` | — | Tunnelling saturation current of the bottom junction per unit of `area` [A]; zero is no tunnelling. |
| `jtunsw` | `f64` | `0.0` | — | Tunnelling saturation current of the sidewall per unit of `pj` [A]. |
| `ntun` | `f64` | `30.0` | `ntun > 0.0` | Tunnelling emission coefficient (ngspice: `ntun`, `nz`). |
| `xtitun` | `f64` | `3.0` | — | Exponent of the tunnelling current with temperature. |
| `keg` | `f64` | `1.0` | — | Correction of the activation energy for the tunnelling current. |
| `bv` | `Option<f64>` | required | — | Reverse breakdown voltage [V] (ngspice: `bv`, `vb`, `vrb`, `var`); left out, no breakdown. |
| `ibv` | `f64` | `1e-3` | — | Current at the breakdown voltage [A] (ngspice: `ibv`, `ib`). |
| `tcv` | `f64` | `0.0` | — | Temperature coefficient of `bv` [1/K] (ngspice: `tcv`, `tbv1`). |
| `isr` | `f64` | `0.0` | — | Saturation current of the recombination current per unit of `area` [A]; zero is no recombination current. |
| `nr` | `f64` | `2.0` | `nr > 0.0` | Emission coefficient of the recombination current. |

## I.24 `std::spice::bipolar`

The SPICE bipolar transistor (Q). The currents and the temperature update of the junction transistor are delivered.

## I.25 `std::spice::bipolar::bjt`

The bipolar junction transistor of ngspice (`Q`, level 1): the Gummel-Poon currents with the Early effect, the high-injection roll-off (`nkf`), leakage, the base resistance with its current crowding, the resistances of the three terminals with their internal nodes, the substrate junction (vertical or lateral), Kull's quasi-saturation resistance, the limiting of the junction voltages and the temperature update. The charges, the noise and the reported quantities are not in this file yet.

### `Bjt`

A bipolar junction transistor with collector `c`, base `b`, emitter `e` and substrate `s` (ngspice level 1): the currents of the Gummel-Poon model, the resistances with their internal nodes (`rc`, `re`, `rb` and the quasi-saturation `rco`), the substrate junction and the temperature update of `bjttemp.c`. An internal node exists when its resistance is given and not zero, as in `bjtsetup.c`. From ngspice-47 `src/spicelib/devices/bjt/bjtload.c, src/spicelib/devices/bjt/bjtsetup.c, src/spicelib/devices/bjt/bjttemp.c`; see `std/spice/NOTICE`.

| Port | Type |
| --- | --- |
| `c` | `Electrical` |
| `b` | `Electrical` |
| `e` | `Electrical` |
| `s` | `Electrical` |

| Param | Type | Default | Where | Meaning |
| --- | --- | --- | --- | --- |
| `polarity` | `BjtPolarity` | `BjtPolarity::Npn` | — | The type of the transistor: `Npn` or `Pnp` (ngspice: the `npn` or `pnp` of the model card). |
| `off` | `bool` | `false` | — | Device initially off. |
| `icvbe` | `Option<f64>` | required | — | Initial B-E voltage [V]. |
| `icvce` | `Option<f64>` | required | — | Initial C-E voltage [V]. |
| `area` | `Option<f64>` | required | — | (Emitter) Area factor. |
| `areab` | `Option<f64>` | required | — | Base area factor. |
| `areac` | `Option<f64>` | required | — | Collector area factor. |
| `m` | `Option<f64>` | required | — | Parallel Multiplier. |
| `temp` | `Option<f64>` | required | — | Instance temperature [°C]. |
| `dtemp` | `f64` | `0.0` | — | Instance temperature delta from circuit [K]. |
| `subs` | `Option<i32>` | required | — | Substrate junction: 1 vertical, -1 lateral; left out, vertical for an `Npn` and lateral for a `Pnp` (any other value is replaced by that default). |
| `tnom` | `f64` | `27.0` | — | Parameter measurement temperature [°C]. |
| `is` | `f64` | `1e-16` | — | Saturation Current [A]. |
| `ibe` | `Option<f64>` | required | — | Base-Emitter saturation Current [A]. |
| `ibc` | `Option<f64>` | required | — | Base-Collector saturation Current [A]. |
| `bf` | `f64` | `100.0` | — | Ideal forward beta. |
| `nf` | `f64` | `1.0` | — | Forward emission coefficient. |
| `vaf` | `Option<f64>` | required | — | Forward Early voltage [V]. |
| `ikf` | `Option<f64>` | required | — | Forward beta roll-off corner current [A]. |
| `ise` | `f64` | `0.0` | — | B-E leakage saturation current [A]. |
| `ne` | `f64` | `1.5` | — | B-E leakage emission coefficient. |
| `br` | `f64` | `1.0` | — | Ideal reverse beta. |
| `nr` | `f64` | `1.0` | — | Reverse emission coefficient. |
| `var` | `Option<f64>` | required | — | Reverse Early voltage [V]. |
| `ikr` | `Option<f64>` | required | — | Reverse beta roll-off corner current [A]. |
| `isc` | `f64` | `0.0` | — | B-C leakage saturation current [A]. |
| `nc` | `f64` | `2.0` | — | B-C leakage emission coefficient. |
| `rb` | `f64` | `0.0` | — | Zero bias base resistance [Ω]. |
| `irb` | `Option<f64>` | required | — | Current for base resistance=(rb+rbm)/2 [A]. |
| `rbm` | `Option<f64>` | required | — | Minimum base resistance [Ω]. |
| `re` | `Option<f64>` | required | — | Emitter resistance [Ω]. |
| `rc` | `Option<f64>` | required | — | Collector resistance [Ω]. |
| `cje` | `f64` | `0.0` | — | Zero bias B-E depletion capacitance [F]. |
| `vje` | `f64` | `0.75` | — | B-E built in potential [V]. |
| `mje` | `f64` | `0.33` | — | B-E junction grading coefficient. |
| `tf` | `f64` | `0.0` | — | Ideal forward transit time [s]. |
| `xtf` | `f64` | `0.0` | — | Coefficient for bias dependence of TF. |
| `vtf` | `Option<f64>` | required | — | Voltage giving VBC dependence of TF [V]. |
| `itf` | `f64` | `0.0` | — | High current dependence of TF [A]. |
| `ptf` | `f64` | `0.0` | — | Excess phase [deg]. |
| `cjc` | `f64` | `0.0` | — | Zero bias B-C depletion capacitance [F]. |
| `vjc` | `f64` | `0.75` | — | B-C built in potential [V]. |
| `mjc` | `f64` | `0.33` | — | B-C junction grading coefficient. |
| `xcjc` | `f64` | `1.0` | — | Fraction of B-C cap to internal base. |
| `tr` | `f64` | `0.0` | — | Ideal reverse transit time [s]. |
| `cjs` | `f64` | `0.0` | — | Zero bias Substrate capacitance [F]. |
| `vjs` | `f64` | `0.75` | — | Substrate junction built in potential [V]. |
| `mjs` | `f64` | `0.0` | — | Substrate junction grading coefficient. |
| `xtb` | `f64` | `0.0` | — | Forward and reverse beta temp. exp. |
| `eg` | `f64` | `1.11` | — | Energy gap for IS temp. dependency [eV]. |
| `xti` | `f64` | `3.0` | — | Temp. exponent for IS. |
| `fc` | `Option<f64>` | required | — | Forward bias junction fit parameter. |
| `kf` | `f64` | `0.0` | — | Flicker Noise Coefficient. |
| `af` | `f64` | `1.0` | — | Flicker Noise Exponent. |
| `iss` | `Option<f64>` | required | — | Substrate Jct. Saturation Current [A]. |
| `ns` | `f64` | `1.0` | — | Substrate current emission coefficient. |
| `rco` | `Option<f64>` | required | — | Intrinsic coll. resistance [Ω]. |
| `vo` | `f64` | `10.0` | — | Epi drift saturation voltage [V]. |
| `gamma` | `f64` | `1e-11` | — | Epi doping parameter [V^0.5]. |
| `qco` | `f64` | `0.0` | — | Epi Charge parameter [C]. |
| `tlev` | `i32` | `0` | `tlev == 0 \|\| tlev == 1 \|\| tlev == 3` | Temperature law of the currents: 0 the exponential law, 1 the linear law of the current gain, 3 the power law with `tis1`, `tis2`, `tise1`, `tise2`, `tisc1`, `tisc2`, `tiss1`, `tiss2`. |
| `tlevc` | `i32` | `0` | `tlevc == 0 \|\| tlevc == 1` | Temperature law of the capacitances and potentials: 0 the SPICE law, 1 the linear law with `cte`, `ctc`, `cts`, `tvje`, `tvjc`, `tvjs`. |
| `tbf1` | `Option<f64>` | required | — | BF 1. temperature coefficient. |
| `tbf2` | `Option<f64>` | required | — | BF 2. temperature coefficient. |
| `tbr1` | `Option<f64>` | required | — | BR 1. temperature coefficient. |
| `tbr2` | `Option<f64>` | required | — | BR 2. temperature coefficient. |
| `tikf1` | `f64` | `0.0` | — | IKF 1. temperature coefficient. |
| `tikf2` | `f64` | `0.0` | — | IKF 2. temperature coefficient. |
| `tikr1` | `f64` | `0.0` | — | IKR 1. temperature coefficient. |
| `tikr2` | `f64` | `0.0` | — | IKR 2. temperature coefficient. |
| `tirb1` | `f64` | `0.0` | — | IRB 1. temperature coefficient. |
| `tirb2` | `f64` | `0.0` | — | IRB 2. temperature coefficient. |
| `tnc1` | `f64` | `0.0` | — | NC 1. temperature coefficient. |
| `tnc2` | `f64` | `0.0` | — | NC 2. temperature coefficient. |
| `tne1` | `f64` | `0.0` | — | NE 1. temperature coefficient. |
| `tne2` | `f64` | `0.0` | — | NE 2. temperature coefficient. |
| `tnf1` | `f64` | `0.0` | — | NF 1. temperature coefficient. |
| `tnf2` | `f64` | `0.0` | — | NF 2. temperature coefficient. |
| `tnr1` | `f64` | `0.0` | — | NR 1. temperature coefficient. |
| `tnr2` | `f64` | `0.0` | — | NR 2. temperature coefficient. |
| `trb1` | `f64` | `0.0` | — | RB 1. temperature coefficient [1/K]. |
| `trb2` | `f64` | `0.0` | — | RB 2. temperature coefficient [1/K^2]. |
| `trc1` | `f64` | `0.0` | — | RC 1. temperature coefficient [1/K]. |
| `trc2` | `f64` | `0.0` | — | RC 2. temperature coefficient [1/K^2]. |
| `tre1` | `f64` | `0.0` | — | RE 1. temperature coefficient [1/K]. |
| `tre2` | `f64` | `0.0` | — | RE 2. temperature coefficient [1/K^2]. |
| `trm1` | `f64` | `0.0` | — | RBM 1. temperature coefficient [1/K]. |
| `trm2` | `f64` | `0.0` | — | RBM 2. temperature coefficient [1/K^2]. |
| `tvaf1` | `f64` | `0.0` | — | VAF 1. temperature coefficient. |
| `tvaf2` | `f64` | `0.0` | — | VAF 2. temperature coefficient. |
| `tvar1` | `f64` | `0.0` | — | VAR 1. temperature coefficient. |
| `tvar2` | `f64` | `0.0` | — | VAR 2. temperature coefficient. |
| `ctc` | `f64` | `0.0` | — | CJC temperature coefficient [1/K]. |
| `cte` | `f64` | `0.0` | — | CJE temperature coefficient [1/K]. |
| `cts` | `f64` | `0.0` | — | CJS temperature coefficient [1/K]. |
| `tvjc` | `f64` | `0.0` | — | VJC temperature coefficient. |
| `tvje` | `f64` | `0.0` | — | VJE temperature coefficient. |
| `tvjs` | `f64` | `0.0` | — | VJS temperature coefficient. |
| `titf1` | `f64` | `0.0` | — | ITF 1. temperature coefficient. |
| `titf2` | `f64` | `0.0` | — | ITF 2. temperature coefficient. |
| `ttf1` | `f64` | `0.0` | — | TF 1. temperature coefficient. |
| `ttf2` | `f64` | `0.0` | — | TF 2. temperature coefficient. |
| `ttr1` | `f64` | `0.0` | — | TR 1. temperature coefficient. |
| `ttr2` | `f64` | `0.0` | — | TR 2. temperature coefficient. |
| `tmje1` | `f64` | `0.0` | — | MJE 1. temperature coefficient. |
| `tmje2` | `f64` | `0.0` | — | MJE 2. temperature coefficient. |
| `tmjc1` | `f64` | `0.0` | — | MJC 1. temperature coefficient. |
| `tmjc2` | `f64` | `0.0` | — | MJC 2. temperature coefficient. |
| `tmjs1` | `f64` | `0.0` | — | MJS 1. temperature coefficient. |
| `tmjs2` | `f64` | `0.0` | — | MJS 2. temperature coefficient. |
| `tns1` | `f64` | `0.0` | — | NS 1. temperature coefficient. |
| `tns2` | `f64` | `0.0` | — | NS 2. temperature coefficient. |
| `nkf` | `Option<f64>` | required | — | NKF High current beta rolloff exponent. |
| `tis1` | `f64` | `0.0` | — | IS 1. temperature coefficient. |
| `tis2` | `f64` | `0.0` | — | IS 2. temperature coefficient. |
| `tise1` | `f64` | `0.0` | — | ISE 1. temperature coefficient. |
| `tise2` | `f64` | `0.0` | — | ISE 2. temperature coefficient. |
| `tisc1` | `f64` | `0.0` | — | ISC 1. temperature coefficient. |
| `tisc2` | `f64` | `0.0` | — | ISC 2. temperature coefficient. |
| `tiss1` | `f64` | `0.0` | — | ISS 1. temperature coefficient. |
| `tiss2` | `f64` | `0.0` | — | ISS 2. temperature coefficient. |
| `quasimod` | `i32` | `0` | `quasimod == 0 \|\| quasimod == 1` | Quasi-saturation temperature law: 0 none, 1 the laws of `cn`, `d` and `vg`. |
| `vg` | `f64` | `1.206` | — | Energy gap for QS temp. dependency [V]. |
| `cn` | `Option<f64>` | required | — | Temperature exponent of RCI. |
| `d` | `Option<f64>` | required | — | Temperature exponent of VO [m]. |
| `vbe_max` | `f64` | `1e99` | — | Maximum voltage B-E junction [V]. |
| `vbc_max` | `f64` | `1e99` | — | Maximum voltage B-C junction [V]. |
| `vce_max` | `f64` | `1e99` | — | Maximum voltage C-E branch [V]. |
| `pd_max` | `Option<f64>` | required | — | Maximum device power dissipation [W]. |
| `ic_max` | `f64` | `1e99` | — | Maximum collector current [A]. |
| `ib_max` | `f64` | `1e99` | — | Maximum base current [A]. |
| `te_max` | `f64` | `1e99` | — | Maximum temperature [K]. |
| `rth0` | `Option<f64>` | required | — | Thermal resistance junction to ambient [K/W]. |

## I.26 `std::spice::jfet`

The SPICE jfet: the junction field-effect transistors (J). No module is delivered yet.

## I.27 `std::spice::mesfet`

The SPICE mesfet: the MESFETs and HFETs (Z). No module is delivered yet.

## I.28 `std::spice::mosfet`

The SPICE mosfet: the MOS transistors of levels 1, 2, 3, 6 and 9 and the power MOSFET (M). The parts they share are delivered.

## I.29 `std::spice::mosfet::meyer`

The parts every MOS transistor of `std::spice` shares: the Meyer gate capacitances, the limiting of the gate and drain voltages, the current and the depletion charge of a bulk junction with its area and perimeter, the overlap capacitances and the drain and source conductances. Each is a pure function that restates lines of `devsup.c`, `mos1load.c` or `mos1temp.c`, in their order; a device passes its own parameters.

| Function | Meaning |
| --- | --- |
| `fn meyer_gate_source_capacitance(vgs: f64, vgd: f64, von: f64, vdsat: f64, phi: f64, cox: f64) -> f64` | Half of the gate-source capacitance of the Meyer model, which ngspice averages with the one of the previous time point and adds to the overlap capacitance. `vgs` and `vgd` are the gate voltages against the source and the drain, `von` the threshold, `vdsat` the saturation voltage, `phi` the surface potential and `cox` the oxide capacitance. From ngspice-47 `src/spicelib/devices/devsup.c` (`DEVqmeyer`); see `std/spice/NOTICE`. |
| `fn meyer_gate_drain_capacitance(vgs: f64, vgd: f64, von: f64, vdsat: f64, phi: f64, cox: f64) -> f64` | Half of the gate-drain capacitance of the Meyer model; the arguments are those of `meyer_gate_source_capacitance`. From ngspice-47 `src/spicelib/devices/devsup.c` (`DEVqmeyer`); see `std/spice/NOTICE`. |
| `fn meyer_gate_bulk_capacitance(vgs: f64, von: f64, phi: f64, cox: f64) -> f64` | Half of the gate-bulk capacitance of the Meyer model; the arguments are those of `meyer_gate_source_capacitance`. From ngspice-47 `src/spicelib/devices/devsup.c` (`DEVqmeyer`); see `std/spice/NOTICE`. |
| `fn limit_drain_source_voltage(new: f64, old: f64) -> f64` | The per-iteration limiting of the drain-source voltage: above 3.5 V it may rise to three times `old` plus 2 and fall to 2, below it rise to 4 and fall to -0.5. From ngspice-47 `src/spicelib/devices/devsup.c` (`DEVlimvds`); see `std/spice/NOTICE`. |
| `fn limit_gate_source_voltage(new: f64, old: f64, threshold: f64) -> f64` | The per-iteration limiting of the gate voltage against the threshold `threshold` (`vto`): the change is bounded in each region of the device. From ngspice-47 `src/spicelib/devices/devsup.c` (`DEVfetlim`); see `std/spice/NOTICE`. |
| `fn bulk_junction_current(voltage: f64, saturation: f64, thermal: f64, gmin: f64) -> f64` | The current of a bulk junction at `voltage`, with the thermal voltage `thermal`, the saturation current `saturation` and the shunt `gmin`: the reverse form `gmin v - is` below `-3 vt` and the exponential cut at `MAX_EXP_ARG` above. From ngspice-47 `src/spicelib/devices/mos1/mos1load.c`; see `std/spice/NOTICE`. |
| `fn bulk_junction_charge(voltage: f64, bottom: f64, side: f64, potential: f64, bottom_grading: f64, side_grading: f64, coefficient: f64) -> f64` | The depletion charge of a bulk junction at `voltage`: its bottom part of zero-bias capacitance `bottom` and grading `bottom_grading` and its sidewall part of `side` and `side_grading`, both of potential `potential` and linearized above `coefficient * potential`. From ngspice-47 `src/spicelib/devices/mos1/mos1load.c`, `mos1temp.c`; see `std/spice/NOTICE`. |
| `fn bulk_junction_capacitance(voltage: f64, bottom: f64, side: f64, potential: f64, bottom_grading: f64, side_grading: f64, coefficient: f64) -> f64` | The depletion capacitance of a bulk junction at `voltage`; the arguments are those of `bulk_junction_charge`. From ngspice-47 `src/spicelib/devices/mos1/mos1load.c`, `mos1temp.c`; see `std/spice/NOTICE`. |
| `fn overlap_capacitance(factor: f64, size: f64, multiplier: f64) -> f64` | A gate overlap capacitance: the factor of the model per unit of `size` (the width, or the effective length for the gate and the bulk), times the size and the multiplier. From ngspice-47 `src/spicelib/devices/mos1/mos1load.c`; see `std/spice/NOTICE`. |
| `fn resistance_conductance(resistance: f64, multiplier: f64) -> f64` | The conductance of a series resistance given by its value: the multiplier over the resistance, zero for a resistance of zero. From ngspice-47 `src/spicelib/devices/mos1/mos1temp.c`; see `std/spice/NOTICE`. |
| `fn sheet_conductance(sheet_resistance: f64, squares: f64, multiplier: f64) -> f64` | The conductance of a series resistance given by the sheet resistance and the squares of the diffusion: the multiplier over their product, zero when the sheet resistance or the squares are zero. From ngspice-47 `src/spicelib/devices/mos1/mos1temp.c`; see `std/spice/NOTICE`. |

## I.30 `std::spice::bsim`

The SPICE bsim: the BSIM1 to BSIM4 transistors (M). No module is delivered yet.

## I.31 `std::spice::soi`

The SPICE soi: the silicon-on-insulator transistors (M). No module is delivered yet.

## I.32 `std::spice::hisim`

The SPICE hisim: the HiSIM transistors (M). No module is delivered yet.

## I.33 Not provided

Devices and code models of ngspice-47 that `std::spice` does not write, each by name. There is no follow-up planned for any of them and no owner: they are out of the language's scope, not deferred. A design that needs a behavior of the second kind writes the module (MSL expresses the same blocks); one that needs the first kind reaches an external simulator by `extern "cosim"` (§8.5).

**Devices: 6, not provided.** A CIDER device solves drift-diffusion on a mesh and is a solver, not a compact model; `ndev` is a socket to an external simulator.

| Name | What it is |
| --- | --- |
| `numd` | CIDER one-dimensional numerical diode |
| `numd2` | CIDER two-dimensional numerical diode |
| `nbjt` | CIDER one-dimensional numerical BJT |
| `nbjt2` | CIDER two-dimensional numerical BJT |
| `numos` | CIDER two-dimensional numerical MOSFET |
| `ndev` | socket to an external device simulator |

**XSPICE code models: 81, not provided.** A behavioural block library, not device physics; MSL writes the same blocks as modules.

| Family | Code models |
| --- | --- |
| analog (24) | `astate`, `climit`, `d_dt`, `delay`, `divide`, `filesource`, `gain`, `hyst`, `ilimit`, `int`, `limit`, `mult`, `multi_input_pwl`, `oneshot`, `ota`, `pwl`, `pwlts`, `sine`, `slew`, `square`, `summer`, `s_xfer`, `triangle`, `xfer` |
| digital (32) | `adc_bridge`, `bidi_bridge`, `dac_bridge`, `d_and`, `d_buffer`, `d_cosim`, `d_dff`, `d_dlatch`, `d_fdiv`, `d_genlut`, `d_inverter`, `d_jkff`, `d_lut`, `d_nand`, `d_nor`, `d_open_c`, `d_open_e`, `d_or`, `d_osc`, `d_process`, `d_pulldown`, `d_pullup`, `d_pwm`, `d_ram`, `d_source`, `d_srff`, `d_srlatch`, `d_state`, `d_tff`, `d_tristate`, `d_xnor`, `d_xor` |
| spice2poly (1) | `spice2poly` |
| table (2) | `table2d`, `table3d` |
| tlines (5) | `cpline`, `cpmlin`, `mlin`, `msopen`, `tline` |
| xtradev (13) | `aswitch`, `capacitoric`, `cmeter`, `core`, `inductoric`, `lcouple`, `lmeter`, `memristor`, `potentiometer`, `pswitch`, `seegen`, `sidiode`, `zener` |
| xtraevt (4) | `d_to_real`, `real_delay`, `real_gain`, `real_to_v` |


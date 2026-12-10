# Appendix I. The SPICE model library

This appendix is normative. It is the catalogue of record of `std::spice` (§22.13): every namespace, constant, function and module of the library, each module with its ports and each param with its type, default, `where` condition and meaning. It is generated from the library's sources (`crates/piperine-language/std/spice/`) by the test `spice::skeleton::appendix_i_is_fresh`, which fails when this page and the sources differ; to change a row, change the source and generate the page again with `PIPERINE_WRITE_APPENDIX_I=1`.

## I.1 `std::spice`

The SPICE model library (§22.13): the devices of ngspice-47 as ordinary MSL modules, one namespace per kind of device, and the shared namespaces `constants` and `temperature`. No item of `std::spice` is in the prelude: a design names the path (`use std::spice::passive::Resistor;`), which is also what reads the namespace's file (§3.6.2).

| Constant | Type | Value | Meaning |
| --- | --- | --- | --- |
| `NGSPICE_VERSION` | `str` | `"ngspice-47"` | The version of ngspice the library is written from and the parity targets run against. |

## I.2 `std::spice::constants`

ngspice-47's physical constants (`src/include/ngspice/const.h`, `src/main.c`), with ngspice's digits: they differ from `std::constants` in the last places, and a thermal voltage computed from these is ngspice's. A model of the library reads these and never `Q` or `K_B`. The names are not in the prelude: `use std::spice::constants::CHARGE;`.

| Constant | Type | Value | Meaning |
| --- | --- | --- | --- |
| `ROOT_TWO` | `f64` | `1.4142135623730950488016887242097` | The square root of two (`CONSTsqrt2`, `CONSTroot2`). |
| `PI` | `f64` | `3.1415926535897932384626433832795` | Pi (`CONSTpi`). |
| `EULER_NUMBER` | `f64` | `2.7182818284590452353602874713527` | The base of the natural logarithm (`CONSTnap`, `CONSTe`). |
| `LOG10_E` | `f64` | `0.43429448190325182765112891891661` | The base-10 logarithm of `e` (`CONSTlog10e`). |
| `LOG2_E` | `f64` | `1.4426950408889634073599246810019` | The base-2 logarithm of `e` (`CONSTlog2e`). |
| `SPEED_OF_LIGHT` | `f64` | `299792458.0` | The speed of light, m/s (`CONSTc`). |
| `CELSIUS_TO_KELVIN` | `f64` | `273.15` | The offset from degrees Celsius to kelvin (`CONSTCtoK`). |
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

The instance temperature of a device of `std::spice`, by ngspice's rule (§22.13 rule 10). Every model calls `device_kelvin`; none reads `temperature()` itself.

| Function | Meaning |
| --- | --- |
| `fn device_kelvin(temp: Option<f64>, dtemp: f64) -> f64` | The temperature of a device instance, kelvin. `temp` (degrees Celsius), when given, is the temperature and `dtemp` is not used; else it is the run's temperature (27 degrees Celsius when the run sets none) plus `dtemp`, kelvin. |

## I.4 `std::spice::passive`

The SPICE passive: resistors, capacitors, inductors and the mutual inductor (ngspice R, C, L, K). No module is delivered yet.

## I.5 `std::spice::source`

The SPICE source: independent and behavioural sources and their waveforms (V, I, B). No module is delivered yet.

## I.6 `std::spice::controlled`

The SPICE controlled: the linear controlled sources (E, G, F, H). No module is delivered yet.

## I.7 `std::spice::switch`

The SPICE switch: the voltage- and current-controlled switches (S, W). No module is delivered yet.

## I.8 `std::spice::line`

The SPICE line: the transmission lines (T, O, Y, P, U). No module is delivered yet.

## I.9 `std::spice::diode`

The SPICE diode: the diodes (D). No module is delivered yet.

## I.10 `std::spice::bipolar`

The SPICE bipolar: the bipolar transistors (Q). No module is delivered yet.

## I.11 `std::spice::jfet`

The SPICE jfet: the junction field-effect transistors (J). No module is delivered yet.

## I.12 `std::spice::mesfet`

The SPICE mesfet: the MESFETs and HFETs (Z). No module is delivered yet.

## I.13 `std::spice::mosfet`

The SPICE mosfet: the MOS transistors of levels 1, 2, 3, 6 and 9 and the power MOSFET (M). No module is delivered yet.

## I.14 `std::spice::bsim`

The SPICE bsim: the BSIM1 to BSIM4 transistors (M). No module is delivered yet.

## I.15 `std::spice::soi`

The SPICE soi: the silicon-on-insulator transistors (M). No module is delivered yet.

## I.16 `std::spice::hisim`

The SPICE hisim: the HiSIM transistors (M). No module is delivered yet.


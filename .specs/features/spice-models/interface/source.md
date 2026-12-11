# Interface page: source (`std::spice::source`)

The page of the family `source`: the independent sources, and (in later phases) the waveforms and the behavioural sources. Written by T20 from design §3, `interface-review.md` §4.1, `models/source.md`, `models/parameters.tsv` and the ngspice-47 files `vsrc/{vsrc,vsrcpar,vsrcload,vsrcacld,vsrctemp}.c`, `isrc/*`. Columns as in `passive.md`.

## `VoltageSource(p, n, waveform: Option<f64>)`

An independent voltage source. ngspice: element `V` (`vsrc/`). The third connection is the optional time-domain value, any `f64` expression; the eight waveform modules of ngspice's functions are results of this family (T33 to T35).

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `dc` | `dc` | `Option<f64>` | V | DC value, used in the operating point and the DC sweep and scaled by source stepping. Left out with a waveform, the value in those analyses is the waveform at time 0; left out with none, 0. | option | none |
| `acmag` | `acmag`, `ac` | `Option<f64>` | V | Small-signal magnitude. Left out while `acphase` is given, 1; left out with neither given, 0. | option (unresolved in the map: `vsrctemp.c` sets 1 when the AC group is given without a magnitude) | none |
| `acphase` | `acphase`, `ac` | `Option<f64>` | degrees | Small-signal phase, converted to radians once. Left out, 0. | option (as `acmag`) | none |

The value the source forces is, by analysis (`vsrcload.c`): in the operating point and a DC sweep, `dc` times the source-stepping factor when `dc` is given, else the waveform at time 0, else 0; in a transient, the waveform at the time when there is one, else `dc`. The small-signal stimulus is `acmag · exp(j · acphase)`.

Read back: `i` (the branch current, A) and `p` (the power, W), as operating-point variables.

## `CurrentSource(p, n, waveform: Option<f64>)`

An independent current source, the same rules; the current flows from `p` through the source to `n`. ngspice: element `I` (`isrc/`).

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `dc` | `dc` | `Option<f64>` | A | DC value, with the rules of `VoltageSource::dc`. | option | none |
| `acmag` | `acmag`, `ac` | `Option<f64>` | A | Small-signal magnitude, with the rules of `VoltageSource::acmag`. | option | none |
| `acphase` | `acphase`, `ac` | `Option<f64>` | degrees | Small-signal phase. | option | none |
| `m` | `m` | `Option<f64>` | — | Parallel multiplier; left out, `multiplicity()`, else 1. Scales the DC, transient and small-signal values. | option | none |

## Ngspice parameters with no param

| ngspice | Device | Row of design §3.9 |
| --- | --- | --- |
| `pulse`, `sin` (alias `sine`), `exp`, `pwl`, `sffm`, `am`, `trnoise`, `trrandom`, and `r`, `td` of a PWL | vsrc, isrc | `waveform`: the waveform modules, and the connection `waveform` |
| `ac` (the vector) | vsrc, isrc | `ac-vector`: `acmag`, `acphase` |
| `distof1`, `distof2` | vsrc, isrc | `distortion`: refused, no `.disto` (§16.3) |
| `portnum`, `z0`, `pwr`, `freq`, `phase` | vsrc | `port-analysis`: refused, ports belong to the host's S-parameter analysis |
| `external`, `snd` | vsrc, isrc | `host-drive`: refused, a host drive (§23.1) |
| `sens_dc`, `sens_ac` | vsrc, isrc | `sens` |

## Decisions taken (T20, 2026-12-10)

1. **`acmag` and `acphase` are `Option<f64>`**, not `f64 = 0.0` as `interface-review.md` §4.1 has them: the map marks both `unresolved` and `vsrctemp.c` / `isrctemp.c` show why. A source with `acphase` given and `acmag` left out has magnitude 1 (ngspice's rule: the AC group is given, its magnitude defaults to 1), and a source with neither has magnitude 0. A plain default of 0.0 would make `acphase: 90.0` alone a silent zero stimulus.
2. **`dc` is `Option<f64>`** and its meaning when left out follows `vsrcload.c` (the first rule of the section above); it is not a default of 0, because a waveform's time-0 value is used when `dc` is left out.
3. **A source with neither `dc` nor a waveform** forces 0, as ngspice does ("DC 0 assumed", an informational message in ngspice, no warning record here).
4. **`m` of the current source scales the whole output**, per `isrcload.c`; the voltage source has none (ngspice has none).

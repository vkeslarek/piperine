# Interface page: source (`std::spice::source`)

The page of the family `source`: the independent sources, and (in later phases) the waveforms and the behavioural sources. Written by T20 from design §3, `interface-review.md` §4.1, `models/source.md`, `models/parameters.tsv` and the ngspice-47 files `vsrc/{vsrc,vsrcpar,vsrcload,vsrcacld,vsrctemp}.c`, `isrc/*`. Columns as in `passive.md`.

## `VoltageSource<W: Waveform + Fn() -> f64 = no_waveform>(p, n)`

An independent voltage source. ngspice: element `V` (`vsrc/`). The time-domain value is the template param `waveform`, one of the eight waveform modules of ngspice's functions (T33 to T35), each implementing the trait `Waveform`; left out, `no_waveform`, whose `Waveform::GIVEN` is false (spec-closure T518, §22.13 rule 15).

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `waveform` | `pulse`, `sin`, `exp`, `pwl`, `sffm`, `am`, `trnoise`, `trrandom` | `W = no_waveform {}` | V | The time-domain waveform, a template placed in the source's `analog` block. | default (`no_waveform` is none) | none |
| `dc` | `dc` | `Option<f64>` | V | DC value, used in the operating point and the DC sweep and scaled by source stepping. Left out with a waveform, the value in those analyses is the waveform at time 0; left out with none, 0. | option | none |
| `acmag` | `acmag`, `ac` | `Option<f64>` | V | Small-signal magnitude. Left out while `acphase` is given, 1; left out with neither given, 0. | option (unresolved in the map: `vsrctemp.c` sets 1 when the AC group is given without a magnitude) | none |
| `acphase` | `acphase`, `ac` | `Option<f64>` | degrees | Small-signal phase, converted to radians once. Left out, 0. | option (as `acmag`) | none |

The value the source forces is, by analysis (`vsrcload.c`): in the operating point and a DC sweep, `dc` times the source-stepping factor when `dc` is given, else the waveform at time 0, else 0; in a transient, the waveform at the time when there is one, else `dc`. The small-signal stimulus is `acmag · exp(j · acphase)`.

Read back: `i` (the branch current, A) and `p` (the power, W), as operating-point variables.

## `CurrentSource<W: Waveform + Fn() -> f64 = no_waveform>(p, n)`

An independent current source, the same rules; the current flows from `p` through the source to `n`. ngspice: element `I` (`isrc/`).

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `waveform` | `pulse`, `sin`, `exp`, `pwl`, `sffm`, `am`, `trnoise`, `trrandom` | `W = no_waveform {}` | A | The time-domain waveform, with the rules of `VoltageSource::waveform`. | default (`no_waveform` is none) | none |
| `dc` | `dc` | `Option<f64>` | A | DC value, with the rules of `VoltageSource::dc`. | option | none |
| `acmag` | `acmag`, `ac` | `Option<f64>` | A | Small-signal magnitude, with the rules of `VoltageSource::acmag`. | option | none |
| `acphase` | `acphase`, `ac` | `Option<f64>` | degrees | Small-signal phase. | option | none |
| `m` | `m` | `Option<f64>` | — | Parallel multiplier; left out, `multiplicity()`, else 1. Scales the DC, transient and small-signal values. | option | none |

## The waveforms (the `waveform` template of a source)

A waveform is a result module with params that implements `Waveform`: `VoltageSource(a, b) { waveform: pulse { v1: 0.0, v2: 1.0, tr: 1n, tf: 1n } }`. Each is named as ngspice's function, written out (`vsrc/vsrcload.c`). A time before `td` gives the value ngspice gives, said per module. ngspice takes the default of several params from the `.tran` card (the print step `CKTstep` and the stop time `CKTfinalTime`); a library module does not know either, so each such param is **required** (where ngspice's default is the print step) or **left out means never** (where it is the stop time), as `interface-review.md` §4.1 decided. What C3 makes of each: a corner of a waveform that is a time point (`pulse`, `piecewise_linear`) is scheduled with `at`, as ngspice's breakpoints.

### `pulse() -> f64`

ngspice `PULSE(V1 V2 TD TR TF PW PER NP)`: `v1` before `td` and between pulses, a linear rise to `v2` over `tr`, `v2` for `pw`, a linear fall over `tf`, repeating with period `per`; after `np` pulses `v1`.

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `v1` | `v1` | `f64`, required | V or A | Initial value. | required | none |
| `v2` | `v2` | `f64`, required | V or A | Pulsed value. | required | none |
| `td` | `td` | `f64 = 0.0` | s | Delay. | default | none |
| `tr` | `tr` | `f64`, required | s | Rise time (ngspice: the print step when 0 or left out). | required | `tr > 0.0` |
| `tf` | `tf` | `f64`, required | s | Fall time (ngspice: the print step when 0 or left out). | required | `tf > 0.0` |
| `pw` | `pw` | `Option<f64>` | s | Pulse width; left out, the pulse does not fall (ngspice: the stop time). | option | none |
| `per` | `per` | `Option<f64>` | s | Period; left out, the pulse does not repeat (ngspice: the stop time). | option | none |
| `np` | `np` | `Option<u32>` | — | Number of pulses (ngspice's seventh position); after them the value is `v1`. | option | none |

### `sine() -> f64`

ngspice `SIN(VO VA FREQ TD THETA PHASE)`: `vo + va·sin(2π·freq·(t − td) + phase)·exp(−(t − td)·theta)` after `td`, `vo + va·sin(phase)` before.

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `vo` | `vo` | `f64`, required | V or A | Offset. | required | none |
| `va` | `va` | `f64`, required | V or A | Amplitude. | required | none |
| `freq` | `freq` | `f64`, required | Hz | Frequency (ngspice: 1 over the stop time when 0 or left out). | required | `freq != 0.0` |
| `td` | `td` | `f64 = 0.0` | s | Delay. | default | none |
| `theta` | `theta` | `f64 = 0.0` | 1/s | Damping factor. | default | none |
| `phase` | `phase` | `f64 = 0.0` | degrees | Phase. | default | none |

### `exponential() -> f64`

ngspice `EXP(V1 V2 TD1 TAU1 TD2 TAU2)`: `v1` until `td1`, `v1 + (v2 − v1)(1 − e^(−(t − td1)/tau1))` until `td2`, then that plus `(v1 − v2)(1 − e^(−(t − td2)/tau2))`.

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `v1` | `v1` | `f64`, required | V or A | Initial value. | required | none |
| `v2` | `v2` | `f64`, required | V or A | Pulsed value. | required | none |
| `td1` | `td1` | `f64 = 0.0` | s | Rise delay (ngspice: the print step when 0 or left out; here 0 means the rise starts at 0). | default | none |
| `tau1` | `tau1` | `f64`, required | s | Rise time constant (ngspice: the print step when 0). | required | `tau1 > 0.0` |
| `td2` | `td2` | `f64`, required | s | Fall delay (ngspice: `td1` plus the print step when 0). | required | none |
| `tau2` | `tau2` | `f64`, required | s | Fall time constant (ngspice: the print step when 0). | required | `tau2 > 0.0` |

### `piecewise_linear<const N: usize>() -> f64`

ngspice `PWL(T1 V1 T2 V2 …) r=<t> td=<t>`: linear between the points, the first value before the first time, the last after the last; `r` repeats from the time `r` of the list; `td` delays the whole.

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `points` | the list | `[(f64, f64); N]`, required | s, V or A | The corners: time and value, times increasing. | required | none |
| `r` | `r` | `Option<f64>` | s | Repeat from this time of the list; left out, no repeat. | option | none |
| `td` | `td` | `f64 = 0.0` | s | Delay. | default | none |

### `frequency_modulated() -> f64`

ngspice `SFFM(VO VA FC MDI FM TD PHASEM PHASEC)`: `vo + va·sin(2π·fc·(t − td) + phasec + mdi·sin(2π·fm·(t − td) + phasem))` after `td`, **0** before (not `vo`); `mdi` is limited to `fc / fm` and not below 0.

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `vo` | `vo` | `f64`, required | V or A | Offset. | required | none |
| `va` | `va` | `f64`, required | V or A | Amplitude. | required | none |
| `fc` | `fc` | `f64`, required | Hz | Carrier frequency (ngspice: 5 over the stop time). | required | none |
| `mdi` | `mdi` | `f64 = 90.0` | — | Modulation index. | default | none |
| `fm` | `fm` | `f64`, required | Hz | Signal frequency (ngspice: 500 over the stop time when 0). | required | `fm != 0.0` |
| `td` | `td` | `f64 = 0.0` | s | Delay. | default | none |
| `phasem` | `phasem` | `f64 = 0.0` | degrees | Phase of the signal. | default | none |
| `phasec` | `phasec` | `f64 = 0.0` | degrees | Phase of the carrier. | default | none |

### `amplitude_modulated() -> f64`

ngspice `AM(VO VMO VMA FM FC TD PHASEM PHASEC)`: `vo + (vmo + vma·sin(2π·fm·(t − td) + phasem))·sin(2π·fc·(t − td) + phasec)` after `td`, **0** before.

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `vo` | `vo` | `f64`, required | V or A | Offset. | required | none |
| `vmo` | `vmo` | `f64`, required | V or A | Modulation offset. | required | none |
| `vma` | `vma` | `f64 = 1.0` | V or A | Modulation amplitude. | default | none |
| `fm` | `fm` | `f64`, required | Hz | Signal frequency (ngspice: 5 over the stop time). | required | none |
| `fc` | `fc` | `f64`, required | Hz | Carrier frequency (ngspice: 500 over the stop time). | required | none |
| `td` | `td` | `f64 = 0.0` | s | Delay. | default | none |
| `phasem` | `phasem` | `f64 = 0.0` | degrees | Phase of the signal. | default | none |
| `phasec` | `phasec` | `f64 = 0.0` | degrees | Phase of the carrier. | default | none |

### `transient_noise() -> f64`

ngspice `TRNOISE(NA NT NALPHA NAMP RTSAM RTSCAPT RTSEMT)`: a white noise of rms `na` sampled every `nt`, plus an optional 1/f part of exponent `nalpha` and amplitude `namp`, plus an optional random telegraph signal of amplitude `rtsam` with capture and emission times `rtscapt`, `rtsemt`.

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `na` | `na` | `f64`, required | V or A | RMS of the white noise. | required | none |
| `nt` | `nt` | `f64`, required | s | Time step of the noise samples. | required | `nt > 0.0` |
| `nalpha` | `nalpha` | `Option<f64>` | — | Exponent of the 1/f noise; with `namp`, makes the 1/f part. | option | `nalpha.is_none() \|\| (nalpha.unwrap_or(1.0) > 0.0 && nalpha.unwrap_or(1.0) < 2.0)` |
| `namp` | `namp` | `Option<f64>` | V or A | Amplitude of the 1/f noise, the deviation of the white sequence it filters. | option | `namp.is_none() \|\| namp.unwrap_or(1.0) > 0.0` |
| `nfmin` | — | `Option<f64>` | Hz | The lowest frequency the 1/f part follows: Kasdin's density is held from its angle to pi within 7.7e-4, the lowest of the 24 first-order sections `FLICKER_MARGIN` (50) under it (ngspice's noise has only the length of the run); left out, 1/(10^4 nt); from 1e-7/nt to under 0.5/nt, outside refused. | option | `nfmin.is_none() \|\| (nfmin.unwrap_or(1.0) * nt >= 1e-7 && nfmin.unwrap_or(1.0) * nt < 0.5)` |
| `rtsam` | `rtsam` | `Option<f64>` | V or A | Amplitude of the random telegraph signal. | option | none |
| `rtscapt` | `rtscapt` | `f64 = 0.0` | s | Mean capture time. | default | none |
| `rtsemt` | `rtsemt` | `f64 = 0.0` | s | Mean emission time. | default | none |
| `seed` | — | `u64 = 1` | — | Seed of the generator: a run is reproducible (ngspice seeds from the clock). | default | none |
| `dc` | the source's `DC` | `f64 = 0.0` | V or A | Added to the waveform, as `vsrcload.c` adds the `DC` of the card to `TRNOISE`. | default | none |

### `transient_random() -> f64`

ngspice `TRRANDOM(TYPE TS TD PARAM1 PARAM2)`: a value held for `ts` and redrawn at each step of `ts` from a distribution, after the delay `td`.

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `kind` | `type` | `RandomKind`, required | — | The distribution: `Uniform`, `Gaussian`, `Exponential`, `Poisson`. | required | none |
| `ts` | `ts` | `f64`, required | s | Time step of the draws. | required | `ts > 0.0` |
| `td` | `td` | `f64 = 0.0` | s | Delay. | default | none |
| `param1` | `param1` | `f64 = 1.0` | — | First parameter of the distribution (range, standard deviation, mean or lambda). | default | none |
| `param2` | `param2` | `f64 = 0.0` | — | Second parameter (offset or mean). | default | none |
| `seed` | — | `u64 = 1` | — | Seed of the generator. | default | none |
| `dc` | the source's `DC` | `f64 = 0.0` | V or A | Added to the waveform, as `vsrcload.c` adds the `DC` of the card to `TRRANDOM`. | default | none |

## `BehavioralVoltageSource<const V: usize, F: Fn([Electrical; V], BehavioralEnvironment) -> f64>(p, n, controls)` and `BehavioralCurrentSource<const V: usize, F: Fn([Electrical; V], BehavioralEnvironment) -> f64>(p, n, controls)`

ngspice element `B` (`asrc/`): a source whose value is an expression over node voltages; the expression is the law `value`, a function, closure or module with a result over the controls `controls: [Electrical; V]` and a `BehavioralEnvironment { time, temper, hertz }` (ngspice's `time`, `temper` and `hertz`), which the source calls in its `analog` block. A law with memory (an `idt`) is a module, whose call the source places. The value is scaled by the factor of `asrcload.c`: `(1 + tc1·ΔT + tc2·ΔT²)` (its reciprocal when `reciproctc`) times `m` (divided by it when `reciprocm`), `ΔT` the device's temperature less 300.15 K, which ngspice-47 hard-codes (its own FIXME), and by the source-stepping factor in the operating point of a transient. The voltage source forces `v(p, n)`; the current source drives `i(p, n)` from `p` through the source to `n`.

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `value` | `v`, `i` | `F` | V or A | The law over the controls and the environment. | required | none |
| `temp` | `temp` | `Option<f64>` | °C | Temperature of this instance. | option | none |
| `dtemp` | `dtemp` | `f64 = 0.0` | K | Added to the run's temperature when `temp` is not given. | default | none |
| `tc1` | `tc1` | `f64 = 0.0` | 1/K | First-order temperature coefficient. | default | none |
| `tc2` | `tc2` | `f64 = 0.0` | 1/K² | Second-order temperature coefficient. | default | none |
| `reciproctc` | `reciproctc` | `bool = false` | — | The temperature factor divides instead of multiplies. | default | none |
| `m` | `m` | `Option<f64>` | — | Multiplier; left out, `multiplicity()`, else 1. | option | none |
| `reciprocm` | `reciprocm` | `bool = false` | — | The multiplier divides instead of multiplies. | default | none |

## Ngspice parameters with no param

| ngspice | Device | Row of design §3.9 |
| --- | --- | --- |
| `pulse`, `sin` (alias `sine`), `exp`, `pwl`, `sffm`, `am`, `trnoise`, `trrandom`, and `r`, `td` of a PWL | vsrc, isrc | `waveform`: the waveform modules, and the template param `waveform` |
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
5. **The `.tran` defaults.** Where ngspice defaults a waveform param from the print step it is required here (`tr`, `tf`, `tau1`, `td2`, `tau2`); where from the stop time it is "never" (`pw`, `per`) or required (`freq`, `fc`, `fm`). `td1` of `exponential` is `0.0`, not the print step: ngspice takes the print step when `td1` is 0 or left out, which the library cannot read, so a twin that sets `td1` to 0 in ngspice sets it to the print step in the library.
6. **`sine`'s `freq` and `sffm`'s `fm` are refused at 0**, where ngspice takes a default from the stop time.
7. **The temperature of a behavioural source** is `device_kelvin(temp, dtemp)` less 300.15, ngspice-47's hard-coded reference, not `tnom`; the page keeps it (design §1: the source is the reference).

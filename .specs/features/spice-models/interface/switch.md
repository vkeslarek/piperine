# Interface page: switch (`std::spice::switch`)

The two ideal switches. Written by T40 from design §3, `interface-review.md`, `models/switch.md`, and the ngspice-47 files `sw/*` and `csw/*`. Columns as in `passive.md`.

## `VoltageControlledSwitch(p, n, cp, cn)`

ngspice: element `S`, model `sw`. A resistance between `p` and `n` of `ron` when the switch is closed and `roff` when it is open, closed above the threshold `vt` of `v(cp, cn)` and open below it, with the hysteresis `vh` around the threshold: closing at `vt + vh` and opening at `vt − vh`; between them it keeps its state. The state is a `Bit` changed by reactions on located crossings. At the operating point a control inside the band of a `vh <= 0`, its edges `vt ± |vh|` included, closes the switch (ngspice's `swload.c` reads a zeroed state there); so the default model (`vt = 0`, `vh = 0`) with a control of exactly 0 is closed.

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `vt` | `vt` | `f64 = 0.0` | V | Threshold voltage. | default | none |
| `vh` | `vh` | `f64 = 0.0` | V | Hysteresis voltage; a negative value is the inverted band of `swload.c`. | default | none |
| `ron` | `ron` | `f64 = 1.0` | Ω | Resistance when closed (ngspice: given as a resistance, held as the conductance `1 / ron`; default 1 mho). | default | `ron > 0.0` |
| `roff` | `roff` | `Option<f64>` | Ω | Resistance when open; left out, `1 / gmin` of the run (ngspice: the conductance `gmin`). | computed default | `roff > 0.0` |
| `initial` | `on`, `off` | `SwitchInitial = SwitchInitial::Off` | — | The state in the operating point before the control is read: `SwitchInitial::On` is ngspice's `on`; `Off` is its `off` and the default. | default | none |

## `CurrentControlledSwitch(p, n, sp, sn)`

ngspice: element `W`, model `csw`. As the voltage-controlled switch, controlled by `i(sp, sn)`, the flow of the device's own sensing branch (a short of 0 V): closed above `it + ih`, open below `it − ih`; at the operating point a control inside the band of an `ih <= 0`, edges included, closes it, as for the voltage-controlled switch.

| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |
| --- | --- | --- | --- | --- | --- | --- |
| `it` | `it` | `f64 = 0.0` | A | Threshold current. | default | none |
| `ih` | `ih` | `f64 = 0.0` | A | Hysteresis current. | default | none |
| `ron` | `ron` | `f64 = 1.0` | Ω | Resistance when closed. | default | `ron > 0.0` |
| `roff` | `roff` | `Option<f64>` | Ω | Resistance when open; left out, `1 / gmin` of the run. | computed default | `roff > 0.0` |
| `initial` | `on`, `off` | `SwitchInitial = SwitchInitial::Off` | — | The state in the operating point before the control is read. | default | none |

## Ngspice parameters with no param

| ngspice | Device | Row of design §3.9 |
| --- | --- | --- |
| `pos_node`, `neg_node` (instance) | sw | `node-vector`: the ports |
| `control` (the name of the sensing source) | csw | `control-port`: the ports `sp`, `sn` (D11) |
| `on`, `off` | sw, csw | `switch-state`: the param `initial` |
| the type keywords `sw`, `csw` of the model card | sw, csw | the module (there is no polarity) |

## Decisions taken (T40, 2026-12-11)

1. **`SwitchInitial` is an enum of the module's file**, `On` and `Off`: two flags `on`, `off` that exclude each other are one choice. The default `Off` is ngspice's (no flag).
2. **`ron` is a resistance, as the manual says**, and `roff` too; ngspice's defaults are conductances (1 mho and `gmin`), so `ron = 1.0` and `roff` left out is `1 / gmin`. A value of 0 or a negative resistance is refused by `where` (ngspice divides by it).
3. **Noise**: the thermal noise of the present resistance is the family's open question SC1 (a noise density that reads an `Option` or a function); the switch task that adds it waits for it.

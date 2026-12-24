# Lane `pins` (T20 to T24): findings

## PARA REVISÃO

1. **A pad counts changes of level, not every crossing.** Design §3.6 adds to `edge` at each `above`; a pad that rises past `vih`, dips to between the thresholds and rises again would count two rising edges with no falling one. `McuPadCell` and `McuLogicPin` count a change between low and high only.
2. **The core watches a pad a microstep late**, so a crossing in that microstep changes `level` and is not counted. `EdgeDetector` takes a level that changed against the parity of the count as one edge more (agreed with `styles`). Its first run must see the level of this instant: a caller of `handle().change(start)` that ran ahead of the circuit waits for the instant first; nothing in `EdgeDetector::start` can do it (documented there).
3. **Analog mode on return** (not in the design): when `sense` goes back to 1 the pad takes its level from its voltage, with no edge counted; between the thresholds it stays unknown. Without it a pad at 3.3 V would read unknown (against PAD-08).
4. **`timax`** (R3): each excess takes a number and schedules it `timax` later; it reports if no newer excess began and the current is still over `imax`. No fourth unknown a pad.
5. **Costs**: taking a pin, and changing the mode of a flex pin, is one `Register` call; a write is committed at the firmware time and then costs a `PinWrite`; a read costs a `PinRead` after its sample.
6. **Flex pin**: a level written while an input is kept and costs the call; `set_as_output` leaves the pull as it was; `set_as_open_drain` releases the pin (level high).
7. `EdgeDetector::source` is `Pin(pin, edge)` of the edges watched for, or watched for last (`Rising` before the first `start`).
8. **The generic package** is `GenericPins` and `GenericPackage<F>` (`std/mcu/chip.msl`): 64 pins, ADC on 0 to 15, DAC on 16 to 19, `vdd` as reference. It forwards no param but the firmware.
9. The library `mcu_pins` has one case (pin 18 of an 18-pad chip), so no pad chooses it.

## Re-pins of the ported tests

- Thresholds of the triangle: `vih`/`vil` of the supply (2.31 V, 0.99 V) in place of `vth` ± `hyst`/2.
- `FlexToggle` is a new firmware: its instants are 2, 1004, 2008, 2009 and 3011 µs, and its open-drain step has no pull.
- A narrower ADC (`adc_bits: 10` against a description of 12) is now refused at load; the test changes the reference node instead.
- With `vss` at 0.5 V the converters' full scale is 2.8 V (the reference is `vdd` over `vss`), not the old `vref` of 3.3 V.
- `X` and `Z` are the code 2 through `std::mcu::PadLevel::code`.

## Not covered

- The edge count of the digital form (`McuLogic`) has no test.
- The package test forms the pin names itself: `piperine-language` has no dependency on `piperine-embedded`.

## Faults in files of other lanes

- **A DAC channel nobody uses loads its pad by `rdac`** (`std/mcu/dac.msl`, `McuDacOutput`, code 0): on the generic chip pads 16 to 19, on the ESP32 25 and 26. Minimal case: `Mcu` with `dac: [pad[16]]`, a firmware that drives pad 16 high and takes no DAC, no load: the pad sits at 3.3·1000/1025 = 3.22 V, and a pull-up of 45 kΩ on it released reads 3.3·1000/46000 = 0.07 V, low.

# Lane `converters`: findings

T25, T27 and T28 written by the lane's author; T26 (the sequencer) and the leak of the input by the author of `styles`.

## Proved, and not

- `cargo check -p piperine-mcu -p piperine-mcu-fixtures -p piperine-api --tests --examples` at e1d69e997: no warning. No test ran; nothing of the drivers ran.
- `McuAdcInput` of this branch ran in a scratch package with the trunk's binary: the codes of the settling (1765, 2047), formula, reference and INL tests are the ones written in them; the noise sequences are those of the generator (SplitMix64, Box-Muller); 0 V of reference writes the two records and fails the run.
- The drivers, the DAC tests, the firmware `mcu_converters` and `converters::a_triggered_conversion_starts_at_the_tick_of_its_event` wait for T11, T14, T22, T26, T29, T31, T51 and T52.
- The commit of T27 (5ec06e7d1) does not build alone: the import of `Chip` in `drivers/adc.rs` is in the commit of T28.

## PARA REVISÃO

1. A stream's buffer holds 1024 codes: neither the trait nor the description gives a depth (`design.md` §2.4 names "stream buffers", `ChipDescription` has none).
2. `AdcSequencer::stream` takes the period in ticks, so a rate that does not divide a second is rounded up (3 kHz at 1 ns: 333334 ticks).
3. A stream is refused (`ConfigError::OutOfRange`, sample rate) when `rate * inputs` passes the converter's maximum, or a round (sample and conversion of each input) does not fit its period.
4. A sequence or stream over two converters is `PinCannot` on the first pin of the other; no input is `OutOfRange` of the channel count; a sequence read into a buffer of another length panics.
5. `Triggered::next` drops the conversions that ended before the call and waits for the next one. `Triggered::latest` costs a call of the kind register, so a loop that only asks it still advances time.
6. A read released by the stop of the run gives 0 (the stream leaves the buffer as it was).
7. The ADC driver turns the pad's receiver off; the DAC driver leaves it as it is. A DAC write is a call of the kind register.
8. INL is straight between 0, the three values at 1/4, 1/2, 3/4, and 0 at full scale.
9. ADC-09: a message of `fatal` holds no number (§22.6), so the run writes the record `adc_reference` (`volts`) and then `fatal`; both carry the converter's instance. The stream name is new: T69 should name it in the spec.
10. The input of `McuAdcInput` leaks to `vss` through its `roff` (1 TOhm by default), always, so a channel nothing is wired to reads 0 V instead of failing the operating point with `E0503`. Behind 50 kOhm it takes one part in 20 million: under 0.0002 of a 12-bit code, and no code written in the tests moves. A lower `roff` makes the leak larger with the switch's.
11. The sequencer asks for a conversion ahead when the end of its sample is within the window, so a conversion is one meeting with the solver; with a pad watched it is two.
12. A trigger that comes before the conversion of the last one has started is a panic naming the pin: the converter is too slow for its events. A chip drops the event.
13. A triggered request keeps its last code alone for `take`. A stream with no room loses whole rounds, and `take` gives one `StreamOverrun` in their place, then the rounds after it. A round due while the last one still waits for the converter is lost the same way.
14. An answer of another number, or none, at the end of a conversion is a panic of the firmware naming the number, the channel and both ticks.
15. A number the channel already answers is skipped: after a restart the numbers count from 0 again, and the old answer 1 would pass for the new conversion 1.
16. The sampling capacitor is written by its charge (`charge(q) +> csample * v(held, vss)`, `ddt(q)`): the same value, tested against the tolerance of a charge and not of a voltage, so in fewer steps.
17. A DAC no firmware has is off its pad (`roff`, 1 TOhm, to `vss`). `dac_code` carries it in bit 31, so `McuIo` keeps its shape and the reset's 0 is "off"; the driver sets the bit when it takes the channel, at code 0. Taking a DAC output is now a call of the kind register, as taking a pin is. `design.md` §3.6 still shows the cell without the bit, and rule 8 of spec §22.15 is T69's.

## Agreed with other lanes

- With `modulators`: `Simulated::shared_peripheral::<PwmTimer>` is keyed `k` for `Timer k` and `peripherals.timers + k` for `PowerTimer k`. The counter starts at the first `configure`, tells its events at duty 0 and with outputs disabled, and calls the listener inside `PwmTimer::advance`.
- With the writer of T26 (`styles`): `take` gives each round once and ends in `None`; `is_done` implies `take` is `Some`; `cancel` accepts a finished request (the driver calls it after every one-shot and sequence).

## For the guards

No new glossary row seen as needed; new type names: `McuTransfer` (MSL), `AdcResolution`, `AdcTimes`, `AdcSetting`, `ConverterBench`, `ConverterTable`, `PrintedLines`, `ConverterCases`, `CentreSampled`.

## Faults

1. (Closed by item 10.) An ADC channel whose node has nothing else on it fails the operating point: `E0503` on `alone` (run with the trunk's binary). At the static point `McuAdcInput` ties `held` to `vss` and contributes nothing on `pad`. A package that ties channels to pads (the pad cell's `rleak`) is not affected; a `Mcu` given `adc` nodes of its own, with an unused one, is. The benches of this lane tie every channel to a source. A leak `i(pad, vss)` of `roff`, as `McuPinLeak` (R5), closes it.

   ```
   module Top() {
       signal rail: Electrical;
       signal alone: Electrical;
       signal sample: Bit<u8> = 0;
       signal convert: Bit<u32> = 0;
       signal done: Bit<u32>;
       signal code: Bit<u32>;
       let supply = Supply(rail) { volts: 3.3 };
       let channel = McuAdcInput(sample, convert, done, code, alone, rail, gnd);
   }
   ```

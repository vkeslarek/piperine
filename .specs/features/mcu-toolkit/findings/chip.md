# Lane `chip`: findings

## PARA REVISÃO

1. **The bench supply does not build for the ESP32.** Its firmware (the approved listings) asks `ProvidesTriggeredAdc`;
   DUO-02 and T58 give `Esp32` GPIO, I2C, UART, one-shot ADC and power PWM only, and `esp-hal` 1.3.0 has no ADC
   trigger from the MCPWM. DUO-01 is therefore not met by `examples/bench_supply/esp32`. The firmware was left as
   the listings have it and no trigger was faked in software. Two ways out, for the user: the support crate gets a
   triggered ADC (it has to be shown that the classic ESP32 can do it in hardware), or the example samples one-shot.
2. `power_timers` of the module is 2, one per MCPWM unit, not the six timers of the silicon: the crate drives one
   operator per unit, and the simulator must not accept a timer the chip half refuses.
3. The limit is judged against the estimate, and where no factor is known against the host's raw bytes. So
   `enforce_limits` can fail a run on host numbers. The record's state says `not calibrated`.
4. "Built with optimisation" is told by the debug assertions of `piperine-mcu` in the library; the state of a record
   ends in `(debug)` or `(release)`.
5. A sample time other than the default is refused by `Esp32`'s one-shot ADC (`esp-hal` sets none).
6. The I2C "target acknowledges" check writes one byte 0 to the target; the jig's device has to take it.
7. A failed check's line ends in the name of its jumper, so that a wire taken off the board is named (spec,
   independent test of CNF).
8. The description has no place for "no pull resistor": GPIO34 to 39 accept a pull in the simulator and have none.

## Rows needed in manifests (a lane edits none)

Without them `mcu_conformance`, `piperine-mcu size` and `coverage.rs` do not build. They were added to type-check
and taken out again.

- `crates/piperine-mcu/Cargo.toml`, `[dependencies]`: `piperine-embedded-esp32 = { path = "../piperine-embedded-esp32" }`
  (`command/size.rs` needs the chips' limits). If `boundaries` forbids a core crate a support crate, `size` needs
  another source of them: that is a decision, not a row.
- `crates/piperine-mcu/Cargo.toml`, `[dev-dependencies]`: `piperine-mcu-fixtures = { path = "../piperine-mcu-fixtures" }`
- `crates/piperine-mcu-fixtures/Cargo.toml`, `[dev-dependencies]`: `piperine-embedded-esp32 = { path = "../piperine-embedded-esp32" }`

## Wiring needed in files of the lane `kernel` (T62)

Nothing calls the marks. Until it does, the four session tests of limits fail.

- On the firmware's thread, before the firmware runs: `let (marks, records) = LimitMarks::start(F::DESCRIPTION);`,
  each `record.bytes()` written on `RecordStream::Limits`.
- At each call of the chip: the records of `marks.risen()`, the same way.
- `CoreSettings::check` (`device.rs`) no longer refuses `enforce_limits`. For each record, `record.excess()` is
  `Some(message)` when over the limit: a warning, or with `enforce_limits` a fault of the run with that message.

## With the lane `wires`

`std::bus::UartEnd` of `mcu/wires` (86374ff8b) has eight ports and pulls the chip's RX low only. The jig board of
`session/mcu_chip.rs` and `examples/bench_supply/board/benches/board.msl` are written for it, each with a 10 kohm
pull-up on the chip's RX. On `mcu/chip` alone they do not check (the old `UartEnd` has five ports).

## Type-checked

`cargo check --tests` of `piperine-embedded`, `piperine-embedded-esp32` (without `chip`), `piperine-mcu` and
`piperine-api`, and `piperine-mcu-fixtures` with its examples and the two bench-supply crates, with the three manifest
rows added: no error, no warning. `piperine check` (the trunk binary) on a copy of `std::mcu`, `std::bus` and the
boards: ok.

## Not compiled, not run

- **The chip half of `piperine-embedded-esp32` (`chip`, `taken`, `adc`, `power_pwm`), its `binaries/conformance`
  and `examples/bench_supply/esp32` were never compiled**: nothing here has the Xtensa toolchain. They are written
  from the published sources of `esp-hal` 1.3.0. Nothing is claimed to run.
- The two binaries declare no application descriptor (`esp-bootloader-esp-idf`), and
  `examples/bench_supply/esp32/src/main.rs` (phase 1's, not this lane's to edit) has no panic handler either.
- No test was run (the lane type-checks; T66 runs). The simulated drivers the tests need are other lanes'.

## What the chip half does that a reader should know

- A disabled power PWM takes its idle levels at the next zero of the counter: `esp-hal` exposes no force register.
- An edge-aligned PWM with `UpdatePoint::PeriodCentre` is refused (`ConfigError::Native(4)`).
- The UART has the 128 bytes of hardware buffer; a longer `receive_buffer` is refused.
- One ADC input per chip: the driver of `esp-hal` owns the converter.
- `set_frequency` keeps the duty in counts.

## Items of `esp-hal` 1.3.0 used, and the file each was read in (`src/`)

| Item | File |
| --- | --- |
| `gpio::{Input, Output, Flex, InputConfig, OutputConfig, DriveMode, Pull, Level, AnyPin::steal}` | `gpio/mod.rs` |
| `AnyPin` as `PeripheralInput` and `PeripheralOutput` | `gpio/mod.rs` |
| `delay::Delay` as `DelayNs` | `delay.rs` |
| `time::{Instant, Duration, Rate}` | `time.rs` |
| `i2c::master::{I2c, Config, SoftwareTimeout}` | `i2c/master/mod.rs` |
| `uart::{Uart, Config, DataBits, Parity, StopBits}` | `uart/mod.rs`; its `embedded-io` 0.7 impls in `uart/compat.rs` |
| `analog::adc::{Adc, AdcConfig::enable_pin, AdcPin, Attenuation, read_oneshot, Error}` | `analog/adc/mod.rs`, `analog/adc/esp32.rs` |
| `mcpwm::{McPwm, PeripheralClockConfig, PwmPeripheral}` | `mcpwm/mod.rs` |
| `mcpwm::operator::{DeadTimeCfg, LinkedPins, PwmActions, PwmPinConfig, PwmUpdateMethod, UpdateAction}` | `mcpwm/operator.rs` |
| `mcpwm::timer::{Timer, PwmWorkingMode, PeriodUpdatingMethod}` | `mcpwm/timer.rs` |
| `Peripherals`' `steal` of `I2C0/1`, `UART0..2`, `ADC1`, `MCPWM0/1`, `GPIOn` | the generated peripheral singletons (not read item by item) |

## Numbers of the module

Sources: the module datasheet v2.1 and the ESP32 series datasheet v5.3; table or section beside each number in
`description.rs` and `std/mcu/esp32.msl`. Provisional (in neither): the APB and MCPWM clocks, the ADC's shortest
sample time, conversion time and full scale, `tr`, the sampling capacitor and switch, the DAC's output resistance,
the brown-out level, the call costs. `ron` is an estimate from table 15.

## Guards

No row or word added by hand; the guards were not run. Names new to the tree: `PwmJumpers`, `I2cJumpers`,
`Report`, `GpioChecks`, `ConverterChecks`, `ModulatorChecks`, `BusChecks`, `Waveform`, `Calibration`, `OwnSymbols`,
`LimitState`, `Timebase`, `Esp32Leg`, `Esp32Jig`, the `Second*` types of the contract test. `firmware_heap.rs` has a
`thread_local!`, the standard library's macro.

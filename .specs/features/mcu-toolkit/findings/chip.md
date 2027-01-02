# Lane `chip`: findings

## PARA REVISÃO

1. **The approved bench supply firmware changed** (decided by the coordinator for the user: it must build on both
   sides, DUO-01, and an example a user copies has no `unsafe`). It asked `ProvidesTriggeredAdc`, which the ESP32 cannot
   give. The handler of the PWM's mid-period interrupt now sets an atomic flag, and the loop starts the one-shot
   conversion as its first act on seeing it. The styles lane's drivers give no blocking wait for an interrupt that both
   chips have, so the loop polls the flag with a 100 ns delay. Both firmware texts are at the end of this file.
   - **The sample is later** than a hardware trigger's by the latency and the loop's reaction. In the simulator, by the
     code and not run: the loop is waiting when the interrupt comes (it waits for the next centre, never takes one that
     passed), so the one-shot opens at most 100 ns after the centre, the poll's step. On the chip nothing was measured
     and no number is claimed. A chip with a hardware trigger uses `ProvidesTriggeredAdc`.
   - **The loop does not close every period.** In the simulator a conversion, the 3 us of the control and the writes do
     not fit in 5 us, so it closes every other period. On the chip it closes every few periods: the one-shot of
     `esp-hal` is slower than 5 us (expected from its being software-started through the RTC controller; not measured).
     The interrupt itself still comes at 200 kHz; whether the chip keeps up was not measured.
   - **The gains (8, 1, >>9) are provisional** until T66 simulates them; they replace (6, 1, >>4). By the averaged model
     `findings/chip_loop_model.py` (22 uH, 47 uF, 5 ohm, resonance 5 kHz, Q 7) the old gains oscillate at full swing
     even at one update a period, and the new ones hold 6.23 to 6.44 V from 5 ms with one update in one, two or three
     periods. A hand model, not the simulator.
   - A report is now every 10 ms of `uptime_us`, not every 2000 periods.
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
8. `PinDescription` has `has_pull` now (false on GPIO34 to 39), `ChipDescription::check_pull` and
   `ConfigError::NoPull`. The simulator's `drivers/gpio.rs` (lane `pins`) and `Esp32` refuse by it. The listing
   `artifact/listings/description.rs` has no `has_pull`.
9. `size` reads `crates/piperine-embedded-esp32/limits.txt`, built into the program with `include_str!`: no manifest row,
   and `--chip <name>` stays as T63 says. A test of the support crate holds the file to the description.

## Rows needed in manifests (a lane edits none)

Without them `mcu_conformance` and `coverage.rs` do not build. They were added to type-check and taken out again.

- `crates/piperine-mcu/Cargo.toml`, `[dev-dependencies]`: `piperine-mcu-fixtures = { path = "../piperine-mcu-fixtures" }`
- `crates/piperine-mcu-fixtures/Cargo.toml`, `[dev-dependencies]`: `piperine-embedded-esp32 = { path = "../piperine-embedded-esp32" }`

## For the join: `piperine-mcu` does not compile at `mcu/join` (77b8f9c15)

`drivers/asynch/i2c.rs` and `drivers/asynch/spi.rs` each miss `use crate::drivers::DriverHandle;` (11 errors), and
`asynch/spi.rs` (lines 167 and 172) calls `SimulatedSpi::idle`, which does not exist (2 errors). `mcu/join` is merged
into this branch for `drivers/gpio.rs`; the two `use` lines and a stub `idle` were added to type-check and taken out.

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

`cargo check --lib --bins --tests --examples` of `piperine-embedded`, `piperine-embedded-esp32` (without `chip`),
`piperine-mcu`, `piperine-mcu-fixtures`, `piperine-api` and the two bench-supply crates, with the manifest rows and the
two `use` lines and the stub above: no error, no warning. After the flag replaced `sampler.rs`, only
`bench-supply-firmware` was checked again: no error, no warning. `piperine check` (the trunk binary) on a copy of `std::mcu`, `std::bus` and the
boards: ok (before this round; no MSL changed since).

## Not compiled, not run

- **The chip half of `piperine-embedded-esp32` (`chip`, `taken`, `adc`, `power_pwm`, `interrupts`), its `binaries/conformance`
  and `examples/bench_supply/esp32` were never compiled**: nothing here has the Xtensa toolchain. They are written
  from the published sources of `esp-hal` 1.3.0. Nothing is claimed to run.
- The two binaries declare no application descriptor (`esp-bootloader-esp-idf`), and
  `examples/bench_supply/esp32/src/main.rs` (phase 1's, not this lane's to edit) has no panic handler either.
- No test was run (the lane type-checks; T66 runs). The simulated drivers the tests need are other lanes'.

## What the chip half does that a reader should know

- `interrupts` sets the MCPWM's `int_ena` and `int_clr` itself, since `esp-hal` 1.3.0 exposes none of them. It raises
  the start and the centre of a power PWM's period alone; every other source panics. The vector is not in IRAM.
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
| `interrupt::{bind_handler, InterruptHandler, Priority}`, `peripherals::Interrupt` | `interrupt/mod.rs`, `peripherals/mod.rs` |
| `MCPWM0::regs`, `int_st`, `int_clr`, `int_ena` with `timer0_tez`, `timer0_tep` | `peripherals/mod.rs`; `esp32` 0.43.0 `mcpwm0/` |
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

## The bench supply firmware, old (approved)

`firmware/src/lib.rs`:

```rust
//! The firmware of a bench supply: a voltage loop closed at each period of a synchronous buck, and its telemetry. One
//! source for the simulator and the ESP32: it names capabilities, never a chip.

#![no_std]
#![deny(missing_docs)]

pub mod boards;
pub mod control;

use piperine_embedded::adc::{AdcConfig, TriggeredAdc};
use piperine_embedded::bus::{I2cConfig, UartConfig};
use piperine_embedded::hal::digital::OutputPin;
use piperine_embedded::hal::pwm::SetDutyCycle;
use piperine_embedded::io::Write;
use piperine_embedded::power_pwm::{Alignment, DeadTime, PowerPwm, PowerPwmConfig, PwmEvent, UpdatePoint};
use piperine_embedded::{Hertz, Level, ProvidesGpio, ProvidesI2c, ProvidesPowerPwm, ProvidesTriggeredAdc, ProvidesUart};
use sht4x::{Precision, Sht4x};

use crate::boards::Wiring;
use crate::control::VoltageLoop;

/// The supply.
pub struct Supply;

impl Supply {
    /// Runs the supply on `chip`, wired as `wiring` says. A chip without one of the capabilities does not build.
    pub fn run<C>(mut chip: C, wiring: &Wiring) -> !
    where
        C: ProvidesGpio + ProvidesPowerPwm + ProvidesTriggeredAdc + ProvidesI2c + ProvidesUart,
    {
        let modulator = PowerPwmConfig::default()
            .with_frequency(Hertz::kilo(200))
            .with_alignment(Alignment::Centre)
            .with_dead_time(DeadTime::symmetric_ns(50))
            .with_update(UpdatePoint::PeriodStart);
        let mut pwm = chip.power_pwm(wiring.timer, wiring.gate, &modulator).expect("the timer and the pins of the PWM");

        // The timer itself starts each conversion, at the centre of the period: far from the switching edges.
        let centre = pwm.trigger(PwmEvent::PeriodCentre);
        let sampling = AdcConfig::default().with_sample_time_ns(500);
        let mut sense = chip.triggered_adc(wiring.vout, centre, &sampling).expect("the ADC input");

        let mut enable = chip.output(wiring.enable, Level::Low).expect("the enable of the driver");
        let bus = chip.i2c(wiring.i2c, &I2cConfig::default().with_frequency(Hertz::kilo(400))).expect("the I2C bus");
        let mut port = chip.uart(wiring.uart, &UartConfig::default()).expect("the serial port");
        let mut delay = chip.delay();
        let mut sensor = Sht4x::new(bus);

        let mut control = VoltageLoop::new(2482, pwm.period_counts());
        pwm.enable_outputs();
        let _ = enable.set_high();

        let mut periods = 0_u32;
        loop {
            let code = sense.next().expect("a conversion each period");
            let duty = control.step(code);
            chip.spend_us(3);
            let _ = pwm.leg(0).set_duty_cycle(duty);
            periods = periods.wrapping_add(1);
            if periods.is_multiple_of(2_000) {
                match sensor.measure(Precision::High, &mut delay) {
                    Ok(reading) => {
                        let millidegrees = reading.temperature_milli_celsius();
                        let _ = writeln!(port, "vout={code} t={millidegrees}");
                        if millidegrees > 85_000 {
                            pwm.disable_outputs();
                        }
                    }
                    Err(_) => {
                        let _ = writeln!(port, "vout={code} t=?");
                    }
                }
            }
        }
    }
}
```

`control.rs` had `PROPORTIONAL = 6`, `INTEGRAL = 1`, `SHIFT = 4`.

## The bench supply firmware, new

`firmware/src/lib.rs`:

```rust
//! The firmware of a bench supply: a voltage loop over a synchronous buck, and its telemetry. One source for the
//! simulator and the ESP32: it names capabilities, never a chip.
//!
//! The loop converts at the centre of a period, far from the switching edges. The timer raises an interrupt there, whose
//! handler sets a flag, and the loop starts the one-shot conversion as soon as it sees it: what every chip with both has.
//! The sample is late by the interrupt's latency and the loop's reaction. A chip whose timer starts its converter in
//! hardware has no such delay: a firmware for it takes `ProvidesTriggeredAdc` and `PowerPwm::trigger`.

#![no_std]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

pub mod boards;
pub mod control;

use core::sync::atomic::{AtomicBool, Ordering};

use piperine_embedded::adc::{AdcConfig, OneShot};
use piperine_embedded::bus::{I2cConfig, UartConfig};
use piperine_embedded::hal::delay::DelayNs;
use piperine_embedded::hal::digital::OutputPin;
use piperine_embedded::hal::pwm::SetDutyCycle;
use piperine_embedded::interrupt::{InterruptSource, InterruptTable};
use piperine_embedded::io::Write;
use piperine_embedded::power_pwm::{Alignment, DeadTime, PowerPwm, PowerPwmConfig, PwmEvent, UpdatePoint};
use piperine_embedded::{Hertz, Level, ProvidesAdc, ProvidesGpio, ProvidesI2c, ProvidesInterrupts, ProvidesPowerPwm, ProvidesUart};
use sht4x::{Precision, Sht4x};

use crate::boards::Wiring;
use crate::control::VoltageLoop;

/// Set by the interrupt at the centre of a period.
static CENTRE: AtomicBool = AtomicBool::new(false);

/// The time between two reports, in microseconds.
const REPORT_EVERY_US: u64 = 10_000;

/// The supply.
pub struct Supply;

impl Supply {
    /// Runs the supply on `chip`, wired as `wiring` says. A chip without one of the capabilities does not build.
    pub fn run<C>(mut chip: C, wiring: &Wiring) -> !
    where
        C: ProvidesGpio + ProvidesPowerPwm + ProvidesAdc + ProvidesInterrupts + ProvidesI2c + ProvidesUart,
    {
        let modulator = PowerPwmConfig::default()
            .with_frequency(Hertz::kilo(200))
            .with_alignment(Alignment::Centre)
            .with_dead_time(DeadTime::symmetric_ns(50))
            .with_update(UpdatePoint::PeriodStart);
        let mut pwm = chip.power_pwm(wiring.timer, wiring.gate, &modulator).expect("the timer and the pins of the PWM");

        let centre = InterruptSource::Pwm(pwm.trigger(PwmEvent::PeriodCentre));
        let mut sense = chip.adc(wiring.vout, &AdcConfig::default()).expect("the ADC input");

        let mut enable = chip.output(wiring.enable, Level::Low).expect("the enable of the driver");
        let bus = chip.i2c(wiring.i2c, &I2cConfig::default().with_frequency(Hertz::kilo(400))).expect("the I2C bus");
        let mut port = chip.uart(wiring.uart, &UartConfig::default()).expect("the serial port");
        let mut delay = chip.delay();
        let mut sensor = Sht4x::new(bus);

        let mut control = VoltageLoop::new(2482, pwm.period_counts());
        chip.interrupts().on(centre, Supply::at_centre);
        chip.interrupts().enable(centre);
        pwm.enable_outputs();
        let _ = enable.set_high();

        let mut report_at = chip.uptime_us() + REPORT_EVERY_US;
        loop {
            // The next centre, not one that passed while the loop was busy: a late conversion would fall anywhere in a period.
            CENTRE.store(false, Ordering::Release);
            while !CENTRE.load(Ordering::Acquire) {
                delay.delay_ns(100);
            }
            let code = sense.read().expect("a conversion");
            let duty = control.step(code);
            chip.spend_us(3);
            let _ = pwm.leg(0).set_duty_cycle(duty);
            if chip.uptime_us() >= report_at {
                match sensor.measure(Precision::High, &mut delay) {
                    Ok(reading) => {
                        let millidegrees = reading.temperature_milli_celsius();
                        let _ = writeln!(port, "vout={code} t={millidegrees}");
                        if millidegrees > 85_000 {
                            pwm.disable_outputs();
                        }
                    }
                    Err(_) => {
                        let _ = writeln!(port, "vout={code} t=?");
                    }
                }
                report_at = chip.uptime_us() + REPORT_EVERY_US;
            }
        }
    }

    /// The handler of the interrupt at the centre of a period.
    fn at_centre(_source: InterruptSource) {
        CENTRE.store(true, Ordering::Release);
    }
}
```

`control.rs` has `PROPORTIONAL = 8`, `INTEGRAL = 1`, `SHIFT = 9`.

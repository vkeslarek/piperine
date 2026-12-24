# Lane `chip`: findings

## PARA REVISÃO

1. **The approved bench supply firmware changed** (decided by the coordinator for the user: it must build on both
   sides, DUO-01). It asked `ProvidesTriggeredAdc`, which the ESP32 cannot give. The PWM's mid-period event now raises
   its interrupt and the handler starts a one-shot conversion. Both texts are at the end of this file. What follows from
   it, for review:
   - **The sample is late** by the interrupt latency before the one-shot opens, against a hardware trigger that opens it
     at the event. In the simulator the latency is at most the call under way (1 us, uncalibrated). On the chip it was
     not measured and no number is claimed; the one-shot of `esp-hal` (software-started, through the RTC controller) is
     expected to take longer than the 5 us period, so the sample is nowhere near the centre there. A chip with a
     hardware trigger uses `ProvidesTriggeredAdc`.
   - **`unsafe`.** A handler is a plain `fn` and the converter's type is the chip's, so no `static` can hold the driver:
     `sampler.rs` holds its address. A capability that takes a handler with its driver would remove it. The alternative
     without `unsafe` is a handler that only sets a flag, the loop then starting the conversion: not what was decided.
   - **The loop runs about every other period** in the simulator (a conversion, the 3 us of the control and the writes
     do not fit in 5 us); the handler converts only when the last code was taken.
   - **The gains changed** from (6, 1, >>4) to (8, 1, >>9). By an averaged model of the stage (22 uH, 47 uF, 5 ohm,
     resonance 5 kHz, Q 7) the old gains oscillate with full swing even with the triggered sample; the new ones settle
     to 6.40 V by 10 ms at one update in one, two or three periods. A hand model, not the simulator: T66 decides.
   - On the chip an interrupt at 200 kHz takes a large part of the core. Whether it keeps up was not measured.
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
two `use` lines and the stub above: no error, no warning. `piperine check` (the trunk binary) on a copy of `std::mcu`, `std::bus` and the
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
//! The firmware of a bench supply: a voltage loop closed at each period of a synchronous buck, and its telemetry. One
//! source for the simulator and the ESP32: it names capabilities, never a chip.

#![no_std]
#![deny(missing_docs)]

pub mod boards;
pub mod control;
mod sampler;

use piperine_embedded::adc::AdcConfig;
use piperine_embedded::bus::{I2cConfig, UartConfig};
use piperine_embedded::hal::delay::DelayNs;
use piperine_embedded::hal::digital::OutputPin;
use piperine_embedded::hal::pwm::SetDutyCycle;
use piperine_embedded::interrupt::InterruptSource;
use piperine_embedded::io::Write;
use piperine_embedded::power_pwm::{Alignment, DeadTime, PowerPwm, PowerPwmConfig, PwmEvent, UpdatePoint};
use piperine_embedded::{Hertz, Level, ProvidesAdc, ProvidesGpio, ProvidesI2c, ProvidesInterrupts, ProvidesPowerPwm, ProvidesUart};
use sht4x::{Precision, Sht4x};

use crate::boards::Wiring;
use crate::control::VoltageLoop;
use crate::sampler::Sampler;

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

        // The timer raises an interrupt at the centre of each period, far from the switching edges, and its handler starts
        // the conversion: what every chip with both has. It is late by the interrupt's latency (`sampler`).
        let centre = InterruptSource::Pwm(pwm.trigger(PwmEvent::PeriodCentre));
        let mut sense = chip.adc(wiring.vout, &AdcConfig::default()).expect("the ADC input");

        let mut enable = chip.output(wiring.enable, Level::Low).expect("the enable of the driver");
        let bus = chip.i2c(wiring.i2c, &I2cConfig::default().with_frequency(Hertz::kilo(400))).expect("the I2C bus");
        let mut port = chip.uart(wiring.uart, &UartConfig::default()).expect("the serial port");
        let mut delay = chip.delay();
        let mut sensor = Sht4x::new(bus);

        let mut control = VoltageLoop::new(2482, pwm.period_counts());
        // SAFETY: `sense` lives in this function, which never returns, and is not named again.
        unsafe { Sampler::start(&mut chip, centre, &mut sense) };
        pwm.enable_outputs();
        let _ = enable.set_high();

        let mut reports = 0_u32;
        loop {
            let Some(code) = Sampler::take() else {
                delay.delay_ns(500);
                continue;
            };
            let duty = control.step(code);
            chip.spend_us(3);
            let _ = pwm.leg(0).set_duty_cycle(duty);
            // Every 2000 periods, 10 ms.
            if Sampler::periods() / 2_000 > reports {
                reports = Sampler::periods() / 2_000;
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

`firmware/src/sampler.rs`:

```rust
//! The sample of the output voltage: the handler of the mid-period interrupt converts, and the loop takes the code.
//!
//! A handler is a plain `fn`, and the converter's type is the chip's, so no `static` can hold the driver: one holds its
//! address, and the handler is the instance of `Sampler::convert` for that type. That is the one `unsafe` of the firmware.
//!
//! The sample is late by the interrupt's latency. It opens when the handler has been entered and has asked for it, not at
//! the centre of the period, so it is nearer a switching edge, by an amount that moves with what the latency was. A chip
//! whose timer starts its converter in hardware has no such delay: a firmware for it takes `ProvidesTriggeredAdc` and
//! `PowerPwm::trigger`, and needs none of this file.

use core::sync::atomic::{AtomicBool, AtomicPtr, AtomicU16, AtomicU32, Ordering};

use piperine_embedded::adc::OneShot;
use piperine_embedded::interrupt::{InterruptSource, InterruptTable};
use piperine_embedded::ProvidesInterrupts;

/// The converter the handler reads.
static CONVERTER: AtomicPtr<()> = AtomicPtr::new(core::ptr::null_mut());
/// The last code converted.
static CODE: AtomicU16 = AtomicU16::new(0);
/// Whether `CODE` waits to be taken.
static FRESH: AtomicBool = AtomicBool::new(false);
/// The interrupts served, one per period while the handler keeps up.
static PERIODS: AtomicU32 = AtomicU32::new(0);

/// The conversions of the loop.
pub(crate) struct Sampler;

impl Sampler {
    /// Converts `converter` at each interrupt of `source`.
    ///
    /// # Safety
    ///
    /// `converter` stays where it is, and nothing but the handler touches it, for as long as `source` is enabled.
    pub(crate) unsafe fn start<C: ProvidesInterrupts, A: OneShot>(chip: &mut C, source: InterruptSource, converter: &mut A) {
        FRESH.store(false, Ordering::Release);
        PERIODS.store(0, Ordering::Release);
        CONVERTER.store(core::ptr::from_mut(converter).cast(), Ordering::Release);
        chip.interrupts().on(source, Sampler::convert::<A>);
        chip.interrupts().enable(source);
    }

    /// The handler: converts, unless the loop has not taken the last code, so that a conversion longer than a period still
    /// leaves the loop its time.
    fn convert<A: OneShot>(_source: InterruptSource) {
        PERIODS.fetch_add(1, Ordering::AcqRel);
        if FRESH.load(Ordering::Acquire) {
            return;
        }
        // SAFETY: `start` stored the address of an `A` with the handler of that `A`, and its caller keeps it there and
        // leaves it alone. A handler does not interrupt itself.
        let converter = unsafe { &mut *CONVERTER.load(Ordering::Acquire).cast::<A>() };
        CODE.store(converter.read().expect("a conversion"), Ordering::Release);
        FRESH.store(true, Ordering::Release);
    }

    /// The code not yet taken.
    pub(crate) fn take() -> Option<u16> {
        if !FRESH.load(Ordering::Acquire) {
            return None;
        }
        let code = CODE.load(Ordering::Acquire);
        FRESH.store(false, Ordering::Release);
        Some(code)
    }

    /// The periods since `start`.
    pub(crate) fn periods() -> u32 {
        PERIODS.load(Ordering::Acquire)
    }
}
```

`control.rs` has `PROPORTIONAL = 8`, `INTEGRAL = 1`, `SHIFT = 9`.

//! What the simulated chip has that no trait of the toolkit asks of a chip: a firmware that uses it is of the simulator alone.

use std::future::Future;

use piperine_embedded::bus::{I2cPins, SpiConfig, SpiPins};
use piperine_embedded::chip::Chip;
use piperine_embedded::configuration_error::ConfigError;
use piperine_embedded::description::{PeripheralKind, PinId, TimerId};

use crate::drivers::DriverHandle;
use crate::drivers::gpio::FlexPin;
use crate::executor::{FirmwareExecutor, TaskSet};
use crate::peripherals::i2c_target_port::I2cTargetPort;
use crate::peripherals::pwm_timer::PwmTimer;
use crate::peripherals::spi_target_port::SpiTargetPort;
use crate::serial::Console;
use crate::simulated::Simulated;

impl Simulated {
    /// The console; every one writes to the same line.
    pub fn console(&mut self) -> Console {
        Console::of(self)
    }

    /// Runs `future` to its end and gives its value; each poll costs a call of the kind poll.
    pub fn block_on<F: Future>(&self, future: F) -> F::Output {
        FirmwareExecutor(self.clock()).block_on(future)
    }

    /// Runs the tasks of `set` for ever; a task that ends is not polled again, and when all have ended the firmware idles.
    pub fn run_tasks(&self, set: TaskSet<'_>) -> ! {
        FirmwareExecutor(self.clock()).run_tasks(set)
    }

    /// Takes `pin` as a pin that changes its mode, an input with no pull at first.
    pub fn flex(&mut self, pin: PinId) -> Result<FlexPin, ConfigError> {
        FlexPin::of(self, pin)
    }

    /// The counter behind the PWM of `timer`, made at the first call and stopped until it is configured. The converter that a
    /// PWM triggers finds it here too. Its place among the shared peripherals is `k` for timer `k`, and the chip's number of
    /// timers plus `k` for power timer `k`.
    pub fn pwm_timer(&mut self, timer: TimerId) -> DriverHandle<PwmTimer> {
        let description = self.description();
        let (counter, place) = match timer.kind() {
            PeripheralKind::PowerTimer => (description.clocks.power_timer, description.peripherals.timers + timer.index()),
            _ => (description.clocks.timer, timer.index()),
        };
        let resolution = self.clock().timing().resolution;
        let peripheral = self.shared_peripheral(place, || PwmTimer::new(timer, counter, resolution));
        DriverHandle::new(self.clock(), peripheral)
    }

    /// Takes the bus and the two open-drain pins of `pins` as the target of the seven-bit `address`.
    pub fn i2c_target(&mut self, pins: I2cPins, address: u8) -> Result<DriverHandle<I2cTargetPort>, ConfigError> {
        I2cTargetPort::taken(self, pins, address)
    }

    /// Takes the bus and the pins of `pins` as a target that `select`, low, selects.
    pub fn spi_target(&mut self, pins: SpiPins, select: PinId, config: &SpiConfig) -> Result<DriverHandle<SpiTargetPort>, ConfigError> {
        SpiTargetPort::taken(self, pins, select, config)
    }
}

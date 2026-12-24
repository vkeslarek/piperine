//! The conformance suite: a firmware, generic over the chip, that checks what each capability promises and reports a line
//! per check on a serial port. A support crate proves itself with it on a board whose jumpers are those of a `Jig`; the
//! simulator runs the same suite on a jig written in MSL.
//!
//! `report` writes the lines; `gpio`, `converters`, `modulators` and `buses` hold the checks of their capabilities.

pub mod buses;
pub mod converters;
pub mod gpio;
pub mod modulators;
pub mod report;

use crate::bus::{I2cPins, UartConfig, UartPins};
use crate::chip::{Chip, ProvidesAdc, ProvidesGpio, ProvidesI2c, ProvidesPowerPwm, ProvidesUart};
use crate::description::{AdcPin, PinId, TimerId};
use crate::power_pwm::LegPins;
use report::Report;

/// The jumpers of the power PWM: its timer and leg, and the two inputs that read the leg.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PwmJumpers {
    /// The power timer.
    pub timer: TimerId,
    /// The pins of its leg 0.
    pub legs: LegPins,
    /// The input wired to the high side.
    pub sense_high: PinId,
    /// The input wired to the low side.
    pub sense_low: PinId,
}

/// The I2C bus of the jig and what is on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct I2cJumpers {
    /// The bus and its pins, each line pulled up on the board.
    pub pins: I2cPins,
    /// The address of a device that acknowledges it and a written byte 0.
    pub target: u8,
    /// An address nothing on the bus has.
    pub absent: u8,
}

/// The jumpers of a board under test: which pins the suite uses, and what each is wired to. A jumper the jig leaves out
/// fails its checks by name, and the suite goes on.
///
/// | field | what to wire | checks |
/// |---|---|---|
/// | `console` | the serial port to the host | every line |
/// | `gpio_loop` | an output to an input | `gpio.output_reads_back` |
/// | `pulls` | two inputs with nothing on them, the first pulled up, the second down | `gpio.pulls` |
/// | `open_drain` | a pin with nothing on it | `gpio.open_drain` |
/// | `adc_loop` | an output to an ADC input | `adc.follows_a_pin` |
/// | `pwm` | each output of the leg to its sense input | `power_pwm.frequency`, `power_pwm.duty`, `power_pwm.dead_time` |
/// | `uart_loop` | the transmitter of a second serial port to its receiver | `uart.loopback` |
/// | `i2c` | a bus with pull-ups and one device | `i2c.absent_address_is_not_acknowledged`, `i2c.target_acknowledges` |
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Jig {
    /// The serial port the lines go out on.
    pub console: UartPins,
    /// An output and the input wired to it.
    pub gpio_loop: Option<(PinId, PinId)>,
    /// The input to pull up and the input to pull down.
    pub pulls: Option<(PinId, PinId)>,
    /// The open-drain pin.
    pub open_drain: Option<PinId>,
    /// An output and the ADC input wired to it.
    pub adc_loop: Option<(PinId, AdcPin)>,
    /// The power PWM.
    pub pwm: Option<PwmJumpers>,
    /// The looped serial port.
    pub uart_loop: Option<UartPins>,
    /// The I2C bus.
    pub i2c: Option<I2cJumpers>,
}

impl Jig {
    /// A jig with a console on `console` and no other jumper.
    pub const fn with_console(console: UartPins) -> Jig {
        Jig { console, gpio_loop: None, pulls: None, open_drain: None, adc_loop: None, pwm: None, uart_loop: None, i2c: None }
    }

    /// This jig with `output` wired to `input`.
    pub const fn with_gpio_loop(mut self, output: PinId, input: PinId) -> Jig {
        self.gpio_loop = Some((output, input));
        self
    }

    /// This jig with nothing on `up` and on `down`.
    pub const fn with_pulls(mut self, up: PinId, down: PinId) -> Jig {
        self.pulls = Some((up, down));
        self
    }

    /// This jig with nothing on the open-drain `pin`.
    pub const fn with_open_drain(mut self, pin: PinId) -> Jig {
        self.open_drain = Some(pin);
        self
    }

    /// This jig with `output` wired to the ADC input `input`.
    pub const fn with_adc_loop(mut self, output: PinId, input: AdcPin) -> Jig {
        self.adc_loop = Some((output, input));
        self
    }

    /// This jig with the power PWM `pwm`.
    pub const fn with_pwm(mut self, pwm: PwmJumpers) -> Jig {
        self.pwm = Some(pwm);
        self
    }

    /// This jig with the serial port `port` looped.
    pub const fn with_uart_loop(mut self, port: UartPins) -> Jig {
        self.uart_loop = Some(port);
        self
    }

    /// This jig with the I2C bus `i2c`.
    pub const fn with_i2c(mut self, i2c: I2cJumpers) -> Jig {
        self.i2c = Some(i2c);
        self
    }
}

/// The suite.
pub struct Suite;

impl Suite {
    /// The checks, in the order they run.
    pub const CHECKS: [&'static str; 10] = [
        "gpio.output_reads_back",
        "gpio.pulls",
        "gpio.open_drain",
        "adc.follows_a_pin",
        "power_pwm.frequency",
        "power_pwm.duty",
        "power_pwm.dead_time",
        "uart.loopback",
        "i2c.absent_address_is_not_acknowledged",
        "i2c.target_acknowledges",
    ];

    /// The pause of the idle loop after the last line, in milliseconds.
    const IDLE_MS: u32 = 1_000;

    /// Runs every check of the capabilities each support crate gives, reports `PASS name` or `FAIL name: detail` for each,
    /// and idles. A console that cannot be opened is a panic saying why, since no line could say it.
    pub fn run<C>(mut chip: C, jig: &Jig) -> !
    where
        C: Chip + ProvidesGpio + ProvidesUart + ProvidesI2c + ProvidesAdc + ProvidesPowerPwm,
    {
        let console = match chip.uart(jig.console, &UartConfig::default()) {
            Ok(console) => console,
            Err(error) => panic!("the console of the jig cannot be opened: {error}"),
        };
        let mut report = Report::on(console);
        gpio::GpioChecks::run(&mut chip, jig, &mut report);
        converters::ConverterChecks::run(&mut chip, jig, &mut report);
        modulators::ModulatorChecks::run(&mut chip, jig, &mut report);
        buses::BusChecks::run(&mut chip, jig, &mut report);
        let mut delay = chip.delay();
        loop {
            embedded_hal::delay::DelayNs::delay_ms(&mut delay, Suite::IDLE_MS);
        }
    }
}

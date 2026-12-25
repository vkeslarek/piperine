//! The test firmwares, each a small deterministic `Sketch` for the generic chip of `FixtureChip`, exported by one example library
//! (`mcu_<name>`) through `Simulated::export`. Every one prints or writes only what the chip gives it, so two runs are
//! the same; the tests of the session, the CLI and the end-to-end designs load them.
//!
//! - `Blink`: toggles GPIO 0 every 1 ms (also the firmware of `mcu_abort`, built with `panic = "abort"`).
//! - `InputReport`: each 1 ms toggles GPIO 0, reads GPIO 1 (pulled down) and the ADC on GPIO 2, and prints both reads (the
//!   firmware of the end-to-end test through `Session`).
//! - `PwmSweep`: a 1 kHz PWM on GPIO 2 whose duty steps by a quarter every 5 ms.
//! - `SerialHello`: prints a line of 300 bytes once (two records), then `hello <n>` each 1 ms.
//! - `FlexToggle`: GPIO 3 in turn driven high, read with a pull-up, driven low open-drain and released, each 1 ms.
//! - `DacRamp`: the DAC on GPIO 16 ramps by 16 codes each 1 ms, wrapping at full scale.
//! - `PanicAtPass`: panics in its third pass of the loop, at 2 ms.
//! - `Spinner`: never leaves `loop_once` and never calls the chip, which the watchdog catches.
//! - `LiveCount`: counts the firmwares of its library alive in the process, in a `static`, and prints `live=<n>` each 1 ms.

use std::fmt::Write;
use std::sync::atomic::{AtomicUsize, Ordering};

use piperine_embedded::adc::{AdcConfig, OneShot};
use piperine_embedded::chip::{ProvidesAdc, ProvidesDac, ProvidesGpio, ProvidesPwm};
use piperine_embedded::configuration::{Level, Pull, PwmConfig};
use piperine_embedded::dac::{AnalogOutput, DacConfig};
use piperine_embedded::description::{ChipDescription, PinId};
use piperine_embedded::hal::delay::DelayNs;
use piperine_embedded::hal::digital::{InputPin, OutputPin, StatefulOutputPin};
use piperine_embedded::hal::pwm::SetDutyCycle;
use piperine_mcu::drivers::adc::SimulatedAdc;
use piperine_mcu::drivers::dac::SimulatedDac;
use piperine_mcu::drivers::gpio::{FlexPin, SimulatedInput, SimulatedOutput};
use piperine_mcu::drivers::pwm::SimulatedPwm;
use piperine_mcu::serial::Console;
use piperine_mcu::simulated::Simulated;
use piperine_mcu::sketch::Sketch;

/// The chip of the test firmwares: the pins the proof of concept had, on one numbering.
pub struct FixtureChip;

impl FixtureChip {
    /// 18 pins, the ADC on GPIO 0 to 3, the DAC on GPIO 16 and 17; every timer.
    pub const DESCRIPTION: ChipDescription = ChipDescription::generic(18, 4, 2);
}

/// Toggles GPIO 0 every 1 ms.
pub struct Blink {
    /// GPIO 0.
    led: SimulatedOutput,
}

impl Sketch for Blink {
    const DESCRIPTION: &'static ChipDescription = &FixtureChip::DESCRIPTION;

    fn setup(chip: &mut Simulated) -> Blink {
        Blink { led: chip.output(PinId(0), Level::Low).expect("GPIO 0 is an output") }
    }

    fn loop_once(&mut self, chip: &mut Simulated) {
        self.led.toggle().expect("a toggle cannot fail");
        chip.delay_ms(1);
    }
}

/// Each 1 ms: toggles GPIO 0, reads GPIO 1 and the ADC on GPIO 2 and prints `gpio1=<0|1|x> adc2=<code>`.
pub struct InputReport {
    /// GPIO 0, toggled each pass.
    toggled: SimulatedOutput,
    /// GPIO 1, pulled down.
    button: SimulatedInput,
    /// The ADC input on GPIO 2.
    adc: SimulatedAdc,
    /// The console.
    serial: Console,
}

impl Sketch for InputReport {
    const DESCRIPTION: &'static ChipDescription = &FixtureChip::DESCRIPTION;

    fn setup(chip: &mut Simulated) -> InputReport {
        InputReport { toggled: chip.output(PinId(0), Level::Low).expect("GPIO 0 is an output"), button: chip.input(PinId(1), Pull::Down).expect("GPIO 1 is an input"), adc: chip.adc(FixtureChip::DESCRIPTION.adc_pin(2), &AdcConfig::default()).expect("GPIO 2 is an ADC input"), serial: chip.console() }
    }

    fn loop_once(&mut self, chip: &mut Simulated) {
        self.toggled.toggle().expect("a toggle cannot fail");
        let level = match self.button.is_high() {
            Ok(high) => if high { "1" } else { "0" },
            Err(_) => "x",
        };
        let code = self.adc.read().expect("the ADC answers a code in range");
        writeln!(self.serial, "gpio1={level} adc2={code}").expect("a serial line is written");
        chip.delay_ms(1);
    }
}

/// A 1 kHz PWM on GPIO 2; the duty steps 25 %, 50 %, 75 %, 100 %, 0 %, … every 5 ms.
pub struct PwmSweep {
    /// The PWM on GPIO 2.
    pwm: SimulatedPwm,
    /// The duty in quarters, 0 to 4.
    quarters: u16,
}

impl Sketch for PwmSweep {
    const DESCRIPTION: &'static ChipDescription = &FixtureChip::DESCRIPTION;

    fn setup(chip: &mut Simulated) -> PwmSweep {
        PwmSweep { pwm: chip.pwm(FixtureChip::DESCRIPTION.timer(0), PinId(2), &PwmConfig::default()).expect("GPIO 2 is a PWM of 1 kHz"), quarters: 0 }
    }

    fn loop_once(&mut self, chip: &mut Simulated) {
        self.quarters = (self.quarters + 1) % 5;
        self.pwm.set_duty_cycle_fraction(self.quarters, 4).expect("a duty write cannot fail");
        chip.delay_ms(5);
    }
}

/// Prints a line of 300 bytes once, then `hello <n>` each 1 ms.
pub struct SerialHello {
    /// The console.
    serial: Console,
    /// The lines printed by the loop so far.
    count: u32,
}

impl Sketch for SerialHello {
    const DESCRIPTION: &'static ChipDescription = &FixtureChip::DESCRIPTION;

    fn setup(chip: &mut Simulated) -> SerialHello {
        let mut serial = chip.console();
        writeln!(serial, "{}", "0123456789".repeat(30)).expect("a serial line is written");
        SerialHello { serial, count: 0 }
    }

    fn loop_once(&mut self, chip: &mut Simulated) {
        writeln!(self.serial, "hello {}", self.count).expect("a serial line is written");
        self.count += 1;
        chip.delay_ms(1);
    }
}

/// GPIO 3 in turn: driven high, read with a pull-up (printed), driven low open-drain, released; one step each 1 ms.
pub struct FlexToggle {
    /// GPIO 3.
    pad: FlexPin,
    /// The console.
    serial: Console,
    /// The step, 0 to 3.
    step: u8,
}

impl Sketch for FlexToggle {
    const DESCRIPTION: &'static ChipDescription = &FixtureChip::DESCRIPTION;

    fn setup(chip: &mut Simulated) -> FlexToggle {
        FlexToggle { pad: chip.flex(PinId(3)).expect("GPIO 3 is a pin"), serial: chip.console(), step: 0 }
    }

    fn loop_once(&mut self, chip: &mut Simulated) {
        match self.step {
            0 => {
                self.pad.set_as_output(Level::High);
            }
            1 => {
                self.pad.set_as_input(Pull::Up);
                let level = self.pad.is_high().map_or("x", |high| if high { "1" } else { "0" });
                writeln!(self.serial, "gpio3={level}").expect("a serial line is written");
            }
            2 => {
                self.pad.set_as_open_drain(Pull::None);
                self.pad.set_low().expect("a write cannot fail");
            }
            _ => self.pad.set_high().expect("a write cannot fail"),
        }
        self.step = (self.step + 1) % 4;
        chip.delay_ms(1);
    }
}

/// The DAC on GPIO 16 ramps by 16 codes each 1 ms, wrapping at full scale.
pub struct DacRamp {
    /// The DAC output on GPIO 16.
    dac: SimulatedDac,
    /// The next code.
    code: u16,
}

impl Sketch for DacRamp {
    const DESCRIPTION: &'static ChipDescription = &FixtureChip::DESCRIPTION;

    fn setup(chip: &mut Simulated) -> DacRamp {
        DacRamp { dac: chip.dac(FixtureChip::DESCRIPTION.dac_pin(16), &DacConfig::default()).expect("GPIO 16 is a DAC output"), code: 0 }
    }

    fn loop_once(&mut self, chip: &mut Simulated) {
        self.dac.write(self.code).expect("the code is in range");
        let next = u32::from(self.code) + 16;
        self.code = if next > u32::from(self.dac.max_code()) { 0 } else { next as u16 };
        chip.delay_ms(1);
    }
}

/// Waits 1 ms per pass and panics in its third pass, at 2 ms.
pub struct PanicAtPass {
    /// The passes so far.
    passes: u32,
}

impl Sketch for PanicAtPass {
    const DESCRIPTION: &'static ChipDescription = &FixtureChip::DESCRIPTION;

    fn setup(_chip: &mut Simulated) -> PanicAtPass {
        PanicAtPass { passes: 0 }
    }

    fn loop_once(&mut self, chip: &mut Simulated) {
        if self.passes == 2 {
            panic!("the fixture firmware panics in pass {}", self.passes);
        }
        self.passes += 1;
        chip.delay_ms(1);
    }
}

/// Never leaves `loop_once` and never calls the chip: the watchdog's case. The machine sleeps in the loop, because the thread
/// the watchdog gives up on lives as long as the process and would hold a core of it.
pub struct Spinner;

impl Sketch for Spinner {
    const DESCRIPTION: &'static ChipDescription = &FixtureChip::DESCRIPTION;

    fn setup(_chip: &mut Simulated) -> Spinner {
        Spinner
    }

    fn loop_once(&mut self, _chip: &mut Simulated) {
        loop {
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    }
}

/// The `LiveCount` firmwares alive: one count for each process that loads the library, as every `static` of a firmware is.
static LIVE_COUNT: AtomicUsize = AtomicUsize::new(0);

/// Prints `live=<n>` each 1 ms, `n` the firmwares of this library alive in the process: 1 unless two cores run at once.
pub struct LiveCount {
    /// The console.
    serial: Console,
}

impl Sketch for LiveCount {
    const DESCRIPTION: &'static ChipDescription = &FixtureChip::DESCRIPTION;

    fn setup(chip: &mut Simulated) -> LiveCount {
        LIVE_COUNT.fetch_add(1, Ordering::SeqCst);
        LiveCount { serial: chip.console() }
    }

    fn loop_once(&mut self, chip: &mut Simulated) {
        writeln!(self.serial, "live={}", LIVE_COUNT.load(Ordering::SeqCst)).expect("a serial line is written");
        chip.delay_ms(1);
    }
}

impl Drop for LiveCount {
    fn drop(&mut self) {
        LIVE_COUNT.fetch_sub(1, Ordering::SeqCst);
    }
}

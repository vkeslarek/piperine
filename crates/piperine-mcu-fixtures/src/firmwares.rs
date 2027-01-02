//! The test firmwares, each a small deterministic program for the generic MCU, exported by one example library
//! (`mcu_<name>`) through `Firmware::export()`. Every one prints or writes only what the HAL gives it, so two runs are
//! the same; the tests of the session, the CLI and the end-to-end designs load them.
//!
//! - `Blink`: toggles GPIO 0 every 1 ms (also the firmware of `mcu_abort`, built with `panic = "abort"`).
//! - `InputReport`: each 1 ms toggles GPIO 0, reads GPIO 1 (pulled down) and ADC 0, and prints both reads (the
//!   firmware of the end-to-end test through `Session`).
//! - `PwmSweep`: a 1 kHz PWM on GPIO 2 whose duty steps by a quarter every 5 ms.
//! - `SerialHello`: prints a line of 300 bytes once (two records), then `hello <n>` each 1 ms.
//! - `FlexToggle`: GPIO 3 in turn driven high, read with a pull-up, driven low open-drain and released, each 1 ms.
//! - `DacRamp`: DAC 0 ramps by 16 codes each 1 ms, wrapping at full scale.
//! - `PanicAtPass`: panics in its third pass of the loop, at 2 ms.
//! - `Spinner`: spins in `loop_once` without a HAL call, which the watchdog catches.
//! - `LiveCount`: counts the firmwares of its library alive in the process, in a `static`, and prints `live=<n>` each 1 ms.

use std::fmt::Write;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use piperine_mcu::analog::{AnalogInput, AnalogOutput};
use piperine_mcu::channels::{AdcChannel, DacChannel, PwmPin};
use piperine_mcu::digital::{FlexPin, InputPin, OutputPin, Pull};
use piperine_mcu::embedded_hal::digital::{InputPin as _, OutputPin as _, StatefulOutputPin as _};
use piperine_mcu::embedded_hal::pwm::SetDutyCycle;
use piperine_mcu::firmware::Firmware;
use piperine_mcu::mcu::Mcu;
use piperine_mcu::serial::Serial;

/// Toggles GPIO 0 every 1 ms.
pub struct Blink {
    /// GPIO 0.
    led: OutputPin,
}

impl Firmware for Blink {
    fn setup(mcu: &mut Mcu) -> Blink {
        Blink { led: mcu.output(0) }
    }

    fn loop_once(&mut self, mcu: &mut Mcu) {
        self.led.toggle().expect("a toggle cannot fail");
        mcu.delay_ms(1);
    }
}

/// Each 1 ms: toggles GPIO 0, reads GPIO 1 and ADC 0 and prints `gpio1=<0|1|x> adc0=<code>`.
pub struct InputReport {
    /// GPIO 0, toggled each pass.
    toggled: OutputPin,
    /// GPIO 1, pulled down.
    button: InputPin,
    /// ADC channel 0.
    adc: AdcChannel,
    /// The serial line.
    serial: Serial,
}

impl Firmware for InputReport {
    fn setup(mcu: &mut Mcu) -> InputReport {
        InputReport { toggled: mcu.output(0), button: mcu.input(1, Pull::Down), adc: mcu.adc(0), serial: mcu.serial() }
    }

    fn loop_once(&mut self, mcu: &mut Mcu) {
        self.toggled.toggle().expect("a toggle cannot fail");
        let level = match self.button.is_high() {
            Ok(high) => if high { "1" } else { "0" },
            Err(_) => "x",
        };
        let code = self.adc.read().expect("the ADC answers a code in range");
        writeln!(self.serial, "gpio1={level} adc0={code}").expect("a serial line is written");
        mcu.delay_ms(1);
    }
}

/// A 1 kHz PWM on GPIO 2; the duty steps 25 %, 50 %, 75 %, 100 %, 0 %, … every 5 ms.
pub struct PwmSweep {
    /// The PWM on GPIO 2.
    pwm: PwmPin,
    /// The duty in quarters, 0 to 4.
    quarters: u16,
}

impl Firmware for PwmSweep {
    fn setup(mcu: &mut Mcu) -> PwmSweep {
        PwmSweep { pwm: mcu.pwm(2, 1e3), quarters: 0 }
    }

    fn loop_once(&mut self, mcu: &mut Mcu) {
        self.quarters = (self.quarters + 1) % 5;
        self.pwm.set_duty_cycle_fraction(self.quarters, 4).expect("a duty write cannot fail");
        mcu.delay_ms(5);
    }
}

/// Prints a line of 300 bytes once, then `hello <n>` each 1 ms.
pub struct SerialHello {
    /// The serial line.
    serial: Serial,
    /// The lines printed by the loop so far.
    count: u32,
}

impl Firmware for SerialHello {
    fn setup(mcu: &mut Mcu) -> SerialHello {
        let mut serial = mcu.serial();
        writeln!(serial, "{}", "0123456789".repeat(30)).expect("a serial line is written");
        SerialHello { serial, count: 0 }
    }

    fn loop_once(&mut self, mcu: &mut Mcu) {
        writeln!(self.serial, "hello {}", self.count).expect("a serial line is written");
        self.count += 1;
        mcu.delay_ms(1);
    }
}

/// GPIO 3 in turn: driven high, read with a pull-up (printed), driven low open-drain, released; one step each 1 ms.
pub struct FlexToggle {
    /// GPIO 3.
    pad: FlexPin,
    /// The serial line.
    serial: Serial,
    /// The step, 0 to 3.
    step: u8,
}

impl Firmware for FlexToggle {
    fn setup(mcu: &mut Mcu) -> FlexToggle {
        FlexToggle { pad: mcu.flex(3), serial: mcu.serial(), step: 0 }
    }

    fn loop_once(&mut self, mcu: &mut Mcu) {
        match self.step {
            0 => {
                self.pad.set_as_output();
                self.pad.set_high().expect("a write cannot fail");
            }
            1 => {
                self.pad.set_as_input(Pull::Up);
                let level = self.pad.is_high().map_or("x", |high| if high { "1" } else { "0" });
                writeln!(self.serial, "gpio3={level}").expect("a serial line is written");
            }
            2 => {
                self.pad.set_as_open_drain();
                self.pad.set_low().expect("a write cannot fail");
            }
            _ => self.pad.release(),
        }
        self.step = (self.step + 1) % 4;
        mcu.delay_ms(1);
    }
}

/// DAC 0 ramps by 16 codes each 1 ms, wrapping at full scale.
pub struct DacRamp {
    /// DAC channel 0.
    dac: DacChannel,
    /// The next code.
    code: u16,
}

impl Firmware for DacRamp {
    fn setup(mcu: &mut Mcu) -> DacRamp {
        DacRamp { dac: mcu.dac(0), code: 0 }
    }

    fn loop_once(&mut self, mcu: &mut Mcu) {
        self.dac.write(self.code).expect("the code is in range");
        let next = u32::from(self.code) + 16;
        self.code = if next > u32::from(self.dac.max_code()) { 0 } else { next as u16 };
        mcu.delay_ms(1);
    }
}

/// Waits 1 ms per pass and panics in its third pass, at 2 ms.
pub struct PanicAtPass {
    /// The passes so far.
    passes: u32,
}

impl Firmware for PanicAtPass {
    fn setup(_mcu: &mut Mcu) -> PanicAtPass {
        PanicAtPass { passes: 0 }
    }

    fn loop_once(&mut self, mcu: &mut Mcu) {
        if self.passes == 2 {
            panic!("the fixture firmware panics in pass {}", self.passes);
        }
        self.passes += 1;
        mcu.delay_ms(1);
    }
}

/// Spins in `loop_once` with no HAL call: the watchdog's case. The spin ends by itself, long after the watchdog
/// gave the thread up: a detached thread that spun for ever would hold a core of the test process until it exits.
pub struct Spinner {
    /// When the spin ends.
    busy_until: Instant,
}

impl Spinner {
    /// How long the firmware spins: ten of the 0.2 s watchdogs its tests give.
    const BUSY: Duration = Duration::from_secs(2);
}

impl Firmware for Spinner {
    fn setup(_mcu: &mut Mcu) -> Spinner {
        Spinner { busy_until: Instant::now() + Spinner::BUSY }
    }

    fn loop_once(&mut self, mcu: &mut Mcu) {
        while Instant::now() < self.busy_until {
            std::hint::spin_loop();
        }
        // from here on the passes wait, and a wait ends the thread once the device is gone
        mcu.delay_ms(1);
    }
}

/// The `LiveCount` firmwares alive: one count for each process that loads the library, as every `static` of a firmware is.
static LIVE_COUNT: AtomicUsize = AtomicUsize::new(0);

/// Prints `live=<n>` each 1 ms, `n` the firmwares of this library alive in the process: 1 unless two cores run at once.
pub struct LiveCount {
    /// The serial line.
    serial: Serial,
}

impl Firmware for LiveCount {
    fn setup(mcu: &mut Mcu) -> LiveCount {
        LIVE_COUNT.fetch_add(1, Ordering::SeqCst);
        LiveCount { serial: mcu.serial() }
    }

    fn loop_once(&mut self, mcu: &mut Mcu) {
        writeln!(self.serial, "live={}", LIVE_COUNT.load(Ordering::SeqCst)).expect("a serial line is written");
        mcu.delay_ms(1);
    }
}

impl Drop for LiveCount {
    fn drop(&mut self) {
        LIVE_COUNT.fetch_sub(1, Ordering::SeqCst);
    }
}

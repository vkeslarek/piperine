//! The checks of the digital pins: an output looped to an input, the pulls, an open drain.

use embedded_hal::delay::DelayNs;
use embedded_hal::digital::{InputPin, OutputPin};

use crate::chip::ProvidesGpio;
use crate::configuration::{Level, Pull};
use crate::conformance::Jig;
use crate::conformance::report::{Report, SETTLE_US};
use crate::description::PinId;

/// The checks of the digital pins.
pub struct GpioChecks;

impl GpioChecks {
    /// Runs the three of them.
    pub fn run<C: ProvidesGpio, W: embedded_io::Write>(chip: &mut C, jig: &Jig, report: &mut Report<W>) {
        match jig.gpio_loop {
            Some((output, input)) => GpioChecks::output_reads_back(chip, output, input, report),
            None => report.without(&["gpio.output_reads_back"], "gpio_loop"),
        }
        match jig.pulls {
            Some((up, down)) => GpioChecks::pulls(chip, up, down, report),
            None => report.without(&["gpio.pulls"], "pulls"),
        }
        match jig.open_drain {
            Some(pin) => GpioChecks::open_drain(chip, pin, report),
            None => report.without(&["gpio.open_drain"], "open_drain"),
        }
    }

    /// The input reads low while the output drives low, and high while it drives high.
    fn output_reads_back<C: ProvidesGpio, W: embedded_io::Write>(chip: &mut C, output: PinId, input: PinId, report: &mut Report<W>) {
        let name = "gpio.output_reads_back";
        let mut delay = chip.delay();
        let pins = chip.output(output, Level::Low).and_then(|output| Ok((output, chip.input(input, Pull::None)?)));
        let (mut output, mut input) = match pins {
            Ok(pins) => pins,
            Err(error) => return report.fail(name, format_args!("{error}")),
        };
        delay.delay_us(SETTLE_US);
        let low = input.is_low();
        let driven = output.set_high();
        delay.delay_us(SETTLE_US);
        let high = input.is_high();
        let holds = matches!((&low, &driven, &high), (Ok(true), Ok(()), Ok(true)));
        report.judge(name, "gpio_loop", holds, format_args!("low read as low: {low:?}; high driven: {driven:?}, read as high: {high:?}"));
    }

    /// A pin with nothing on it reads its pull.
    fn pulls<C: ProvidesGpio, W: embedded_io::Write>(chip: &mut C, up: PinId, down: PinId, report: &mut Report<W>) {
        let name = "gpio.pulls";
        let mut delay = chip.delay();
        let pins = chip.input(up, Pull::Up).and_then(|up| Ok((up, chip.input(down, Pull::Down)?)));
        let (mut up, mut down) = match pins {
            Ok(pins) => pins,
            Err(error) => return report.fail(name, format_args!("{error}")),
        };
        delay.delay_us(SETTLE_US);
        let (high, low) = (up.is_high(), down.is_low());
        let holds = matches!((&high, &low), (Ok(true), Ok(true)));
        report.judge(name, "pulls", holds, format_args!("pulled up read as high: {high:?}; pulled down read as low: {low:?}"));
    }

    /// Driven low it reads low; released it reads what its pull-up gives.
    fn open_drain<C: ProvidesGpio, W: embedded_io::Write>(chip: &mut C, pin: PinId, report: &mut Report<W>) {
        let name = "gpio.open_drain";
        let mut delay = chip.delay();
        let mut open = match chip.open_drain(pin, Pull::Up) {
            Ok(open) => open,
            Err(error) => return report.fail(name, format_args!("{error}")),
        };
        let driven = open.set_low();
        delay.delay_us(SETTLE_US);
        let low = open.is_low();
        let released = open.set_high();
        delay.delay_us(SETTLE_US);
        let high = open.is_high();
        let holds = matches!((&driven, &low, &released, &high), (Ok(()), Ok(true), Ok(()), Ok(true)));
        report.judge(name, "open_drain", holds, format_args!("driven low read as low: {low:?}; released read as high: {high:?}"));
    }
}

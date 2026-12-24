//! The checks of the ADC: an output of the jig looped to it. No DAC check is here: not every support crate has one.

use embedded_hal::delay::DelayNs;
use embedded_hal::digital::OutputPin;

use crate::adc::{AdcConfig, OneShot};
use crate::chip::{ProvidesAdc, ProvidesGpio};
use crate::configuration::Level;
use crate::conformance::Jig;
use crate::conformance::report::{Report, SETTLE_US};
use crate::description::{AdcPin, PinId};

/// The most a low input may read, in percent of the full scale.
const LOW_PERCENT: u32 = 10;

/// The least a high input may read, in percent of the full scale.
const HIGH_PERCENT: u32 = 85;

/// The checks of the converters.
pub struct ConverterChecks;

impl ConverterChecks {
    /// Runs them.
    pub fn run<C: ProvidesAdc + ProvidesGpio, W: embedded_io::Write>(chip: &mut C, jig: &Jig, report: &mut Report<W>) {
        match jig.adc_loop {
            Some((output, input)) => ConverterChecks::follows_a_pin(chip, output, input, report),
            None => report.without(&["adc.follows_a_pin"], "adc_loop"),
        }
    }

    /// The code is under 10 % of the full scale while the pin is low and over 85 % while it is high.
    fn follows_a_pin<C: ProvidesAdc + ProvidesGpio, W: embedded_io::Write>(chip: &mut C, output: PinId, input: AdcPin, report: &mut Report<W>) {
        let name = "adc.follows_a_pin";
        let mut delay = chip.delay();
        let opened = chip.output(output, Level::Low).and_then(|output| Ok((output, chip.adc(input, &AdcConfig::default())?)));
        let (mut output, mut adc) = match opened {
            Ok(opened) => opened,
            Err(error) => return report.fail(name, format_args!("{error}")),
        };
        delay.delay_us(SETTLE_US);
        let low = adc.read();
        let driven = output.set_high();
        delay.delay_us(SETTLE_US);
        let high = adc.read();
        let full = u32::from(adc.max_code());
        let holds = driven.is_ok()
            && matches!(&low, Ok(code) if u32::from(*code) * 100 < full * LOW_PERCENT)
            && matches!(&high, Ok(code) if u32::from(*code) * 100 > full * HIGH_PERCENT);
        report.judge(name, "adc_loop", holds, format_args!("of {full}: low read {low:?}, high read {high:?}"));
    }
}

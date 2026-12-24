//! The fixture library `mcu_converters`: the cases of the converters on a generic chip of 17 pads, 8 ADC inputs and one
//! DAC output.

use std::fmt::Write;

use piperine_embedded::adc::{AdcConfig, AdcSequence, AsyncOneShot, OneShot, SampleStream, TriggeredAdc};
use piperine_embedded::asynch::ProvidesAsyncAdc;
use piperine_embedded::chip::{ProvidesAdc, ProvidesAdcSequence, ProvidesAdcStream, ProvidesPowerPwm, ProvidesTriggeredAdc};
use piperine_embedded::configuration::Hertz;
use piperine_embedded::description::{ChipDescription, PinId};
use piperine_embedded::hal::delay::DelayNs;
use piperine_embedded::power_pwm::{LegPins, PowerPwm, PowerPwmConfig, PwmEvent};
use piperine_mcu::firmware::SimulatedFirmware;
use piperine_mcu::piperine_abi::raw::RawLibrary;
use piperine_mcu::simulated::Simulated;

/// The firmware of the library.
struct ConverterCases;

impl ConverterCases {
    /// Reads inputs 0 to 6 through the four forms of the ADC, the one on demand both blocking (input 0) and awaited
    /// (input 1), and prints the codes.
    fn four_traits(chip: &mut Simulated) {
        let pins = ConverterCases::DESCRIPTION;
        let config = AdcConfig::default();
        let mut blocking = ProvidesAdc::adc(chip, pins.adc_pin(0), &config).expect("pin 0 is an ADC input");
        let mut awaited = ProvidesAsyncAdc::adc(chip, pins.adc_pin(1), &config).expect("pin 1 is an ADC input");
        let mut sequence = chip.adc_sequence(&[pins.adc_pin(2), pins.adc_pin(3)], &config).expect("pins 2 and 3 are ADC inputs");
        let legs = LegPins { high: PinId(9), low: PinId(10) };
        let pwm = chip.power_pwm(pins.power_timer(0), legs, &PowerPwmConfig::default()).expect("pins 9 and 10 are a leg");
        let source = pwm.trigger(PwmEvent::PeriodCentre);
        let mut triggered = chip.triggered_adc(pins.adc_pin(4), source, &config).expect("pin 4 is an ADC input");
        let mut stream = chip.adc_stream(&[pins.adc_pin(5), pins.adc_pin(6)], Hertz::kilo(100), &config).expect("two inputs at 100 kHz");

        let at_centre = triggered.next().expect("a conversion cannot fail");
        let read = OneShot::read(&mut blocking).expect("a conversion cannot fail");
        let awaited = chip.block_on(AsyncOneShot::read(&mut awaited)).expect("a conversion cannot fail");
        let mut two = [0; 2];
        sequence.read(&mut two).expect("a conversion cannot fail");
        let mut four = [0; 4];
        stream.read(&mut four).expect("the stream holds what the firmware did not read yet");
        writeln!(chip.console(), "one={read} async={awaited} sequence={two:?} triggered={at_centre} stream={four:?}").expect("a line is written");
    }
}

impl SimulatedFirmware for ConverterCases {
    const DESCRIPTION: &'static ChipDescription = &ChipDescription::generic(17, 8, 1);

    fn run(mut chip: Simulated) -> ! {
        ConverterCases::four_traits(&mut chip);
        loop {
            chip.delay_ms(1);
        }
    }
}

/// The library's one entry (ABI §2.1): the firmware's library.
#[unsafe(no_mangle)]
pub extern "C" fn piperine_abi_1() -> *const RawLibrary {
    Simulated::export::<ConverterCases>()
}

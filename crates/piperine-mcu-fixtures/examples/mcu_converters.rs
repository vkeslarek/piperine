//! The fixture library `mcu_converters`: the cases of the converters on a generic chip of 18 pads, 8 ADC inputs and two
//! DAC outputs, chosen by the level of pad 8 at the start: high for the DAC, else the ADC.

use std::fmt::Write;

use piperine_embedded::adc::{AdcConfig, AdcSequence, AsyncOneShot, OneShot, SampleStream, TriggeredAdc};
use piperine_embedded::asynch::ProvidesAsyncAdc;
use piperine_embedded::chip::{ProvidesAdc, ProvidesAdcSequence, ProvidesAdcStream, ProvidesDac, ProvidesGpio, ProvidesPowerPwm, ProvidesTriggeredAdc};
use piperine_embedded::configuration::{Hertz, Pull};
use piperine_embedded::dac::{AnalogOutput, DacConfig};
use piperine_embedded::description::{ChipDescription, PinId};
use piperine_embedded::hal::delay::DelayNs;
use piperine_embedded::hal::digital::InputPin;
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

    /// Writes 100 to both DAC outputs 10 us after the choice, then a code over the range to the first, and reads the
    /// second back through input 0.
    fn dac_outputs(chip: &mut Simulated) {
        let pins = ConverterCases::DESCRIPTION;
        let mut loaded = chip.dac(pins.dac_pin(16), &DacConfig::default()).expect("pin 16 is a DAC output");
        let mut looped = chip.dac(pins.dac_pin(17), &DacConfig::default()).expect("pin 17 is a DAC output");
        let mut back = ProvidesAdc::adc(chip, pins.adc_pin(0), &AdcConfig::default()).expect("pin 0 is an ADC input");
        chip.delay_us(10);
        loaded.write(100).expect("100 is in the range");
        looped.write(100).expect("100 is in the range");
        chip.delay_us(5);
        let over = loaded.write(300);
        chip.delay_us(5);
        let code = OneShot::read(&mut back).expect("a conversion cannot fail");
        let over = over.expect_err("300 is over the range");
        writeln!(chip.console(), "max={} back={code} over={over}", loaded.max_code()).expect("a line is written");
    }
}

impl SimulatedFirmware for ConverterCases {
    const DESCRIPTION: &'static ChipDescription = &ChipDescription::generic(18, 8, 2);

    fn run(mut chip: Simulated) -> ! {
        let mut choice = chip.input(PinId(8), Pull::None).expect("pin 8 is an input");
        if matches!(choice.is_high(), Ok(true)) {
            ConverterCases::dac_outputs(&mut chip);
        } else {
            ConverterCases::four_traits(&mut chip);
        }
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

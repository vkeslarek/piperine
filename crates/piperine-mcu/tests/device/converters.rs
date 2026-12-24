//! The conversions of the sequencer and the four forms of the ADC.

use piperine_embedded::adc::AdcConfig;
use piperine_embedded::chip::{ProvidesPowerPwm, ProvidesTriggeredAdc};
use piperine_embedded::description::{ChipDescription, PinId};
use piperine_embedded::hal::delay::DelayNs;
use piperine_embedded::power_pwm::{LegPins, PowerPwm, PowerPwmConfig, PwmEvent};
use piperine_mcu::firmware::SimulatedFirmware;
use piperine_mcu::simulated::Simulated;

use crate::bench::{Bench, CHIP};

/// A firmware that makes a 100 kHz power PWM and an ADC input its period centre converts, and then only waits.
struct CentreSampled;

impl SimulatedFirmware for CentreSampled {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let legs = LegPins { high: PinId(20), low: PinId(21) };
        let pwm = chip.power_pwm(CHIP.power_timer(0), legs, &PowerPwmConfig::default()).expect("pads 20 and 21 are a leg");
        let _sampled = chip.triggered_adc(CHIP.adc_pin(2), pwm.trigger(PwmEvent::PeriodCentre), &AdcConfig::default()).expect("pad 2 is an ADC input");
        loop {
            chip.delay_ms(1);
        }
    }
}

#[test]
fn a_triggered_conversion_starts_at_the_tick_of_its_event() {
    // At 1 ns a tick the PWM, made at tick 0, has a period of 10000 ticks, edge-aligned: its centres are 5000, 15000 and
    // 25000. The switch closes at each, for the sample time of 1 us = 1000 ticks, and the conversion is asked as it opens.
    let mut bench = Bench::of::<CentreSampled>();
    bench.start(true).expect("the transient starts");
    bench.run_until(30_000).expect("the core runs");
    let changes = |name: &str| -> Vec<(u64, u8)> {
        bench.changes(name).into_iter().filter(|(tick, ..)| *tick > 0).map(|(tick, _, bytes)| (tick, bytes[0])).collect()
    };
    assert_eq!(changes("top.mcu.adc_sample[2]"), [(5_000, 1), (6_000, 0), (15_000, 1), (16_000, 0), (25_000, 1), (26_000, 0)]);
    assert_eq!(changes("top.mcu.adc_convert[2]"), [(6_000, 1), (16_000, 2), (26_000, 3)]);
}

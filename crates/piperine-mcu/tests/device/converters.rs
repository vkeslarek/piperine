//! The conversions of the sequencer and the four forms of the ADC.

use std::fmt::Write as _;

use piperine_embedded::adc::{AdcConfig, AdcSequence, OneShot};
use piperine_embedded::chip::{ProvidesAdc, ProvidesAdcSequence, ProvidesPowerPwm, ProvidesTriggeredAdc};
use piperine_embedded::description::{ChipDescription, PinId};
use piperine_embedded::hal::delay::DelayNs;
use piperine_embedded::power_pwm::{LegPins, PowerPwm, PowerPwmConfig, PwmEvent};
use piperine_mcu::firmware::SimulatedFirmware;
use piperine_mcu::link::{ADC_CHANNELS, Cause, PAD_COUNT, Resume, Site, SiteBytes};
use piperine_mcu::peripheral::{Attention, BusOutputs, Peripheral, PeripheralBus};
use piperine_mcu::peripherals::adc_sequencer::{AdcSequencer, SampledInput, StreamOverrun};
use piperine_mcu::simulated::Simulated;
use piperine_mcu::tick::Tick;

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

/// Reads two channels of one converter, each with a sample time of its own.
struct TwoSampleTimes;

impl SimulatedFirmware for TwoSampleTimes {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let mut slow = chip.adc(CHIP.adc_pin(2), &AdcConfig::default().with_sample_time_ns(1_000)).expect("pad 2 is an ADC input");
        let mut quick = chip.adc(CHIP.adc_pin(3), &AdcConfig::default().with_sample_time_ns(300)).expect("pad 3 is an ADC input");
        let mut console = chip.console();
        chip.delay_ns(100);
        let codes = [OneShot::read(&mut slow), OneShot::read(&mut quick)];
        writeln!(console, "{codes:?}").expect("a line cannot fail");
        loop {
            chip.delay_ms(1);
        }
    }
}

/// Reads three channels in one request, in an order that is not theirs.
struct OrderedSequence;

impl SimulatedFirmware for OrderedSequence {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let pins = [CHIP.adc_pin(4), CHIP.adc_pin(2), CHIP.adc_pin(3)];
        let mut sequence = chip.adc_sequence(&pins, &AdcConfig::default().with_sample_time_ns(300)).expect("the pads are ADC inputs");
        let mut console = chip.console();
        chip.delay_ns(100);
        let mut codes = [0; 3];
        sequence.read(&mut codes).expect("a conversion cannot fail");
        writeln!(console, "{codes:?}").expect("a line cannot fail");
        loop {
            chip.delay_ms(1);
        }
    }
}

/// What a run of a firmware shows of the converter.
struct ConverterRun(Bench);

impl ConverterRun {
    /// The firmware `F` run for 10 us.
    fn of<F: SimulatedFirmware>() -> ConverterRun {
        let mut bench = Bench::of::<F>();
        bench.start(true).expect("the transient starts");
        bench.run_until(10_000).expect("the core runs");
        ConverterRun(bench)
    }

    /// The instants the switch of `channel` closed and opened.
    fn switch(&self, channel: u8) -> Vec<(u64, u8)> {
        self.0.changes(&format!("top.mcu.adc_sample[{channel}]")).into_iter().filter(|(tick, ..)| *tick > 0).map(|(tick, _, bytes)| (tick, bytes[0])).collect()
    }

    /// The lines of the firmware.
    fn lines(&self) -> Vec<String> {
        self.0.lines("top.mcu").into_iter().map(|(_, text)| text).collect()
    }
}

#[test]
fn a_channels_sample_time_is_its_own() {
    // the generic converter takes 500 ticks after the sample, and the bench's answers with the tick it is asked at. The first
    // read samples from 100 to 1100 and ends at 1600; the second samples from there to 1900
    let run = ConverterRun::of::<TwoSampleTimes>();
    assert_eq!(run.switch(2), [(100, 1), (1_100, 0)]);
    assert_eq!(run.switch(3), [(1_600, 1), (1_900, 0)]);
    assert_eq!(run.lines(), ["[Ok(1100), Ok(1900)]"]);
}

#[test]
fn conversions_run_in_the_order_asked() {
    // each takes 300 ticks of sample and 500 of conversion, the next starting as one ends: pin 4 at 100, pin 2 at 900, pin 3 at
    // 1700; the code is the tick each sample ends at
    let run = ConverterRun::of::<OrderedSequence>();
    assert_eq!(run.switch(4), [(100, 1), (400, 0)]);
    assert_eq!(run.switch(2), [(900, 1), (1_200, 0)]);
    assert_eq!(run.switch(3), [(1_700, 1), (2_000, 0)]);
    assert_eq!(run.lines(), ["[400, 1200, 2000]"]);
}

/// A sequencer run by hand, whose window is the instant alone.
struct SequencerProbe {
    /// The sequencer.
    sequencer: AdcSequencer,
    /// What the channels answer.
    inputs: Resume,
    /// What the sequencer wrote.
    outputs: BusOutputs,
}

impl SequencerProbe {
    /// A sequencer of converter 0 whose channel 0 answers conversion `done`, and was asked `last` before.
    fn of(done: u32, last: u32) -> SequencerProbe {
        let mut inputs = Resume {
            now: Tick::ZERO,
            cause: Cause::default(),
            levels: [0; PAD_COUNT],
            edges: [0; PAD_COUNT],
            done: [0; ADC_CHANNELS],
            codes: [0; ADC_CHANNELS],
            horizon: Tick::ZERO,
        };
        inputs.done[0] = done;
        inputs.codes[0] = 77;
        let mut outputs = BusOutputs::default();
        outputs.conversions[0] = last;
        SequencerProbe { sequencer: AdcSequencer::new(0), inputs, outputs }
    }

    /// The input of pin 0, 10 ticks of sample and 20 of conversion.
    fn input() -> SampledInput {
        SampledInput { pin: CHIP.adc_pin(0), channel: 0, sample: Tick(10), conversion: Tick(20) }
    }

    /// Runs the sequencer at `now`.
    fn run(&mut self, now: u64) -> Attention {
        self.sequencer.advance(&mut PeripheralBus::new(Tick(now), Tick(now), &self.inputs, &mut self.outputs))
    }

    /// Channel 0 answers `code` for conversion `number`.
    fn answer(&mut self, number: u32, code: u32) {
        (self.inputs.done[0], self.inputs.codes[0]) = (number, code);
    }

    /// The number the last conversion was asked with.
    fn asked(&self) -> Option<u32> {
        self.outputs.commits.iter().rev().find_map(|commit| match (commit.site, &commit.bytes) {
            (Site::AdcConvert, SiteBytes::Word(number)) => Some(*number),
            _ => None,
        })
    }
}

#[test]
fn the_number_of_a_conversion_is_never_0_nor_one_already_answered() {
    // after u32::MAX comes 1
    let mut probe = SequencerProbe::of(u32::MAX, u32::MAX);
    let request = probe.sequencer.start(&[SequencerProbe::input()]);
    assert_eq!(probe.run(0), Attention::at(Tick(10)));
    assert_eq!(probe.run(10), Attention::at(Tick(30)));
    assert_eq!(probe.asked(), Some(1));
    probe.answer(1, 5);
    assert_eq!(probe.run(30), Attention::IDLE);
    assert_eq!(probe.sequencer.take(request), Some(Ok(vec![5])));

    // a firmware started again counts from 0, and the channel still answers the 1 of the run before: its 77 is not taken
    let mut probe = SequencerProbe::of(1, 0);
    let request = probe.sequencer.start(&[SequencerProbe::input()]);
    probe.run(0);
    probe.run(10);
    assert_eq!(probe.asked(), Some(2));
    probe.answer(2, 6);
    probe.run(30);
    assert_eq!(probe.sequencer.take(request), Some(Ok(vec![6])));
}

#[test]
#[should_panic(expected = "conversion 1 of ADC channel 0, asked at tick 10, had no answer of that number at tick 30")]
fn an_answer_of_another_number_is_a_fault() {
    let mut probe = SequencerProbe::of(0, 0);
    probe.sequencer.start(&[SequencerProbe::input()]);
    probe.run(0);
    probe.run(10);
    probe.answer(9, 5);
    probe.run(30);
}

#[test]
fn a_cancelled_conversion_opens_its_switch_and_gives_no_code() {
    let mut probe = SequencerProbe::of(0, 0);
    let dropped = probe.sequencer.start(&[SequencerProbe::input()]);
    let kept = probe.sequencer.start(&[SequencerProbe::input()]);
    probe.run(0);
    probe.sequencer.cancel(dropped);
    probe.outputs.commits.clear();
    // at 5 the switch opens and closes for the second request, which samples to 15
    assert_eq!(probe.run(5), Attention::at(Tick(15)));
    let switch: Vec<&SiteBytes> = probe.outputs.commits.iter().filter(|commit| commit.site == Site::AdcSample).map(|commit| &commit.bytes).collect();
    assert_eq!(switch, [&SiteBytes::Byte(0), &SiteBytes::Byte(1)]);
    probe.run(15);
    probe.answer(1, 9);
    probe.run(35);
    assert_eq!(probe.sequencer.take(dropped), None);
    assert_eq!(probe.sequencer.take(kept), Some(Ok(vec![9])));
}

#[test]
fn a_full_stream_says_where_it_lost_codes() {
    // rounds of one code each 100 ticks into a buffer of two: the third and the fourth are lost, and the one after a take is not
    let mut probe = SequencerProbe::of(0, 0);
    let request = probe.sequencer.stream(&[SequencerProbe::input()], Tick(100), 2);
    for round in 0..5 {
        if round == 4 {
            assert_eq!(probe.sequencer.take(request), Some(Ok(vec![100])));
        }
        let start = u64::from(round) * 100;
        assert_eq!(probe.run(start), Attention::at(Tick(start + 10)));
        probe.run(start + 10);
        probe.answer(round + 1, 100 + round);
        assert_eq!(probe.run(start + 30), Attention::at(Tick(start + 100)));
    }
    let left: Vec<_> = std::iter::from_fn(|| probe.sequencer.take(request)).collect();
    assert_eq!(left, [Ok(vec![101]), Err(StreamOverrun), Ok(vec![104])]);
}

//! `Peripheral`, the one extension point: a hardware function of the chip, run by the kernel on the firmware's side of
//! the link, and `PeripheralBus`, the pads and converters as it sees them.
//!
//! The kernel's rules, which every peripheral is written on:
//!
//! - It is run at every instant it asked for (`Attention`), in increasing order, with `PeripheralBus::now` that very
//!   instant, also when a call of the firmware took the time past it; and at the firmware's time after a driver changed
//!   it (`FirmwareClock::touch`).
//! - At one instant the peripherals run in the order they were attached, and again until a whole round changes no
//!   attention. So `advance` must bear being run with nothing to do, and must ask for no instant at or before `now`.
//! - What it knows of the time ahead it commits ahead, up to `PeripheralBus::window`; it wakes for nothing it knows.
//! - While a pad is in the attention of any peripheral, the window is `now`: nothing is written ahead. The firmware
//!   itself runs ahead of the circuit by no more than the least `latency` of those that watch a pad, which is 0 unless
//!   a peripheral says otherwise. A crossing it has passed runs the peripherals with the instant of the crossing.

use piperine_embedded::configuration::Pull;
use piperine_embedded::description::PinId;
use piperine_embedded::interrupt::InterruptSource;
use piperine_embedded::power_pwm::PwmEvent;

    use crate::link::{ADC_CHANNELS, Commit, SiteBytes, PAD_COUNT, RecordStream, Resume, Site};
use crate::reset::ResetCause;
use crate::tick::Tick;

/// A pad of the core, by its index in the arrays of `McuIo`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PadIndex(u8);

impl PadIndex {
    /// The pad of `pin`. A pin past the core's pads is a panic of the firmware naming it; `Simulated::claim` refuses it
    /// before, by the description.
    pub fn of(pin: PinId) -> PadIndex {
        assert!(usize::from(pin.0) < PAD_COUNT, "pin {} is not a pad of the core, which has {PAD_COUNT}", pin.0);
        PadIndex(pin.0)
    }

    /// The index.
    pub fn index(self) -> usize {
        usize::from(self.0)
    }
}

/// A set of pads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PadMask(u64);

impl PadMask {
    /// No pad.
    pub const NONE: PadMask = PadMask(0);

    /// The set of one pad.
    pub fn of(pad: PadIndex) -> PadMask {
        PadMask(1 << pad.0)
    }

    /// The pads of this set and of `other`.
    pub fn union(self, other: PadMask) -> PadMask {
        PadMask(self.0 | other.0)
    }

    /// The pads of this set that are not in `other`.
    pub fn without(self, other: PadMask) -> PadMask {
        PadMask(self.0 & !other.0)
    }

    /// The pads that are in this set and in `other`.
    pub fn intersection(self, other: PadMask) -> PadMask {
        PadMask(self.0 & other.0)
    }

    /// Whether `pad` is in the set.
    pub fn contains(self, pad: PadIndex) -> bool {
        self.0 >> pad.0 & 1 == 1
    }

    /// Whether the set is empty.
    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// The pads of the set, in increasing order.
    pub fn pads(self) -> impl Iterator<Item = PadIndex> {
        (0..PAD_COUNT as u8).map(PadIndex).filter(move |pad| self.contains(*pad))
    }
}

/// The level of a pad.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PadLevel {
    /// Low.
    Low,
    /// High.
    High,
    /// The pad never crossed a threshold.
    Unknown,
}

impl PadLevel {
    /// The level of the byte `code` of `McuIo`.
    pub fn of(code: u8) -> PadLevel {
        match code {
            0 => PadLevel::Low,
            1 => PadLevel::High,
            _ => PadLevel::Unknown,
        }
    }
}

/// What the core drives on a pad.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DriveCode {
    /// Low.
    Low,
    /// High.
    High,
    /// Nothing.
    Released,
}

impl DriveCode {
    /// The byte of `McuIo`.
    pub fn byte(self) -> u8 {
        match self {
            DriveCode::Low => 0,
            DriveCode::High => 1,
            DriveCode::Released => 2,
        }
    }
}

/// When a peripheral must run next. Each instant asked for, and each crossing, is a meeting with the solver, whose inputs
/// are then those of that microstep; idle is no instant and no pad, and costs it nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Attention {
    /// The next instant, after `PeripheralBus::now`.
    pub at: Option<Tick>,
    /// The pads whose crossings it must see.
    pub pads: PadMask,
    /// Whether it waits for the end of a conversion.
    pub conversions: bool,
    /// The least time from a crossing of `pads` to the first instant at which the peripheral needs an input or changes
    /// what a driver can read: the firmware may run that far ahead of the circuit while the pads are watched. 0, the
    /// default, keeps the firmware in step with the circuit; it means nothing without pads. A value longer than the
    /// truth gives wrong results.
    pub latency: Tick,
}

impl Attention {
    /// Nothing to do until a driver changes the peripheral.
    pub const IDLE: Attention = Attention { at: None, pads: PadMask::NONE, conversions: false, latency: Tick::ZERO };

    /// The attention of an instant alone.
    pub fn at(instant: Tick) -> Attention {
        Attention { at: Some(instant), ..Attention::IDLE }
    }

    /// The attention of the crossings of `pads` alone.
    pub fn pads(pads: PadMask) -> Attention {
        Attention { pads, ..Attention::IDLE }
    }

    /// This attention, its pads with the latency `latency`.
    pub fn with_latency(self, latency: Tick) -> Attention {
        Attention { latency, ..self }
    }

    /// The first instant of this attention and `other`, the pads and conversions of both, and the least latency of those
    /// that watch a pad.
    pub fn union(self, other: Attention) -> Attention {
        let at = match (self.at, other.at) {
            (Some(left), Some(right)) => Some(left.min(right)),
            (one, None) | (None, one) => one,
        };
        let latency = match (self.pads.is_empty(), other.pads.is_empty()) {
            (false, false) => self.latency.min(other.latency),
            (true, _) => other.latency,
            (false, true) => self.latency,
        };
        Attention { at, pads: self.pads.union(other.pads), conversions: self.conversions || other.conversions, latency }
    }
}

/// A hardware function of the chip.
pub trait Peripheral {
    /// Brings the hardware to `bus.now()`: samples the pads it reads, writes the pads it drives (also at later instants, up
    /// to `bus.window()`), raises its interrupts. Says when it must run next.
    fn advance(&mut self, bus: &mut PeripheralBus<'_>) -> Attention;
}

/// A peripheral another one starts in hardware, such as a converter a PWM triggers.
pub trait EventListener {
    /// The `event` it subscribed to happened at `at`, the instant the peripherals now run at.
    fn on_event(&mut self, event: PwmEvent, at: Tick);
}

/// What the peripherals wrote in a round, which the clock keeps.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BusOutputs {
    /// The commits, in the order they were made.
    pub commits: Vec<Commit>,
    /// The number of the last conversion asked of each ADC channel; 0 before any.
    pub conversions: [u32; ADC_CHANNELS],
    /// The interrupts raised, in order.
    pub raised: Vec<InterruptSource>,
    /// The restart asked for.
    pub reset: Option<ResetCause>,
}

/// The pads and converters as a peripheral sees them at one instant.
pub struct PeripheralBus<'a> {
    /// The instant.
    now: Tick,
    /// The latest instant an output may be written for.
    window: Tick,
    /// The inputs of the last resume, `edges` counted from the first one's.
    inputs: &'a Resume,
    /// What is written.
    outputs: &'a mut BusOutputs,
}

impl<'a> PeripheralBus<'a> {
    /// The bus at `now`, whose outputs go to `outputs`.
    pub fn new(now: Tick, window: Tick, inputs: &'a Resume, outputs: &'a mut BusOutputs) -> PeripheralBus<'a> {
        PeripheralBus { now, window, inputs, outputs }
    }

    /// The instant.
    pub fn now(&self) -> Tick {
        self.now
    }

    /// The latest instant an output may be written for.
    pub fn window(&self) -> Tick {
        self.window
    }

    /// The level of `pad`, of the microstep the core last ran in: a peripheral that needs the level of an instant asks for
    /// that instant and reads it then.
    pub fn level(&self, pad: PadIndex) -> PadLevel {
        PadLevel::of(self.inputs.levels[pad.index()])
    }

    /// The crossings counted on `pad` while it was watched, since the run started. It wraps.
    pub fn edges(&self, pad: PadIndex) -> u32 {
        self.inputs.edges[pad.index()]
    }

    /// Drives `pad` with `code` from `at` on, in place of whatever was to be driven at or after `at`.
    pub fn drive(&mut self, pad: PadIndex, code: DriveCode, at: Tick) {
        self.commit(Site::Drive, pad.index(), SiteBytes::Byte(code.byte()), at);
    }

    /// Gives `pad` the pull `pull` from `at` on.
    pub fn pull(&mut self, pad: PadIndex, pull: Pull, at: Tick) {
        let code = match pull {
            Pull::None => 0,
            Pull::Up => 1,
            Pull::Down => 2,
        };
        self.commit(Site::Pull, pad.index(), SiteBytes::Byte(code), at);
    }

    /// Turns the digital input of `pad` on or off from `at` on; off is the analog mode, in which no crossing is seen.
    pub fn sense(&mut self, pad: PadIndex, on: bool, at: Tick) {
        self.commit(Site::Sense, pad.index(), SiteBytes::Byte(u8::from(on)), at);
    }

    /// Closes or opens the sampling switch of ADC channel `channel` at `at`.
    pub fn sample(&mut self, channel: usize, closed: bool, at: Tick) {
        self.commit(Site::AdcSample, channel, SiteBytes::Byte(u8::from(closed)), at);
    }

    /// Converts what ADC channel `channel` holds at `at`; gives the number of the conversion, never 0.
    pub fn convert(&mut self, channel: usize, at: Tick) -> u32 {
        let number = self.outputs.conversions[channel].checked_add(1).unwrap_or(1);
        self.outputs.conversions[channel] = number;
        self.commit(Site::AdcConvert, channel, SiteBytes::Word(number), at);
        number
    }

    /// The code of conversion `number` of ADC channel `channel`, once it ended and until the next one does.
    pub fn converted(&self, channel: usize, number: u32) -> Option<u32> {
        (self.inputs.done[channel] == number).then_some(self.inputs.codes[channel])
    }

    /// Sets the word of DAC channel `channel` to `code` at `at`: the code, with bit 31 set for an output that is on its pad.
    pub fn output(&mut self, channel: usize, code: u32, at: Tick) {
        self.commit(Site::DacCode, channel, SiteBytes::Word(code), at);
    }

    /// Writes one record of `stream` at `at`, its bytes whole.
    pub fn record(&mut self, stream: RecordStream, bytes: Vec<u8>, at: Tick) {
        self.commit(Site::Record(stream), 0, SiteBytes::Record(bytes), at);
    }

    /// Raises the interrupt `source` now, and wakes who waits for it.
    pub fn raise(&mut self, source: InterruptSource) {
        self.outputs.raised.push(source);
    }

    /// Restarts the firmware now. The first cause of an instant is the one recorded.
    pub fn reset(&mut self, cause: ResetCause) {
        self.outputs.reset.get_or_insert(cause);
    }

    /// Keeps one commit. An instant outside `now` to `window` is a defect of the peripheral: a panic naming it.
    fn commit(&mut self, site: Site, element: usize, bytes: SiteBytes, at: Tick) {
        assert!(at >= self.now && at <= self.window, "an output on {site:?}[{element}] at tick {} is outside {} to {}", at.0, self.now.0, self.window.0);
        self.outputs.commits.push(Commit { site, element: element as u16, bytes, at });
    }
}

#[cfg(test)]
mod tests {
    use piperine_embedded::bus::{CanConfig, SpiConfig, UartConfig};
    use piperine_embedded::capture::CaptureConfig;
    use piperine_embedded::description::ChipDescription;
    use piperine_embedded::Level;

    use super::{Attention, BusOutputs, PadIndex, PadMask, Peripheral, PeripheralBus};
    use crate::link::{ADC_CHANNELS, Cause, PAD_COUNT, Resume};
    use crate::peripherals::can_controller::CanController;
    use crate::peripherals::i2c_target_port::I2cTargetPort;
    use crate::peripherals::input_capture::InputCapture;
    use crate::peripherals::pwm_timer::{BreakPad, PwmTimer};
    use crate::peripherals::quadrature_decoder::QuadratureDecoder;
    use crate::peripherals::spi_controller::SpiPads;
    use crate::peripherals::spi_target_port::SpiTargetPort;
    use crate::peripherals::uart_port::UartPort;
    use crate::tick::{Tick, TickLength};

    /// A peripheral that has just been made, over pads that are high.
    struct Idle;

    impl Idle {
        /// The latency of the pads `peripheral` watches when it first runs.
        fn latency(mut peripheral: impl Peripheral) -> Tick {
            let inputs = Resume {
                now: Tick::ZERO,
                cause: Cause::default(),
                levels: [1; PAD_COUNT],
                edges: [0; PAD_COUNT],
                done: [0; ADC_CHANNELS],
                codes: [0; ADC_CHANNELS],
                horizon: Tick(1_000),
            };
            let mut outputs = BusOutputs::default();
            let attention: Attention = peripheral.advance(&mut PeripheralBus::new(Tick::ZERO, Tick::ZERO, &inputs, &mut outputs));
            assert_ne!(attention.pads, PadMask::NONE, "the peripheral watches a pad");
            attention.latency
        }
    }

    #[test]
    fn only_an_idle_serial_port_and_an_idle_can_controller_let_the_firmware_run_ahead() {
        let chip = ChipDescription::GENERIC;
        let tick = TickLength::new(1e-9).expect("1 ns is a resolution");
        let (sda, scl) = (PadIndex(1), PadIndex(2));
        // Half a bit of 115 200 baud, and the sample point of a bit of 500 kbit/s.
        let port = UartPort::new(chip.uart_port(0), sda, scl, &UartConfig::default(), tick);
        assert_eq!(Idle::latency(port), Tick(4_340));
        let can = CanController::new(chip.can_port(0), sda, scl, &CanConfig::default(), tick);
        assert_eq!(Idle::latency(can), Tick(1_600));
        let pads = SpiPads { sck: scl, mosi: None, miso: None };
        let mut guarded = PwmTimer::new(chip.timer(0), chip.clocks.timer, tick);
        guarded.watch_break(BreakPad { pad: sda, active: Level::High, filter: Tick::ZERO });
        let lockstep = [
            Idle::latency(I2cTargetPort::new(chip.i2c_bus(0), sda, scl, 0x20)),
            Idle::latency(SpiTargetPort::new(chip.spi_bus(0), pads, sda, &SpiConfig::default())),
            Idle::latency(InputCapture::new(chip.timer(0), sda, &CaptureConfig::default(), chip.clocks.timer, tick)),
            Idle::latency(QuadratureDecoder::new(chip.timer(0), sda, scl, Tick::ZERO)),
            Idle::latency(guarded),
        ];
        assert_eq!(lockstep, [Tick::ZERO; 5]);
    }
}

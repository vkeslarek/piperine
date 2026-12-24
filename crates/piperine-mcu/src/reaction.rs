//! One transient of the core: what the reaction `run` does at each firing.
//!
//! It lets the firmware run to its next yield, commits what it gave at the instants it gave, and commits the wake: at the
//! instant waited for, with the pads waited for watched. It knows sites, elements, bytes and instants, and no peripheral.
//! The commits of one site are made in increasing instants, so a later one removes only the pending commits after it
//! (ABI §9.2).

use piperine_abi::device::Fault;
use piperine_abi::lens::ReactionFrameLens;
use piperine_abi::raw::aspect;
use piperine_abi::shape::index::ReadPosition;

use crate::description_check::ElectricalSide;
use crate::link::{ADC_CHANNELS, Cause, DetachedThreads, FirmwareLink, LinkFault, PAD_COUNT, Resume};
use crate::shape::{RunReads, RunSites};
use crate::tick::{FirmwareTiming, Tick, TickLength};

/// The fault codes of the core (ABI §8.5: a device chooses its codes).
pub struct McuFault;

impl McuFault {
    /// The firmware panicked, hung or already failed.
    pub const FIRMWARE: u32 = 1;
    /// A timing param or the resolution cannot run.
    pub const TIMING: u32 = 2;
    /// The library was built with `panic = "abort"`.
    pub const BUILD: u32 = 3;
    /// The circuit broke the core's protocol: a conversion that answers no request, a wake out of time, a port that is
    /// not the core's, a chip that is not the firmware's.
    pub const PROTOCOL: u32 = 4;

    /// The fault of a link failure, the firmware time in seconds.
    pub fn of_link(fault: LinkFault, resolution: TickLength) -> Fault {
        let message = match fault {
            LinkFault::Panicked { message, at } => format!("the firmware panicked at t = {:e} s: {message}", resolution.seconds_of(at)),
            LinkFault::Hang { watchdog, at, interrupt, detached } => format!(
                "the firmware made no HAL call for {} s of real time after t = {:e} s{} (a loop with no HAL call?); {}",
                watchdog.as_secs_f64(),
                resolution.seconds_of(at),
                LinkFault::inside(interrupt),
                DetachedThreads::sentence(detached)
            ),
            LinkFault::Ended => "the firmware already failed and runs no more".to_string(),
        };
        Fault::new(McuFault::FIRMWARE, message)
    }

    /// A fault of the protocol between the core and its circuit.
    pub fn protocol(message: String) -> Fault {
        Fault::new(McuFault::PROTOCOL, message)
    }
}

/// What the reaction reads, decoded.
#[derive(Clone, Debug, PartialEq)]
pub struct RunInputs {
    /// Whether a transient runs.
    pub transient: bool,
    /// The session's seconds per tick.
    pub resolution: f64,
    /// The tick of the instant.
    pub tick: i64,
    /// The events that fired.
    pub cause: Cause,
    /// The level of each pad.
    pub levels: [u8; PAD_COUNT],
    /// The crossings counted on each pad.
    pub edges: [u32; PAD_COUNT],
    /// The number of the last conversion of each ADC channel.
    pub done: [u32; ADC_CHANNELS],
    /// Its code.
    pub codes: [u32; ADC_CHANNELS],
    /// What the electrical side of the chip is.
    pub electrical: ElectricalSide,
    /// Whether the supply is under its brown-out level.
    pub brown_out: bool,
}

impl RunInputs {
    /// Reads the frame of `run`.
    pub fn read(frame: &ReactionFrameLens<'_>, reads: &RunReads) -> Result<RunInputs, Fault> {
        let fired = |position: ReadPosition| frame.read::<u8>(position).map(|byte| byte != 0);
        Ok(RunInputs {
            transient: fired(reads.transient)?,
            resolution: frame.read::<f64>(reads.resolution)?,
            tick: frame.read::<i64>(reads.tick)?,
            cause: Cause {
                start: fired(reads.start)?,
                wake: fired(reads.wake)?,
                edge: fired(reads.crossed)?,
                converted: fired(reads.converted)?,
                supply: fired(reads.supplied)?,
            },
            levels: RunInputs::elements(frame, reads.level, "level", |bytes| bytes.first().copied())?,
            edges: RunInputs::elements(frame, reads.edge, "edge", RunInputs::word)?,
            done: RunInputs::elements(frame, reads.adc_done, "adc_done", RunInputs::word)?,
            codes: RunInputs::elements(frame, reads.adc_code, "adc_code", RunInputs::word)?,
            electrical: ElectricalSide {
                pads: frame.read::<u8>(reads.electrical.pads)?,
                adc_channels: frame.read::<u8>(reads.electrical.adc_channels)?,
                dac_channels: frame.read::<u8>(reads.electrical.dac_channels)?,
                adc_bits: frame.read::<u8>(reads.electrical.adc_bits)?,
                dac_bits: frame.read::<u8>(reads.electrical.dac_bits)?,
            },
            brown_out: fired(reads.brown_out)?,
        })
    }

    /// The `N` elements of the whole-array read at `position`, each decoded by `decode`.
    fn elements<T: Copy, const N: usize>(
        frame: &ReactionFrameLens<'_>,
        position: ReadPosition,
        port: &str,
        decode: impl Fn(&[u8]) -> Option<T>,
    ) -> Result<[T; N], Fault> {
        let view = frame.array(position)?;
        let mut values = Vec::with_capacity(N);
        for element in 0..N {
            let value = view.element(element as u64, aspect::DISCRETE_PIN_VALUE).and_then(&decode);
            values.push(value.ok_or_else(|| McuFault::protocol(format!("`{port}` has no element {element}: the core has {N}")))?);
        }
        values.try_into().map_err(|_| McuFault::protocol(format!("`{port}` has not {N} elements")))
    }

    /// A little-endian `u32` from the first four bytes.
    fn word(bytes: &[u8]) -> Option<u32> {
        bytes.get(..4).and_then(|word| word.try_into().ok()).map(u32::from_le_bytes)
    }
}

/// One transient of the core: its firmware thread, its timing and its time origin.
pub struct CoreRun {
    /// The link to the firmware thread.
    link: FirmwareLink,
    /// The costs, the lookahead and the resolution.
    timing: FirmwareTiming,
    /// The tick the transient started at: firmware time 0.
    origin: i64,
}

impl CoreRun {
    /// A run of the firmware behind `link`, started at `origin`, before its first resume.
    pub fn new(link: FirmwareLink, timing: FirmwareTiming, origin: i64) -> CoreRun {
        CoreRun { link, timing, origin }
    }

    /// The reaction at one firing: lets the firmware run if this firing is one it waits for, and commits its outputs and
    /// its wake.
    pub fn react(&mut self, inputs: &RunInputs, _frame: &ReactionFrameLens<'_>, _sites: &RunSites) -> Result<(), Fault> {
        let now = self.firmware_time(inputs.tick)?;
        let answer = self.link.resume(self.resume_of(inputs, now)).map_err(|fault| McuFault::of_link(fault, self.timing.resolution))?;
        Err(McuFault::protocol(format!("not built yet (mcu-toolkit T12): the reaction of the core to {} outputs of the firmware", answer.commits.len())))
    }

    /// The resume of the instant `now` with the inputs read.
    fn resume_of(&self, inputs: &RunInputs, now: Tick) -> Resume {
        let horizon = now.after(self.timing.lookahead);
        Resume { now, cause: inputs.cause, levels: inputs.levels, edges: inputs.edges, done: inputs.done, codes: inputs.codes, horizon }
    }

    /// The firmware time of the instant `tick`.
    fn firmware_time(&self, tick: i64) -> Result<Tick, Fault> {
        u64::try_from(tick - self.origin)
            .map(Tick)
            .map_err(|_| McuFault::protocol(format!("the core runs at tick {tick}, before its start at tick {}", self.origin)))
    }
}

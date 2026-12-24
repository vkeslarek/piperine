//! One transient of the core: what the reaction `run` does at each firing.
//!
//! It lets the firmware run to its next yield, commits what it gave at the instants it gave, and commits the wake: at the
//! instant waited for, with the pads waited for watched. It knows sites, elements, bytes and instants, and no peripheral.
//! The commits of one site are made in increasing instants, so a later one removes only the pending commits after it
//! (ABI §9.2).
//!
//! A firing answers the firmware when it is one the firmware waits for; any other changes nothing. The state it leaves on
//! the ports is read at the next resume. A firmware that asks to start again, or whose supply falls, is stopped here
//! (`crate::reset`).

use piperine_abi::device::Fault;
use piperine_abi::lens::ReactionFrameLens;
use piperine_abi::raw::aspect;
use piperine_abi::shape::index::ReadPosition;

use crate::description_check::ElectricalSide;
use crate::device::CoreSettings;
use crate::limits::{LimitRecord, MemoryResource};
use crate::link::{ADC_CHANNELS, Cause, Commit, DetachedThreads, LinkFault, LockstepLink, PAD_COUNT, RecordStream, Resume, Site, SiteBytes, Wake, Yield};
use crate::peripheral::PadMask;
use crate::reset::{ChipRelease, ResetCause, ResetRecord};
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
    /// The firmware takes more memory than its chip has, and `enforce_limits` is set.
    pub const LIMITS: u32 = 5;

    /// The fault of a link failure, the firmware time in seconds.
    pub fn of_link(fault: LinkFault, resolution: TickLength) -> Fault {
        let message = match fault {
            LinkFault::Panicked { message, at } => format!("the firmware panicked at t = {:e} s: {message}", resolution.seconds_of(at)),
            LinkFault::Hang { watchdog, at, interrupt, detached } => format!(
                "the firmware made no HAL call for {} s of real time after t = {:e} s{} (a loop with no HAL call?); {}",
                watchdog.as_secs_f64(),
                resolution.seconds_of(at),
                LinkFault::inside(interrupt.map(|source| format!("{source:?}")).as_deref()),
                DetachedThreads::sentence(detached)
            ),
            LinkFault::Killed { watchdog, at, interrupt } => format!(
                "the firmware made no HAL call for {} s of real time after t = {:e} s{} (a loop with no HAL call?); its process was killed",
                watchdog.as_secs_f64(),
                resolution.seconds_of(at),
                LinkFault::inside(interrupt.as_deref())
            ),
            LinkFault::Died { status, at } => format!("the firmware's process ended by itself after t = {:e} s: {status}", resolution.seconds_of(at)),
            LinkFault::Broken { reason, at } => format!("{reason}, after t = {:e} s; it was killed", resolution.seconds_of(at)),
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

/// The longest wait one commit of the wake spans, in ticks: a delay is given in seconds, and past 2^52 ticks an `f64` no
/// longer holds each of them. A longer wait is made of several.
const LONGEST_WAIT: Tick = Tick(1 << 50);

/// The commits of one firing.
struct CommitPlan {
    /// The instant of the reaction.
    now: Tick,
    /// The commits, in the order they were planned.
    commits: Vec<Commit>,
}

impl CommitPlan {
    /// Makes the commits in increasing instants; a stable sort keeps the order within one instant.
    fn commit(mut self, frame: &ReactionFrameLens<'_>, sites: &RunSites, resolution: TickLength) -> Result<(), Fault> {
        self.commits.sort_by_key(|commit| commit.at);
        for commit in &self.commits {
            let site = frame.commit_site(sites.of(commit.site));
            let site = match commit.site {
                Site::Record(_) => site,
                _ => site.element(u64::from(commit.element)),
            };
            let after = resolution.seconds_of(commit.at.since(self.now));
            match &commit.bytes {
                SiteBytes::Byte(byte) => site.commit_bytes_at(0, &[*byte], after)?,
                SiteBytes::Word(word) => site.commit_bytes_at(0, &word.to_le_bytes(), after)?,
                SiteBytes::Record(record) => site.commit_bytes_at(0, record, after)?,
            }
        }
        Ok(())
    }

    /// Plans the watch of each pad that is in one of the two sets alone: those of `next` on, the others off.
    fn watch(&mut self, held: PadMask, next: PadMask) {
        for (pads, on) in [(held.without(next), 0), (next.without(held), 1)] {
            for pad in pads.pads() {
                self.commits.push(Commit { site: Site::Watch, element: pad.index() as u16, bytes: SiteBytes::Byte(on), at: self.now });
            }
        }
    }
}

/// The numbers of the conversions, the same for every run of the firmware in one transient. Each run counts from 1, and the
/// converters keep the number of the last conversion of the run before: a number of the run is moved past those already
/// asked, so an old conversion never answers a new one.
#[derive(Clone, Copy, Default)]
struct ConversionNumbers {
    /// For each channel, the last number asked by the runs before this one.
    base: [u32; ADC_CHANNELS],
    /// For each channel, the last number asked.
    asked: [u32; ADC_CHANNELS],
}

impl ConversionNumbers {
    /// The numbers before they start again: 1 to `u32::MAX`, as `PeripheralBus::convert` counts.
    const CYCLE: u64 = u32::MAX as u64;

    /// The run that follows counts from 1 again.
    fn start_run(&mut self) {
        self.base = self.asked;
    }

    /// The number on the wire of `number`, which the run asked for on `channel`.
    fn ask(&mut self, channel: usize, number: u32) -> u32 {
        let moved = ConversionNumbers::moved(number, u64::from(self.base[channel]));
        self.asked[channel] = moved;
        moved
    }

    /// The run's own numbers of the conversions `done` on the wire.
    fn of_run(&self, mut done: [u32; ADC_CHANNELS]) -> [u32; ADC_CHANNELS] {
        for (number, base) in done.iter_mut().zip(self.base) {
            *number = ConversionNumbers::moved(*number, ConversionNumbers::CYCLE - u64::from(base));
        }
        done
    }

    /// `number` moved `by` steps on in the cycle; 0, no conversion, stays 0.
    fn moved(number: u32, by: u64) -> u32 {
        match number.checked_sub(1) {
            Some(from_zero) => ((u64::from(from_zero) + by) % ConversionNumbers::CYCLE + 1) as u32,
            None => 0,
        }
    }
}

/// One run of the firmware from its entry: its thread, what it waits for and what it gave for later.
struct RunningFirmware {
    /// The link to the firmware thread.
    link: Box<dyn LockstepLink>,
    /// What the firmware waits for.
    waits: Wake,
    /// The pads whose `watch` is 1.
    watched: PadMask,
    /// The levels in the microstep the last pads began to be watched in, until the firing after it: a crossing in that very
    /// microstep is not counted, and shows only as another level.
    arming: Option<[u8; PAD_COUNT]>,
    /// The records due after the present instant, in increasing instants. A record cannot be taken back once it is
    /// committed, so it waits here for its instant.
    records: Vec<Commit>,
}

impl RunningFirmware {
    /// The firmware behind `link`, before its first resume.
    fn behind(link: Box<dyn LockstepLink>) -> RunningFirmware {
        RunningFirmware { link, waits: Wake::default(), watched: PadMask::NONE, arming: None, records: Vec::new() }
    }

    /// Plans the records whose instant has come.
    fn take_records(&mut self, plan: &mut CommitPlan) {
        let due = self.records.partition_point(|record| record.at <= plan.now);
        plan.commits.extend(self.records.drain(..due));
    }

    /// Why this firing answers the firmware, if it does: the instant it waits for, a crossing of a pad it watches, or the end
    /// of a conversion it waits for. Any other firing (a crossing of a pad it has just let go) is left for the firmware to
    /// find in the inputs of its next resume.
    fn answered(&mut self, inputs: &RunInputs, now: Tick) -> Option<Cause> {
        let waits = self.waits;
        let missed = match self.arming.take_if(|_| inputs.cause.wake) {
            Some(levels) => waits.pads.pads().any(|pad| levels[pad.index()] != inputs.levels[pad.index()]),
            None => false,
        };
        let cause = Cause {
            wake: inputs.cause.wake && waits.at == Some(now),
            edge: !waits.pads.is_empty() && (inputs.cause.edge || missed),
            converted: waits.conversions && inputs.cause.converted,
            ..Cause::default()
        };
        (cause.wake || cause.edge || cause.converted).then_some(cause)
    }

    /// Plans what the firmware gave up to its horizon, and takes what it waits for now.
    fn accept(&mut self, answer: Yield, horizon: Tick, inputs: &RunInputs, plan: &mut CommitPlan) -> Result<(), Fault> {
        let now = plan.now;
        for commit in answer.commits {
            if commit.at < now || commit.at > horizon {
                let Commit { site, element, at, .. } = commit;
                return Err(McuFault::protocol(format!(
                    "the firmware wrote {site:?}[{element}] for firmware tick {}, outside {} to its horizon {}",
                    at.0, now.0, horizon.0
                )));
            }
            if matches!(commit.site, Site::Record(_)) && commit.at > now {
                let place = self.records.partition_point(|record| record.at <= commit.at);
                self.records.insert(place, commit);
            } else {
                plan.commits.push(commit);
            }
        }
        if let Some(at) = answer.wake.at.filter(|at| *at < now) {
            return Err(McuFault::protocol(format!("the firmware waits at firmware tick {} for tick {}, which is past", now.0, at.0)));
        }
        let pads = answer.wake.pads;
        self.arming = (!pads.without(self.watched).is_empty()).then_some(inputs.levels);
        plan.watch(self.watched, pads);
        self.watched = pads;
        self.waits = answer.wake;
        Ok(())
    }

    /// The next instant the core must run at for this firmware: at once after a pad began to be watched, else the first of
    /// the instant it waits for and the next record's; `None` when neither is there.
    fn next_wake(&self, now: Tick) -> Option<Tick> {
        if self.arming.is_some() {
            return Some(now);
        }
        self.waits.at.into_iter().chain(self.records.first().map(|record| record.at)).min()
    }
}

/// What a run does with a number over the chip's limit.
struct LimitVerdict {
    /// Whether it fails the run.
    enforced: bool,
    /// The memories already warned of.
    warned: Vec<MemoryResource>,
}

impl LimitVerdict {
    /// Judges the records of `limits` among `commits`: the first one over its limit is a fault where the limits are enforced,
    /// else a warning on the standard error, once for each memory in a run.
    fn judge(&mut self, commits: &[Commit], resolution: TickLength) -> Result<(), Fault> {
        for commit in commits {
            let (Site::Record(RecordStream::Limits), SiteBytes::Record(bytes)) = (commit.site, &commit.bytes) else { continue };
            let Some((resource, excess)) = LimitRecord::excess_in(bytes) else { continue };
            let message = format!("the firmware takes more memory than its chip has, at t = {:e} s: {excess}", resolution.seconds_of(commit.at));
            if self.enforced {
                return Err(Fault::new(McuFault::LIMITS, message));
            }
            if !self.warned.contains(&resource) {
                self.warned.push(resource);
                eprintln!("piperine-mcu: warning: {message}");
            }
        }
        Ok(())
    }
}

/// Where the core is.
enum CoreStage {
    /// The firmware starts at the next firing of the wake, one microstep on; the cause is that of a restart.
    Starting(Option<ResetCause>),
    /// The supply is under its brown-out level: no firmware, every pad released. The cause is that of the start that follows.
    Held(Option<ResetCause>),
    /// The firmware runs.
    Running(Box<RunningFirmware>),
    /// The firmware failed, and the run with it.
    Failed,
}

/// Starts a thread of the firmware: at the start and at each restart.
pub type FirmwareLauncher = Box<dyn Fn() -> Result<Box<dyn LockstepLink>, Fault> + Send>;

/// One transient of the core: the firmware, its timing and its time origin, and the instant the core runs at next.
///
/// The firmware starts one microstep after the event `start`: the thresholds the operating point crossed have then settled,
/// and the first level it reads is the circuit's. A restart (`crate::reset`) is one microstep too, so a firmware that
/// restarts for ever at one instant fails the run at the engine's limit of microsteps.
pub struct CoreRun {
    /// Starts the firmware.
    launcher: FirmwareLauncher,
    /// The costs, the lookahead and the resolution.
    timing: FirmwareTiming,
    /// The tick the transient started at: firmware time 0.
    origin: i64,
    /// Whether each start of the firmware finds its `static` values as the library sets them.
    cleared: bool,
    /// Where the core is.
    stage: CoreStage,
    /// The numbers of the conversions.
    conversions: ConversionNumbers,
    /// What is done with a number over the chip's limit.
    limits: LimitVerdict,
    /// The instant of the pending `wake`.
    pending: Option<Tick>,
}

impl CoreRun {
    /// A run of the firmware `launcher` starts, of a transient started at `origin`, with the core's `settings`: a restart
    /// initialises the `static` values again where the firmware is isolated.
    pub fn new(launcher: FirmwareLauncher, timing: FirmwareTiming, origin: i64, settings: &CoreSettings) -> CoreRun {
        CoreRun {
            launcher,
            timing,
            origin,
            cleared: settings.isolated,
            stage: CoreStage::Starting(None),
            conversions: ConversionNumbers::default(),
            limits: LimitVerdict { enforced: settings.enforce_limits, warned: Vec::new() },
            pending: None,
        }
    }

    /// The reaction at one firing: lets the firmware run if this firing is one it waits for, stops it when the supply fell,
    /// and commits the outputs and the wake.
    pub fn react(&mut self, inputs: &RunInputs, frame: &ReactionFrameLens<'_>, sites: &RunSites) -> Result<(), Fault> {
        let now = self.firmware_time(inputs.tick)?;
        if inputs.cause.wake {
            self.take_wake(now)?;
        }
        let mut plan = CommitPlan { now, commits: Vec::new() };
        self.stage = match std::mem::replace(&mut self.stage, CoreStage::Failed) {
            CoreStage::Failed => return Err(McuFault::of_link(LinkFault::Ended, self.timing.resolution)),
            stage if inputs.brown_out => CoreRun::hold(stage, &mut plan),
            CoreStage::Held(cause) => CoreStage::Starting(cause),
            CoreStage::Starting(cause) if inputs.cause.wake => self.launch(cause, inputs, &mut plan)?,
            CoreStage::Starting(cause) => CoreStage::Starting(cause),
            CoreStage::Running(firmware) => self.go_on(firmware, inputs, &mut plan)?,
        };
        plan.commit(frame, sites, self.timing.resolution)?;
        self.schedule(now, frame, sites)
    }

    /// The pending wake has fired: at the instant it was committed for, or the circuit broke the protocol.
    fn take_wake(&mut self, now: Tick) -> Result<(), Fault> {
        match self.pending.take() {
            Some(at) if at == now => Ok(()),
            Some(at) => Err(McuFault::protocol(format!("the wake of firmware tick {} fired at firmware tick {}", at.0, now.0))),
            None => Err(McuFault::protocol(format!("a wake nobody asked for fired at firmware tick {}", now.0))),
        }
    }

    /// The core with the supply under its brown-out level: a firmware that ran is stopped and its pads released.
    fn hold(stage: CoreStage, plan: &mut CommitPlan) -> CoreStage {
        match stage {
            CoreStage::Running(mut firmware) => {
                firmware.take_records(plan);
                CoreRun::stop(firmware, plan);
                CoreStage::Held(Some(ResetCause::BrownOut))
            }
            CoreStage::Starting(cause) => CoreStage::Held(cause.map(|_| ResetCause::BrownOut)),
            held => held,
        }
    }

    /// Stops the firmware and joins its thread, and plans the release of the chip in place of all it gave for later.
    fn stop(firmware: Box<RunningFirmware>, plan: &mut CommitPlan) {
        drop(firmware);
        let now = plan.now;
        plan.commits.retain(|commit| commit.at <= now);
        plan.commits.extend(ChipRelease::commits(now));
    }

    /// Starts the firmware, with the record of a restart, and lets it run to its first yield.
    fn launch(&mut self, cause: Option<ResetCause>, inputs: &RunInputs, plan: &mut CommitPlan) -> Result<CoreStage, Fault> {
        self.conversions.start_run();
        if let Some(cause) = cause {
            let bytes = SiteBytes::Record(ResetRecord { cause, cleared: self.cleared }.bytes());
            plan.commits.push(Commit { site: Site::Record(RecordStream::Reset), element: 0, bytes, at: plan.now });
        }
        let firmware = Box::new(RunningFirmware::behind((self.launcher)()?));
        self.resume(firmware, Cause { start: true, ..Cause::default() }, inputs, plan)
    }

    /// The firmware at one firing: resumed when it is one it waits for.
    fn go_on(&mut self, mut firmware: Box<RunningFirmware>, inputs: &RunInputs, plan: &mut CommitPlan) -> Result<CoreStage, Fault> {
        firmware.take_records(plan);
        match firmware.answered(inputs, plan.now) {
            Some(cause) => self.resume(firmware, cause, inputs, plan),
            None => Ok(CoreStage::Running(firmware)),
        }
    }

    /// Lets the firmware run from this instant to its next yield, and stops it when it asks to start again.
    fn resume(&mut self, mut firmware: Box<RunningFirmware>, cause: Cause, inputs: &RunInputs, plan: &mut CommitPlan) -> Result<CoreStage, Fault> {
        let horizon = plan.now.after(self.timing.lookahead);
        let done = self.conversions.of_run(inputs.done);
        let resume = Resume { now: plan.now, cause, levels: inputs.levels, edges: inputs.edges, done, codes: inputs.codes, horizon };
        let mut answer = firmware.link.resume(resume).map_err(|fault| McuFault::of_link(fault, self.timing.resolution))?;
        self.limits.judge(&answer.commits, self.timing.resolution)?;
        let restart = ResetRecord::taken_from(&mut answer.commits);
        for commit in &mut answer.commits {
            if let (Site::AdcConvert, SiteBytes::Word(number)) = (commit.site, &mut commit.bytes) {
                *number = self.conversions.ask(usize::from(commit.element), *number);
            }
        }
        firmware.accept(answer, horizon, inputs, plan)?;
        match restart {
            Some(cause) => {
                CoreRun::stop(firmware, plan);
                Ok(CoreStage::Starting(Some(cause)))
            }
            None => Ok(CoreStage::Running(firmware)),
        }
    }

    /// The next instant the core must run at: at once before a start, at none while the supply holds the firmware, else when
    /// the firmware asks.
    fn next_wake(&self, now: Tick) -> Option<Tick> {
        let next = match &self.stage {
            CoreStage::Starting(_) => now,
            CoreStage::Running(firmware) => firmware.next_wake(now)?,
            CoreStage::Held(_) | CoreStage::Failed => return None,
        };
        Some(if next.since(now) > LONGEST_WAIT { now.after(LONGEST_WAIT) } else { next })
    }

    /// Commits the wake when it is not the one pending. The site keeps one: a commit replaces it, and one that never comes
    /// due takes it away.
    fn schedule(&mut self, now: Tick, frame: &ReactionFrameLens<'_>, sites: &RunSites) -> Result<(), Fault> {
        let next = self.next_wake(now);
        if next == self.pending {
            return Ok(());
        }
        self.pending = next;
        let after = next.map_or(f64::INFINITY, |at| self.timing.resolution.seconds_of(at.since(now)));
        frame.commit_site(sites.wake).fire(after)
    }

    /// The firmware time of the instant `tick`.
    fn firmware_time(&self, tick: i64) -> Result<Tick, Fault> {
        u64::try_from(tick - self.origin)
            .map(Tick)
            .map_err(|_| McuFault::protocol(format!("the core runs at tick {tick}, before its start at tick {}", self.origin)))
    }
}

#[cfg(test)]
mod tests {
    use super::ConversionNumbers;
    use crate::link::ADC_CHANNELS;

    #[test]
    fn a_conversion_of_an_earlier_run_answers_no_later_one() {
        let mut numbers = ConversionNumbers::default();
        // The first run asks three on channel 2: its numbers are those on the wire.
        assert_eq!([1, 2, 3].map(|number| numbers.ask(2, number)), [1, 2, 3]);
        numbers.start_run();
        // The second counts from 1 again: 4 and 5 on the wire. The third conversion of the first run, or its second still on
        // the converter, is none of its own.
        let done = |number: u32| std::array::from_fn::<u32, ADC_CHANNELS, _>(|channel| if channel == 2 { number } else { 0 });
        assert_eq!(numbers.of_run(done(3))[2], u32::MAX, "the last of the run before");
        assert_eq!(numbers.of_run(done(2))[2], u32::MAX - 1);
        assert_eq!([1, 2].map(|number| numbers.ask(2, number)), [4, 5]);
        assert_eq!(numbers.of_run(done(4)), done(1));
        assert_eq!(numbers.of_run(done(5)), done(2));
        assert_eq!(numbers.of_run(done(0)), done(0), "no conversion is none");
        // The cycle has no 0: after u32::MAX comes 1.
        numbers.asked[2] = u32::MAX - 1;
        numbers.start_run();
        assert_eq!([1, 2, 3].map(|number| numbers.ask(2, number)), [u32::MAX, 1, 2]);
        assert_eq!([u32::MAX, 1, 2].map(|wire| numbers.of_run(done(wire))[2]), [1, 2, 3]);
    }
}

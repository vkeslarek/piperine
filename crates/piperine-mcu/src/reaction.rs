//! One transient of the core: what the reaction `run` does at each firing.
//!
//! It lets the firmware run to its next yield, commits what it gave at the instants it gave, and commits the wake: at the
//! instant waited for, with the pads waited for watched. It knows sites, elements, bytes and instants, and no peripheral.
//! The commits of one site are made in increasing instants, so a later one removes only the pending commits after it
//! (ABI §9.2).
//!
//! A firing answers the firmware when it is one the firmware waits for; any other changes nothing. The state it leaves on
//! the ports is read at the next resume.

use piperine_abi::device::Fault;
use piperine_abi::lens::ReactionFrameLens;
use piperine_abi::raw::aspect;
use piperine_abi::shape::index::ReadPosition;

use crate::description_check::ElectricalSide;
use crate::link::{ADC_CHANNELS, Cause, Commit, DetachedThreads, FirmwareLink, LinkFault, PAD_COUNT, Resume, Site, SiteBytes, Wake, Yield};
use crate::peripheral::PadMask;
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

/// One transient of the core: its firmware thread, its timing and its time origin, what the firmware waits for and what
/// is still to be committed.
///
/// The firmware starts one microstep after the event `start`: the thresholds the operating point crossed have then settled,
/// and the first level it reads is the circuit's.
pub struct CoreRun {
    /// The link to the firmware thread.
    link: FirmwareLink,
    /// The costs, the lookahead and the resolution.
    timing: FirmwareTiming,
    /// The tick the transient started at: firmware time 0.
    origin: i64,
    /// What the firmware waits for; `None` before its first resume.
    waits: Option<Wake>,
    /// The pads whose `watch` is 1.
    watched: PadMask,
    /// The levels in the microstep the last pads began to be watched in, until the firing after it: a crossing in that very
    /// microstep is not counted, and shows only as another level.
    arming: Option<[u8; PAD_COUNT]>,
    /// The records due after the present instant, in increasing instants. A record cannot be taken back once it is
    /// committed, so it waits here for its instant.
    records: Vec<Commit>,
    /// The instant of the pending `wake`.
    pending: Option<Tick>,
}

impl CoreRun {
    /// A run of the firmware behind `link`, started at `origin`, before its first resume.
    pub fn new(link: FirmwareLink, timing: FirmwareTiming, origin: i64) -> CoreRun {
        CoreRun { link, timing, origin, waits: None, watched: PadMask::NONE, arming: None, records: Vec::new(), pending: None }
    }

    /// The reaction at one firing: lets the firmware run if this firing is one it waits for, and commits its outputs and
    /// its wake.
    pub fn react(&mut self, inputs: &RunInputs, frame: &ReactionFrameLens<'_>, sites: &RunSites) -> Result<(), Fault> {
        let now = self.firmware_time(inputs.tick)?;
        if inputs.cause.wake {
            self.take_wake(now)?;
        }
        let mut plan = CommitPlan { now, commits: Vec::new() };
        self.take_records(&mut plan);
        if let Some(cause) = self.answered(inputs, now) {
            let resume = self.resume_of(inputs, cause, now);
            let horizon = resume.horizon;
            let answer = self.link.resume(resume).map_err(|fault| McuFault::of_link(fault, self.timing.resolution))?;
            self.accept(answer, horizon, inputs, &mut plan)?;
        }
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

    /// Plans the records whose instant has come.
    fn take_records(&mut self, plan: &mut CommitPlan) {
        let due = self.records.partition_point(|record| record.at <= plan.now);
        plan.commits.extend(self.records.drain(..due));
    }

    /// Why this firing answers the firmware, if it does: its start, the instant it waits for, a crossing of a pad it
    /// watches, or the end of a conversion it waits for. Any other firing (a crossing of a pad it has just let go) is left
    /// for the firmware to find in the inputs of its next resume.
    fn answered(&mut self, inputs: &RunInputs, now: Tick) -> Option<Cause> {
        let Some(waits) = self.waits else { return inputs.cause.wake.then_some(Cause { start: true, ..Cause::default() }) };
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
        self.waits = Some(answer.wake);
        Ok(())
    }

    /// The next instant the core must run at: at once before the firmware's first resume and after a pad began to be
    /// watched, else the first of the instant the firmware waits for and the next record's; `None` when neither is there.
    fn next_wake(&self, now: Tick) -> Option<Tick> {
        if self.arming.is_some() {
            return Some(now);
        }
        let Some(waits) = self.waits else { return Some(now) };
        let next = waits.at.into_iter().chain(self.records.first().map(|record| record.at)).min()?;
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

    /// The resume of the instant `now` with the inputs read.
    fn resume_of(&self, inputs: &RunInputs, cause: Cause, now: Tick) -> Resume {
        let horizon = now.after(self.timing.lookahead);
        Resume { now, cause, levels: inputs.levels, edges: inputs.edges, done: inputs.done, codes: inputs.codes, horizon }
    }

    /// The firmware time of the instant `tick`.
    fn firmware_time(&self, tick: i64) -> Result<Tick, Fault> {
        u64::try_from(tick - self.origin)
            .map(Tick)
            .map_err(|_| McuFault::protocol(format!("the core runs at tick {tick}, before its start at tick {}", self.origin)))
    }
}

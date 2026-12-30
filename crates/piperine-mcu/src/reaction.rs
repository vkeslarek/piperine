//! One transient of the MCU core: what the reaction `run` does at each firing (design §3.4, steps 2 to 7).
//!
//! The reaction answers what the firmware waits for, lets it run to its next yield, and commits what it wrote:
//!
//! 1. A `FirmwareWait::Digital` or `FirmwareWait::Time` is answered at the wake of its instant, with the `level` snapshot of that
//!    microstep. A `FirmwareWait::Analog` sends a request (`adc_request[k]`, the next sequence number) at its instant and is
//!    answered at the `adc_ready` whose `adc_reply[k]` echoes it, with `adc_code[k]`.
//! 2. Each `Effect` is committed on its site, due `(at − now) × resolution` later; a PWM effect starts a
//!    `PwmGenerator`, whose edges are committed on `drive` up to the next wake.
//! 3. The next wake is the instant waited for; while a PWM wave runs it is at most `now + lookahead`, so the edges
//!    are committed in windows. The commits of one site are made in increasing instants, so a later commit removes
//!    only the pending commits after it (ABI §9.2): a plain write after a PWM wins from its instant on.

use piperine_abi::seconds::Seconds;
use piperine_abi::device::Fault;
use piperine_abi::layout::TextLeaf;
use piperine_abi::lens::ReactionFrameLens;
use piperine_abi::raw::aspect;
use piperine_abi::shape::index::{CommitSiteIndex, ReadPosition};

use crate::link::{ADC_CHANNELS, AdcReading, ConverterBits, DetachedThreads, Effect, FirmwareLink, LinkFault, PIN_COUNT, Resume, FirmwareWait};
use crate::pwm::PwmGenerator;
use crate::serial::SERIAL_RECORD_BYTES;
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
    /// The circuit broke the core's protocol: an ADC reply that answers no request, a wake out of time, a port
    /// that is not the core's.
    pub const PROTOCOL: u32 = 4;

    /// The fault of a link failure, the firmware time in seconds.
    pub fn of_link(fault: LinkFault, resolution: TickLength) -> Fault {
        let message = match fault {
            LinkFault::Panicked { message, at } => format!("the firmware panicked at t = {}: {message}", Seconds(resolution.seconds_of(at))),
            LinkFault::Hang { watchdog, at, detached } => format!(
                "the firmware made no HAL call for {} s of real time after t = {} (a loop with no HAL call?); {}",
                watchdog.as_secs_f64(),
                Seconds(resolution.seconds_of(at)),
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
    /// Whether `start` fired.
    pub start: bool,
    /// Whether `wake` fired.
    pub wake: bool,
    /// Whether `adc_ready` fired.
    pub adc_ready: bool,
    /// The level of each pad.
    pub levels: [u8; PIN_COUNT],
    /// The ADC replies: the sequence number each channel answers.
    pub replies: [u32; ADC_CHANNELS],
    /// The ADC codes.
    pub codes: [u32; ADC_CHANNELS],
    /// The converters' bit widths.
    pub bits: ConverterBits,
}

impl RunInputs {
    /// Reads the frame of `run`.
    pub fn read(frame: &ReactionFrameLens<'_>, reads: &RunReads) -> Result<RunInputs, Fault> {
        Ok(RunInputs {
            transient: frame.read::<u8>(reads.transient)? != 0,
            resolution: frame.read::<f64>(reads.resolution)?,
            tick: frame.read::<i64>(reads.tick)?,
            start: frame.read::<u8>(reads.start)? != 0,
            wake: frame.read::<u8>(reads.wake)? != 0,
            adc_ready: frame.read::<u8>(reads.adc_ready)? != 0,
            levels: RunInputs::elements(frame, reads.level, "level", |bytes| bytes.first().copied())?,
            replies: RunInputs::elements(frame, reads.adc_reply, "adc_reply", RunInputs::word)?,
            codes: RunInputs::elements(frame, reads.adc_code, "adc_code", RunInputs::word)?,
            bits: ConverterBits { adc: frame.read::<u8>(reads.adc_bits)?, dac: frame.read::<u8>(reads.dac_bits)? },
        })
    }

    /// The `N` elements of the whole-array read at `position`, each decoded by `decode`.
    fn elements<T: Copy + Default, const N: usize>(
        frame: &ReactionFrameLens<'_>,
        position: ReadPosition,
        port: &str,
        decode: impl Fn(&[u8]) -> Option<T>,
    ) -> Result<[T; N], Fault> {
        let view = frame.array(position)?;
        let mut values = [T::default(); N];
        for (element, value) in values.iter_mut().enumerate() {
            *value = view
                .element(element as u64, aspect::DISCRETE_PIN_VALUE)
                .and_then(&decode)
                .ok_or_else(|| McuFault::protocol(format!("`{port}` has no element {element}: the core has {N}")))?;
        }
        Ok(values)
    }

    /// A little-endian `u32` from the first four bytes.
    fn word(bytes: &[u8]) -> Option<u32> {
        bytes.get(..4).and_then(|word| word.try_into().ok()).map(u32::from_le_bytes)
    }
}

/// One commit the reaction will make: its site, element, bytes and firmware instant.
struct PlannedCommit {
    /// The commit site.
    site: CommitSiteIndex,
    /// The element of an array target; `None` for a single value.
    element: Option<u64>,
    /// The bytes.
    bytes: Vec<u8>,
    /// The firmware instant it is due at.
    at: Tick,
}

/// The commits of one reaction, made in increasing instants.
struct CommitPlan {
    /// The instant of the reaction.
    now: Tick,
    /// The commits, in the order they were planned.
    commits: Vec<PlannedCommit>,
}

impl CommitPlan {
    /// Plans `bytes` on `site` (element `element`) at `at`.
    fn push(&mut self, site: CommitSiteIndex, element: Option<u64>, bytes: Vec<u8>, at: Tick) {
        self.commits.push(PlannedCommit { site, element, bytes, at });
    }

    /// Makes the commits in increasing instants (a stable sort keeps the firmware's order within one instant), then
    /// the wake at `wake`, if any.
    fn commit(mut self, frame: &ReactionFrameLens<'_>, wake: (CommitSiteIndex, Option<Tick>), resolution: TickLength) -> Result<(), Fault> {
        self.commits.sort_by_key(|commit| commit.at);
        for commit in &self.commits {
            let site = frame.commit_site(commit.site);
            let site = match commit.element {
                Some(element) => site.element(element),
                None => site,
            };
            site.commit_bytes_at(0, &commit.bytes, self.after(commit.at, resolution))?;
        }
        if let (site, Some(at)) = wake {
            frame.commit_site(site).fire(self.after(at, resolution))?;
        }
        Ok(())
    }

    /// The delay in seconds from the reaction's instant to `at`.
    fn after(&self, at: Tick, resolution: TickLength) -> f64 {
        resolution.seconds_of(at.since(self.now))
    }
}

/// The ADC requests of a run: the last sequence number sent on each channel and the one waiting for its reply.
struct AdcRequests {
    /// The last sequence number sent on each channel; 0, the initial value of `adc_request`, before any.
    sequence: [u32; ADC_CHANNELS],
    /// The channel whose request waits for its reply.
    in_flight: Option<usize>,
}

impl AdcRequests {
    /// Checks the replies of an `adc_ready`: each channel echoes its last request, and the channel in flight
    /// either that one or the one before. Any other reply answers no request.
    fn check(&self, replies: &[u32; ADC_CHANNELS]) -> Result<(), Fault> {
        for (channel, (reply, sent)) in replies.iter().zip(self.sequence).enumerate() {
            let pending = self.in_flight == Some(channel) && AdcRequests::precedes(*reply, sent);
            if *reply != sent && !pending {
                return Err(McuFault::protocol(format!(
                    "`adc_reply[{channel}]` = {reply} answers no request: the last request of ADC channel {channel} is {sent}"
                )));
            }
        }
        Ok(())
    }

    /// The sequence number after `sequence`. It wraps from `u32::MAX` to 1, skipping 0: 0 is the initial value of
    /// `adc_request`, which `McuAdc` never answers (a request of 0 would wait for ever).
    fn after(sequence: u32) -> u32 {
        sequence.checked_add(1).unwrap_or(1)
    }

    /// Whether `reply` is the reply standing before the request `sent` is answered: the sequence `sent` follows. Before
    /// 1 stand both 0, the initial reply before the first request, and `u32::MAX`, after a wrap.
    fn precedes(reply: u32, sent: u32) -> bool {
        AdcRequests::after(reply) == sent
    }

    /// Plans the next request of `channel` at `now`, due at once.
    fn send(&mut self, channel: usize, now: Tick, site: CommitSiteIndex, plan: &mut CommitPlan) {
        self.sequence[channel] = AdcRequests::after(self.sequence[channel]);
        self.in_flight = Some(channel);
        plan.push(site, Some(channel as u64), self.sequence[channel].to_le_bytes().to_vec(), now);
    }
}

/// One transient of the core: its firmware thread, its time origin, what it waits for, its ADC requests and its
/// PWM waves.
pub struct CoreRun {
    /// The link to the firmware thread.
    link: FirmwareLink,
    /// The costs, the lookahead and the resolution.
    timing: FirmwareTiming,
    /// The tick the transient started at: firmware time 0.
    origin: i64,
    /// What the firmware waits for; `None` before its first resume.
    wait: Option<FirmwareWait>,
    /// The ADC requests.
    adc: AdcRequests,
    /// The PWM wave of each pad.
    pwm: [Option<PwmGenerator>; PIN_COUNT],
}

impl CoreRun {
    /// A run of the firmware behind `link`, started at `origin`, before its first resume.
    pub fn new(link: FirmwareLink, timing: FirmwareTiming, origin: i64) -> CoreRun {
        let adc = AdcRequests { sequence: [0; ADC_CHANNELS], in_flight: None };
        CoreRun { link, timing, origin, wait: None, adc, pwm: Default::default() }
    }

    /// The reaction at one firing: answers the wait if this firing answers it, lets the firmware run, and commits
    /// its effects, the PWM edges and the next wake.
    pub fn react(&mut self, inputs: &RunInputs, frame: &ReactionFrameLens<'_>, sites: &RunSites) -> Result<(), Fault> {
        let now = self.firmware_time(inputs.tick)?;
        if inputs.adc_ready {
            self.adc.check(&inputs.replies)?;
        }
        self.check_wake(inputs, now)?;
        let mut plan = CommitPlan { now, commits: Vec::new() };
        if let Some(resume) = self.answer(inputs, now) {
            let answer = self.link.resume(resume).map_err(|fault| McuFault::of_link(fault, self.timing.resolution))?;
            for effect in answer.effects {
                self.apply(effect, sites, &mut plan);
            }
            self.wait = Some(answer.wait);
        }
        if let Some(FirmwareWait::Analog { channel, at }) = self.wait
            && at == now
            && self.adc.in_flight.is_none()
        {
            self.adc.send(channel, now, sites.adc_request, &mut plan);
        }
        let wake = self.next_wake(now);
        self.pwm_edges(wake.unwrap_or(now), sites, &mut plan);
        plan.commit(frame, (sites.wake, wake), self.timing.resolution)
    }

    /// The firmware time of the instant `tick`.
    fn firmware_time(&self, tick: i64) -> Result<Tick, Fault> {
        u64::try_from(tick - self.origin)
            .map(Tick)
            .map_err(|_| McuFault::protocol(format!("the core runs at tick {tick}, before its start at tick {}", self.origin)))
    }

    /// A wake of an instant the firmware no longer waits for is a fault: the core keeps one wake, and it is never
    /// late.
    fn check_wake(&self, inputs: &RunInputs, now: Tick) -> Result<(), Fault> {
        match self.wait {
            Some(FirmwareWait::Digital { at } | FirmwareWait::Time { at }) if inputs.wake && at < now => {
                Err(McuFault::protocol(format!("the wake of firmware tick {} fired at firmware tick {}", at.0, now.0)))
            }
            _ => Ok(()),
        }
    }

    /// The resume this firing answers the firmware with, if it answers it: the first one at the start, a digital
    /// or time wait at the wake of its instant, an analog wait at the `adc_ready` that echoes its request.
    fn answer(&mut self, inputs: &RunInputs, now: Tick) -> Option<Resume> {
        let adc = match self.wait {
            None => None,
            Some(FirmwareWait::Digital { at } | FirmwareWait::Time { at }) if inputs.wake && at == now => None,
            Some(FirmwareWait::Analog { channel, .. })
                if inputs.adc_ready && self.adc.in_flight == Some(channel) && inputs.replies[channel] == self.adc.sequence[channel] =>
            {
                self.adc.in_flight = None;
                Some(AdcReading { channel, code: inputs.codes[channel] })
            }
            _ => return None,
        };
        let horizon = now.after(self.timing.lookahead);
        Some(Resume { now, levels: inputs.levels, adc, bits: inputs.bits, horizon })
    }

    /// Plans one effect; a write to a pad ends its PWM wave there, and a PWM effect starts a new one.
    fn apply(&mut self, effect: Effect, sites: &RunSites, plan: &mut CommitPlan) {
        match effect {
            Effect::Drive { pin, mode, at } => {
                self.end_pwm(pin, at, sites, plan);
                plan.push(sites.drive, Some(pin as u64), vec![mode], at);
            }
            Effect::Pull { pin, pull, at } => plan.push(sites.pull, Some(pin as u64), vec![pull], at),
            Effect::Pwm { pin, period, duty, at } => {
                self.end_pwm(pin, at, sites, plan);
                self.pwm[pin] = Some(PwmGenerator::new(at, period, duty));
            }
            Effect::Dac { channel, code, at } => plan.push(sites.dac_code, Some(channel as u64), code.to_le_bytes().to_vec(), at),
            Effect::Line { text, at } => plan.push(sites.serial, None, TextLeaf::written(&text, SERIAL_RECORD_BYTES), at),
        }
    }

    /// Ends the PWM wave of `pin` at `at`, planning its edges before `at` that no window gave yet.
    fn end_pwm(&mut self, pin: usize, at: Tick, sites: &RunSites, plan: &mut CommitPlan) {
        if let Some(mut wave) = self.pwm[pin].take() {
            wave.end_at(at);
            for edge in wave.edges_until(at) {
                plan.push(sites.drive, Some(pin as u64), vec![u8::from(edge.high)], edge.at);
            }
        }
    }

    /// The next wake: the instant waited for (none while an ADC request waits for its reply, which `adc_ready`
    /// answers), and at most `now + lookahead` while a PWM wave runs.
    fn next_wake(&self, now: Tick) -> Option<Tick> {
        let waited = match self.wait {
            Some(FirmwareWait::Digital { at } | FirmwareWait::Time { at }) => Some(at),
            Some(FirmwareWait::Analog { at, .. }) if self.adc.in_flight.is_none() => Some(at),
            _ => None,
        };
        if self.pwm.iter().flatten().all(PwmGenerator::is_over) {
            return waited;
        }
        let window = now.after(self.timing.lookahead);
        Some(waited.map_or(window, |at| at.min(window)))
    }

    /// Plans the edges of every PWM wave up to `until`, and drops the waves that are over.
    fn pwm_edges(&mut self, until: Tick, sites: &RunSites, plan: &mut CommitPlan) {
        for (pin, slot) in self.pwm.iter_mut().enumerate() {
            let Some(wave) = slot else { continue };
            for edge in wave.edges_until(until) {
                plan.push(sites.drive, Some(pin as u64), vec![u8::from(edge.high)], edge.at);
            }
            if wave.is_over() {
                *slot = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ADC_CHANNELS, AdcRequests};

    #[test]
    fn the_sequence_wraps_past_zero_and_the_reply_before_it_still_checks() {
        // a run that started near the end of the range: the request after u32::MAX is 1, never 0, which McuAdc ignores
        assert_eq!(AdcRequests::after(u32::MAX - 1), u32::MAX);
        assert_eq!(AdcRequests::after(u32::MAX), 1);
        assert_eq!(AdcRequests::after(0), 1);
        let mut requests = AdcRequests { sequence: [u32::MAX; ADC_CHANNELS], in_flight: None };
        requests.sequence[0] = AdcRequests::after(requests.sequence[0]);
        requests.in_flight = Some(0);
        // in flight, channel 0 still shows the reply to u32::MAX; once answered, it echoes 1
        assert!(requests.check(&[u32::MAX; ADC_CHANNELS]).is_ok(), "the reply before the wrapped request");
        assert!(requests.check(&[1, u32::MAX, u32::MAX, u32::MAX]).is_ok(), "the answer of the wrapped request");
        assert!(requests.check(&[u32::MAX - 1, u32::MAX, u32::MAX, u32::MAX]).is_err(), "a reply two requests old answers none");
        // the first request of a run: the initial reply 0 stands before it
        let first = AdcRequests { sequence: [1, 0, 0, 0], in_flight: Some(0) };
        assert!(first.check(&[0; ADC_CHANNELS]).is_ok());
    }
}

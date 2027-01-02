//! The solver's side of a firmware under test, scripted by hand: the unit tests of the clock and of the drivers resume the
//! firmware with chosen instants and inputs and read its yields.

use crate::clock::FirmwareClock;
use crate::link::{ADC_CHANNELS, Cause, Commit, FirmwareLink, LinkFault, PAD_COUNT, Resume, Yield};
use crate::simulated::Simulated;
use crate::tick::{CallKind, FirmwareTiming, Tick, TickLength, TimingParams};
use piperine_embedded::description::{ChipDescription, CostTable};
use std::rc::Rc;

/// The solver's side of a firmware under test.
pub(crate) struct ScriptedSolver {
    /// The link to the firmware thread.
    link: FirmwareLink,
    /// The lookahead in ticks, for the horizon of each resume.
    lookahead: Tick,
}

impl ScriptedSolver {
    /// The timing of the tests: 1 ns per tick, each call 10 ticks, a pass of the loop 3, `lookahead` 100.
    pub(crate) fn timing() -> FirmwareTiming {
        let resolution = TickLength::new(1e-9).expect("1 ns is a resolution");
        let costs = CostTable { loop_pass: 3, ..CostTable::uniform(10) };
        FirmwareTiming::of(resolution, TimingParams { lookahead: 100e-9, watchdog: 30.0 }, &costs).expect("the test timing runs")
    }

    /// Starts `firmware` on its thread with the generic chip over a clock of `timing`; after it returns, the thread runs
    /// empty passes of the loop. Nothing runs before the first resume.
    pub(crate) fn run<F>(timing: FirmwareTiming, firmware: F) -> ScriptedSolver
    where
        F: FnOnce(&mut Simulated) + Send + 'static,
    {
        let link = FirmwareLink::spawn("top.mcu", timing.watchdog, move |port, first| {
            let clock = FirmwareClock::start(port, timing, first);
            firmware(&mut Simulated::new(Rc::clone(&clock), &ChipDescription::GENERIC));
            loop {
                clock.call(CallKind::LoopPass);
            }
        })
        .expect("the firmware thread starts");
        ScriptedSolver { link, lookahead: timing.lookahead }
    }

    /// The resume at `now` for the instant waited for, with every pad low, no conversion and the horizon `now + lookahead`.
    pub(crate) fn resume_at(&self, now: u64) -> Resume {
        Resume {
            now: Tick(now),
            cause: Cause { wake: true, ..Cause::default() },
            levels: [0; PAD_COUNT],
            edges: [0; PAD_COUNT],
            done: [0; ADC_CHANNELS],
            codes: [0; ADC_CHANNELS],
            horizon: Tick(now).after(self.lookahead),
        }
    }

    /// Resumes the firmware with `resume`.
    pub(crate) fn resume(&mut self, resume: Resume) -> Result<Yield, LinkFault> {
        self.link.resume(resume)
    }

    /// Resumes the firmware at each instant it waits for, from tick 0, until it has made `count` commits; gives them.
    pub(crate) fn commits(&mut self, count: usize) -> Vec<Commit> {
        let mut commits = Vec::new();
        let mut now = 0;
        while commits.len() < count {
            let answer = self.resume(self.resume_at(now)).expect("the firmware yields");
            commits.extend(answer.commits);
            now = answer.wake.at.expect("the firmware waits for an instant").0;
        }
        commits
    }
}

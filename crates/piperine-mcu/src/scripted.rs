//! The solver's side of a firmware under test, scripted by hand: the unit tests of the clock and the handles
//! resume the firmware with chosen instants and inputs and read its yields.

use crate::clock::FirmwareClock;
use crate::mcu::Mcu;
use std::rc::Rc;
use crate::link::{AdcReading, ConverterBits, FirmwareLink, LinkFault, PIN_COUNT, Resume, Yield};
use crate::tick::{FirmwareTiming, Tick, TickLength, TimingParams};

/// The solver's side of a firmware under test: resumes it by hand and reads its yields.
pub(crate) struct ScriptedSolver {
    /// The link to the firmware thread.
    link: FirmwareLink,
    /// The lookahead in ticks, for the horizon of each resume.
    lookahead: Tick,
}

impl ScriptedSolver {
    /// The timing of the tests: 1 ns per tick, `call_cost` 10 ticks, `loop_cost` 3, `lookahead` 100.
    pub(crate) fn timing() -> FirmwareTiming {
        let resolution = TickLength::new(1e-9).expect("1 ns is a resolution");
        let params = TimingParams { call_cost: 10e-9, loop_cost: 3e-9, lookahead: 100e-9, watchdog: 30.0 };
        FirmwareTiming::of(resolution, params).expect("the test timing runs")
    }

    /// Starts `firmware` on its thread over a clock of `timing`; after it returns, the thread runs empty passes
    /// of the loop. Nothing runs before the first resume.
    pub(crate) fn run<F>(timing: FirmwareTiming, firmware: F) -> ScriptedSolver
    where
        F: FnOnce(&Rc<FirmwareClock>) + Send + 'static,
    {
        let link = FirmwareLink::spawn("top.mcu", timing.watchdog, move |port, first| {
            let clock = FirmwareClock::start(port, timing, first);
            firmware(&clock);
            loop {
                clock.end_loop();
            }
        })
        .expect("the firmware thread starts");
        ScriptedSolver { link, lookahead: timing.lookahead }
    }

    /// Starts `firmware` on its thread with an `Mcu` over a clock of the test timing, as `run` does.
    pub(crate) fn run_mcu<F>(firmware: F) -> ScriptedSolver
    where
        F: FnOnce(&mut Mcu) + Send + 'static,
    {
        ScriptedSolver::run(ScriptedSolver::timing(), |clock| firmware(&mut Mcu::new(Rc::clone(clock))))
    }

    /// The resume at `now` with `levels`, an ADC answer, the converters of 12 and 8 bits and the horizon
    /// `now + lookahead`.
    pub(crate) fn resume_at(&self, now: u64, levels: [u8; PIN_COUNT], adc: Option<AdcReading>) -> Resume {
        Resume { now: Tick(now), levels, adc, bits: ConverterBits { adc: 12, dac: 8 }, horizon: Tick(now).after(self.lookahead) }
    }

    /// Resumes the firmware at `now` with every pad low and no ADC answer.
    pub(crate) fn resume(&mut self, now: u64) -> Result<Yield, LinkFault> {
        let resume = self.resume_at(now, [0; PIN_COUNT], None);
        self.link.resume(resume)
    }

    /// Resumes the firmware with `resume`.
    pub(crate) fn resume_with(&mut self, resume: Resume) -> Result<Yield, LinkFault> {
        self.link.resume(resume)
    }
}

//! How long each stage of opening a session took, as a host reads it after the open (`Session::compile_timing`): the
//! design loaded, checked and elaborated, planned, printed as Rust, built (or found in the cache), its library opened,
//! and the circuit bound. The stages are contiguous: their sum is the open.

use std::time::{Duration, Instant};

use piperine_transpile::CompiledReport;

/// One stage of an open, in the order the open runs them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompileStage {
    /// Reading the sources and resolving the design (`ApiProject::design`).
    Load,
    /// Type checking the design and the top.
    Check,
    /// Elaborating the top into the IR.
    Elaborate,
    /// Planning each body that runs.
    Plan,
    /// Printing the IR as Rust.
    Print,
    /// Locating the compiler, keying and looking in the cache, building on a miss.
    Build,
    /// Opening the library and checking its shapes against the plans.
    Library,
    /// Binding the circuit and the rest of the open: probes, params, the initial values.
    Bind,
}

impl CompileStage {
    /// Every stage, in the order the open runs them.
    pub const ALL: [CompileStage; 8] = [
        CompileStage::Load,
        CompileStage::Check,
        CompileStage::Elaborate,
        CompileStage::Plan,
        CompileStage::Print,
        CompileStage::Build,
        CompileStage::Library,
        CompileStage::Bind,
    ];

    /// The stage's name, as the bench prints it.
    pub fn name(self) -> &'static str {
        match self {
            CompileStage::Load => "load",
            CompileStage::Check => "check",
            CompileStage::Elaborate => "elaborate",
            CompileStage::Plan => "plan",
            CompileStage::Print => "print",
            CompileStage::Build => "build",
            CompileStage::Library => "library",
            CompileStage::Bind => "bind",
        }
    }
}

/// The time of each stage of one open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CompileTiming {
    stages: [Duration; 8],
    compiler_ran: bool,
}

impl CompileTiming {
    /// The time of `stage`.
    pub fn stage(&self, stage: CompileStage) -> Duration {
        self.stages[stage as usize]
    }

    /// The sum of the eight stages: the open.
    pub fn total(&self) -> Duration {
        self.stages.iter().sum()
    }

    /// Whether `rustc` built something in this open: false when the cache held the design.
    pub fn compiler_ran(&self) -> bool {
        self.compiler_ran
    }

    /// The timing of an open whose front end took `front` and whose compile was `report`, the whole open having taken
    /// `opened`: the bind stage is what the other seven leave of it.
    pub(crate) fn of(front: &FrontEndTiming, report: &CompiledReport, opened: Duration) -> CompileTiming {
        let mut timing = CompileTiming { stages: [Duration::ZERO; 8], compiler_ran: report.rustc_invocations > 0 };
        timing.stages[CompileStage::Load as usize] = front.load;
        timing.stages[CompileStage::Check as usize] = front.check;
        timing.stages[CompileStage::Elaborate as usize] = front.elaborate;
        timing.stages[CompileStage::Plan as usize] = report.plan;
        timing.stages[CompileStage::Print as usize] = report.transpile;
        timing.stages[CompileStage::Build as usize] = report.build;
        timing.stages[CompileStage::Library as usize] = report.load + report.shape;
        let counted: Duration = timing.stages.iter().sum();
        timing.stages[CompileStage::Bind as usize] = opened.saturating_sub(counted);
        timing
    }
}

/// The three stages the front end of an open stamps itself.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct FrontEndTiming {
    pub(crate) load: Duration,
    pub(crate) check: Duration,
    pub(crate) elaborate: Duration,
}

/// A clock that tells the time since the last time it was asked.
pub(crate) struct StageClock {
    last: Instant,
}

impl StageClock {
    /// A clock started now.
    pub(crate) fn start() -> StageClock {
        StageClock { last: Instant::now() }
    }

    /// The time since the start or the last time it was asked.
    pub(crate) fn since_last(&mut self) -> Duration {
        let now = Instant::now();
        let elapsed = now.duration_since(self.last);
        self.last = now;
        elapsed
    }
}

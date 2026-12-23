//! How long each stage of opening a session took, as a host reads it after the open (`Session::compile_timing`): the
//! design loaded, checked and elaborated, planned, printed as Rust, built (or found in the cache), its library opened,
//! and the circuit bound. The stages are contiguous: their sum is the open.

use std::time::{Duration, Instant};

use piperine_transpile::CompiledReport;

/// One stage of an open, in the order the open runs them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompileStage {
    /// Reading the sources and resolving the design (`Project::design`).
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

    /// This timing with `binding`, the open of one session, added to its bind stage: the design's build and that session.
    pub(crate) fn with_bind(mut self, binding: Duration) -> CompileTiming {
        self.stages[CompileStage::Bind as usize] += binding;
        self
    }

    /// Notes the time of `stage`.
    pub(crate) fn set(&mut self, stage: CompileStage, time: Duration) {
        self.stages[stage as usize] = time;
    }

    /// Notes the stages of the compile `report` holds: plan, print, build and library, and whether the compiler ran.
    pub(crate) fn set_compile(&mut self, report: &CompiledReport) {
        self.set(CompileStage::Plan, report.plan);
        self.set(CompileStage::Print, report.transpile);
        self.set(CompileStage::Build, report.build);
        self.set(CompileStage::Library, report.load + report.shape);
        self.compiler_ran = report.rustc_invocations > 0;
    }

    /// The timing of an open whose front end took `front` and whose compile was `report`, the whole open having taken
    /// `opened`: the bind stage is what the other seven leave of it.
    pub(crate) fn of(front: &FrontEndTiming, report: &CompiledReport, opened: Duration) -> CompileTiming {
        let mut timing = CompileTiming::default();
        timing.set(CompileStage::Load, front.load);
        timing.set(CompileStage::Check, front.check);
        timing.set(CompileStage::Elaborate, front.elaborate);
        timing.set_compile(report);
        let counted = timing.total();
        timing.set(CompileStage::Bind, opened.saturating_sub(counted));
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

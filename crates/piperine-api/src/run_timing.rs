//! How long the phases of a transient run took, as a host reads them after the run (`RunOutcome::timing`): the
//! setup up to the start's step (the bind into a solver, the operating point and the instant at the start), the
//! steps after it, and the teardown after the last step (the table, the drop of the solver, the files). A cost per
//! cycle is the steps' share: the setup and the teardown are paid once per run, whatever its length. Of a transient run in
//! several calls (`Session::run_until`) each phase is the sum over the calls that took a step.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use piperine_solver::protocol::{StepObserver, StepView};

/// The phases of one transient run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RunTiming {
    setup: Duration,
    steps: Duration,
    teardown: Duration,
}

impl RunTiming {
    /// From the run's entry to the start's step observed: the solver built, the operating point and the instant at the
    /// start run.
    pub fn setup(&self) -> Duration {
        self.setup
    }

    /// From the start's step to the last step observed: every step of the run after its start.
    pub fn steps(&self) -> Duration {
        self.steps
    }

    /// From the last step observed to the run's return: the table, the drop of the solver and the files.
    pub fn teardown(&self) -> Duration {
        self.teardown
    }
}

impl RunTiming {
    /// The phases of a run whose last call took `later`, each added to the same phase of the calls before it.
    pub(crate) fn with_call(self, later: RunTiming) -> RunTiming {
        RunTiming { setup: self.setup + later.setup, steps: self.steps + later.steps, teardown: self.teardown + later.teardown }
    }
}

/// When the first and the last step of a run were observed.
#[derive(Debug, Default)]
pub(crate) struct StepStamps {
    first: Option<Instant>,
    last: Option<Instant>,
}

impl StepStamps {
    /// Notes a step observed now.
    fn stamp(&mut self) {
        let now = Instant::now();
        self.first.get_or_insert(now);
        self.last = Some(now);
    }

    /// The phases of a run entered at `entered` and returned at `returned`; `None` when no step was observed.
    pub(crate) fn timing(&self, entered: Instant, returned: Instant) -> Option<RunTiming> {
        let (first, last) = (self.first?, self.last?);
        Some(RunTiming { setup: first.duration_since(entered), steps: last.duration_since(first), teardown: returned.duration_since(last) })
    }
}

/// A step observer that stamps each step it hands on to the run's own observer.
pub(crate) struct StepClock {
    /// The observer every step reaches.
    pub(crate) observer: Box<dyn StepObserver>,
    /// Where the steps are stamped.
    pub(crate) stamps: Rc<RefCell<StepStamps>>,
}

impl StepObserver for StepClock {
    fn step(&mut self, step: &StepView<'_>) {
        self.observer.step(step);
        self.stamps.borrow_mut().stamp();
    }
}

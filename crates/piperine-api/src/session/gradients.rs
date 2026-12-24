//! The gradients of a run: what the solver is asked for as it starts, and what the outcome keeps of them.
//!
//! The seeds are read from the table of the session at that moment, so a param the request, a point of a batch or a `set` gave
//! before the run has its own value in them, and so has a swept param at each point of a `dc` run.

use std::cell::RefCell;
use std::rc::Rc;

use piperine_solver::prelude::{AnalogError, CircuitInstance, DcAnalysisResult, DcSolver, GradientRequest, GradientView};

use super::Session;
use crate::failure::Failure;
use crate::gradients::{GradientColumns, GradientEntries, GradientSeeds, Gradients, SignalNames};

/// The derivatives of one equilibrium of an `op` or a `dc` run.
pub(super) struct PointGradients;

impl PointGradients {
    /// The equilibrium of `dc`, with the derivatives `request` asks for.
    pub(super) fn solve(dc: DcSolver<'_>, request: Option<GradientRequest>) -> Result<(DcAnalysisResult, Option<GradientView>), AnalogError> {
        let mut dc = match request {
            Some(request) => dc.with_gradients(request)?,
            None => dc,
        };
        let result = dc.solve()?;
        Ok((result, dc.gradients().cloned()))
    }

    /// `view`, which an equilibrium solved with a request has.
    pub(super) fn solved(view: Option<GradientView>) -> Result<GradientView, Failure> {
        view.ok_or_else(|| Failure::Backend("an equilibrium solved with `gradients` holds no derivative".into()))
    }
}

impl Session {
    /// The derivatives of the printed signals over `circuit`; `None` for a run with no gradient.
    pub(super) fn gradient_columns(&self, circuit: &CircuitInstance) -> Result<Option<GradientColumns>, Failure> {
        if self.gradients.is_empty() {
            return Ok(None);
        }
        SignalNames::of(self.ir(), &self.probes, &self.gradients).bound(&self.probes, circuit).map(Some)
    }

    /// What the solver is asked for: the params of the run, with how the design moves with each at the values it holds now, and
    /// the reals `columns` reads.
    pub(super) fn gradient_request(&self, columns: &GradientColumns) -> Result<GradientRequest, Failure> {
        let seeds = GradientSeeds { ir: self.ir(), table: &self.params, derive: self.design.compiled(), reads: self.design.gradient_reads() };
        Ok(columns.request(seeds.of(&self.gradients)?, self.design.casts()))
    }

    /// The run about to start gives gradients, and its table has the columns `signal_columns` for them.
    pub(super) fn begin_gradients(&mut self, signal_columns: Vec<String>) {
        self.outcome.gradients = Some(Gradients { entries: Vec::new(), signal_columns });
    }

    /// What collects the derivatives of the records of a run; `None` for one with no gradient.
    pub(super) fn gradient_entries(&self) -> Option<Rc<RefCell<GradientEntries>>> {
        (!self.gradients.is_empty()).then(|| Rc::new(RefCell::new(GradientEntries::new(&self.gradients))))
    }

    /// Takes into the outcome the entries `collected` since the last call, after the ones it has.
    pub(super) fn keep_gradients(&mut self, collected: Option<&Rc<RefCell<GradientEntries>>>) {
        if let (Some(gradients), Some(collected)) = (self.outcome.gradients.as_mut(), collected) {
            gradients.entries.extend(collected.borrow_mut().take());
        }
    }
}

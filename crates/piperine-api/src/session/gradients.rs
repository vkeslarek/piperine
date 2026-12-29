//! The gradients of a run: what the solver is asked for as it starts, and what the outcome keeps of them.
//!
//! The seeds are read from the table of the session at that moment, so a param the request, a point of a batch or a `set` gave
//! before the run has its own value in them, and so has a swept param at each point of a `dc` run.

use piperine_solver::prelude::{AnalogError, CircuitInstance, DcAnalysisResult, DcSolver, GradientRequest, GradientView};

use super::Session;
use crate::failure::Failure;
use crate::gradients::{GradientColumns, GradientSeeds, Gradients, SharedEntries, SignalNames};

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

    /// What the solver is asked for over `circuit`: the params of the run, with how the design moves with each at the values it
    /// holds now, and the reals `columns` reads.
    pub(super) fn gradient_request(&self, columns: &GradientColumns, circuit: &CircuitInstance) -> Result<GradientRequest, Failure> {
        Ok(columns.request(self.moved_design(circuit)?))
    }

    /// How the design over `circuit` moves with each param of the run at the values it holds now, and where its code rounds; nothing
    /// is observed.
    pub(super) fn moved_design(&self, circuit: &CircuitInstance) -> Result<GradientRequest, Failure> {
        let seeds = GradientSeeds { ir: self.ir(), table: &self.params, derive: self.design.compiled(), reads: self.design.gradient_reads(), pins: circuit };
        let (params, casts) = (seeds.of(&self.gradients)?, self.design.casts());
        Ok(GradientRequest { params, observed: Vec::new(), rounded: casts.rounded().to_vec(), described: casts.described().to_vec(), immediate: casts.immediate().to_vec() })
    }

    /// The run about to start gives gradients, and its table has the columns `signal_columns` for them, each by the param of
    /// `signal_params` at its place.
    pub(super) fn begin_gradients(&mut self, signal_columns: Vec<String>, signal_params: Vec<String>) {
        self.outcome.gradients = Some(Gradients { entries: Vec::new(), signal_columns, signal_params });
    }

    /// What collects the derivatives of the records of a run; `None` for one with no gradient.
    pub(super) fn gradient_entries(&self) -> Option<SharedEntries> {
        (!self.gradients.is_empty()).then(|| SharedEntries::new(&self.gradients))
    }

    /// Takes into the outcome the entries `collected` since the last call, after the ones it has.
    pub(super) fn keep_gradients(&mut self, collected: Option<&SharedEntries>) {
        if let (Some(gradients), Some(collected)) = (self.outcome.gradients.as_mut(), collected) {
            gradients.entries.extend(collected.lent().take());
        }
    }
}

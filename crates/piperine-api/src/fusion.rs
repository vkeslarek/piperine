//! Whether a run is fused (design.md §8.5, §8.6): `FusionDecision`, a run's fused unless a named reason turns it
//! off, and `FusionRunReport`, what a session says of its fusion: the decision and the plan's domains and the
//! instances it left out.

use piperine_ir::{EventSource, Ir};
use piperine_plan::{FusionChoice, FusionMode, FusionPlan, FusionReport};
use piperine_digital_solver::landing::TimePointRule;

use crate::backend::Backend;
use crate::request::RequestOptions;

/// A reason a run is not fused: each holds every instance as its own device.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FusionOff {
    /// The host asked for no fusion (`RequestOptions::fusion` is `FusionChoice::Members`).
    Asked,
    /// The host asked for the `Declared` time-point rule, whose reach is a fact of a member's reaction that a unit
    /// does not keep.
    DeclaredTimePoints,
    /// A `settle` event of the design keeps the `Declared` time-point rule in force.
    SettleEvent,
    /// The interpreter runs the design, and it has no units.
    Interpreter,
}

impl FusionOff {
    /// The line the fusion report prints for this reason.
    pub fn text(self) -> &'static str {
        match self {
            FusionOff::Asked => "the host asked for no fusion",
            FusionOff::DeclaredTimePoints => "the host asked for the `Declared` time-point rule",
            FusionOff::SettleEvent => "a `settle` event keeps the `Declared` time-point rule in force",
            FusionOff::Interpreter => "the interpreter runs the design",
        }
    }
}

/// Whether a run is fused, and every reason it is not.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FusionDecision {
    /// The reasons the run is not fused, in the order of `FusionOff`; none for a fused run.
    reasons: Vec<FusionOff>,
}

impl FusionDecision {
    /// The decision of a run of `ir` on `backend` with `options`.
    pub fn of(options: &RequestOptions, backend: Backend, ir: &Ir) -> FusionDecision {
        let settles = ir.instances().any(|instance| instance.body().events().iter().any(|event| matches!(event.source, EventSource::Settle)));
        let holds = [
            (options.fusion == Some(FusionChoice::Members), FusionOff::Asked),
            (options.time_point_rule == Some(TimePointRule::Declared), FusionOff::DeclaredTimePoints),
            (settles, FusionOff::SettleEvent),
            (backend == Backend::Interpreter, FusionOff::Interpreter),
        ];
        FusionDecision { reasons: holds.into_iter().filter(|(held, _)| *held).map(|(_, reason)| reason).collect() }
    }

    /// Whether the run is fused.
    pub fn is_fused(&self) -> bool {
        self.reasons.is_empty()
    }

    /// Every reason the run is not fused.
    pub fn reasons(&self) -> &[FusionOff] {
        &self.reasons
    }

    /// What the netlist is told: `Units` in the mode `options` asks for (`Chosen` when it asks for none) for a fused
    /// run, else `Members`.
    pub fn choice(&self, options: &RequestOptions) -> FusionChoice {
        if self.is_fused() { FusionChoice::Units(options.fusion_mode.unwrap_or_default()) } else { FusionChoice::Members }
    }

    /// The decision as lines: `fused`, or `not fused: <reason>` per reason.
    pub fn text(&self) -> String {
        if self.is_fused() {
            return "fused".to_string();
        }
        self.reasons.iter().map(|reason| format!("not fused: {}", reason.text())).collect::<Vec<_>>().join("\n")
    }
}

/// What a session says of its fusion: the decision, the mode each fused domain runs in, and the report of the design's
/// fusion plan when its backend makes one (the interpreter makes none).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FusionRunReport {
    /// Whether the run is fused, and why not.
    pub decision: FusionDecision,
    /// The mode each domain of the plan runs in, in plan order (design.md §9): its rule's, or the one the host forced
    /// (`RequestOptions::fusion_mode`); empty for a run that is not fused.
    pub modes: Vec<FusionMode>,
    /// The domains of the design's fusion plan and the instances it left out.
    pub plan: Option<FusionReport>,
}

impl FusionRunReport {
    /// The report of a run decided `decision` with `options`, over the design's fusion plan `plan` (`None` on the
    /// interpreter), whose report is `report`.
    pub fn of(decision: FusionDecision, options: &RequestOptions, plan: Option<&FusionPlan>, report: Option<FusionReport>) -> FusionRunReport {
        let modes = match (decision.choice(options), plan) {
            (FusionChoice::Units(request), Some(plan)) => plan.modes(request),
            _ => Vec::new(),
        };
        FusionRunReport { decision, modes, plan: report }
    }

    /// The report as lines of text: the decision, the mode each domain runs in, then the plan's report.
    pub fn text(&self) -> String {
        let mut lines = vec![self.decision.text()];
        if !self.modes.is_empty() {
            lines.push(format!("runs: {}", self.modes.iter().enumerate().map(|(k, mode)| format!("domain {} {}", k + 1, mode.text())).collect::<Vec<_>>().join(", ")));
        }
        if let Some(plan) = self.plan.as_ref().map(FusionReport::text).filter(|text| !text.is_empty()) {
            lines.push(plan);
        }
        lines.join("\n")
    }
}

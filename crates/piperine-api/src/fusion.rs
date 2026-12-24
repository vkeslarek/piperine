//! Whether a run is fused (design.md §8.5, §8.6): `FusionDecision`, a run's fused unless a named reason turns it
//! off, and `FusionRunReport`, what a session says of its fusion: the decision and the plan's domains and the
//! instances it left out.

use piperine_ir::{EventSource, Ir};
use piperine_plan::{FusionChoice, FusionMode, FusionPlan, FusionReport};
use piperine_digital_solver::landing::TimePointRule;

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
    /// The run has gradients: the motion of an event and the derivative of a commit are those of one instance's reaction, which
    /// a unit does not show.
    Gradients,
    /// The host runs the transient in pieces, or forces a carrier: a unit runs several microsteps in one call, and a host
    /// stops between two.
    Interactive,
}

impl FusionOff {
    /// The line the fusion report prints for this reason.
    pub fn text(self) -> &'static str {
        match self {
            FusionOff::Asked => "the host asked for no fusion",
            FusionOff::DeclaredTimePoints => "the host asked for the `Declared` time-point rule",
            FusionOff::SettleEvent => "a `settle` event keeps the `Declared` time-point rule in force",
            FusionOff::Gradients => "the run computes gradients",
            FusionOff::Interactive => "the host stops the run at an instant or forces a carrier",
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
    /// The decision of a run of `ir` with `options`.
    pub fn of(options: &RequestOptions, ir: &Ir) -> FusionDecision {
        let settles = ir.instances().any(|instance| instance.body().events().iter().any(|event| matches!(event.source, EventSource::Settle)));
        let holds = [
            (options.fusion == Some(FusionChoice::Members), FusionOff::Asked),
            (options.time_point_rule == Some(TimePointRule::Declared), FusionOff::DeclaredTimePoints),
            (settles, FusionOff::SettleEvent),
        ];
        FusionDecision { reasons: holds.into_iter().filter(|(held, _)| *held).map(|(_, reason)| reason).collect() }
    }

    /// This decision for a run with gradients, when `is_asked`: never fused, `Gradients` after the reasons of its options.
    pub(crate) fn with_gradients(mut self, is_asked: bool) -> FusionDecision {
        if is_asked {
            self.reasons.push(FusionOff::Gradients);
        }
        self
    }

    /// This decision for a run the host stops at an instant, or whose carriers it forces: never fused, `Interactive` last
    /// among its reasons.
    pub(crate) fn interactive(mut self) -> FusionDecision {
        if !self.reasons.contains(&FusionOff::Interactive) {
            self.reasons.push(FusionOff::Interactive);
        }
        self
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
/// fusion plan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FusionRunReport {
    /// Whether the run is fused, and why not.
    pub decision: FusionDecision,
    /// The mode each domain of the plan runs in, in plan order (design.md §9): its rule's, or the one the host forced
    /// (`RequestOptions::fusion_mode`); empty for a run that is not fused.
    pub modes: Vec<FusionMode>,
    /// The domains of the design's fusion plan and the instances it left out.
    pub plan: FusionReport,
}

impl FusionRunReport {
    /// The report of a run decided `decision` with `options`, over the design's fusion plan `plan`, whose report is
    /// `report`.
    pub fn of(decision: FusionDecision, options: &RequestOptions, plan: &FusionPlan, report: FusionReport) -> FusionRunReport {
        let modes = match decision.choice(options) {
            FusionChoice::Units(request) => plan.modes(request),
            FusionChoice::Members => Vec::new(),
        };
        FusionRunReport { decision, modes, plan: report }
    }

    /// This report for a run the host stops or forces (§23.1): the design's plan is as it was, and no domain of it runs.
    pub(crate) fn interactive(self) -> FusionRunReport {
        FusionRunReport { decision: self.decision.interactive(), modes: Vec::new(), plan: self.plan }
    }

    /// The report as lines of text: the decision, the mode each domain runs in, then the plan's report.
    pub fn text(&self) -> String {
        let mut lines = vec![self.decision.text()];
        if !self.modes.is_empty() {
            lines.push(format!("runs: {}", self.modes.iter().enumerate().map(|(k, mode)| format!("domain {} {}", k + 1, mode.text())).collect::<Vec<_>>().join(", ")));
        }
        let plan = self.plan.text();
        if !plan.is_empty() {
            lines.push(plan);
        }
        lines.join("\n")
    }
}

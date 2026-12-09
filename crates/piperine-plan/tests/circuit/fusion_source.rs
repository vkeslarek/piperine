//! The designs the fusion tests plan: MSL elaborated over the real standard library, each body that runs planned by
//! the backends' rule, and the clock and the flops most designs share.

use piperine_ir::{Body, InstanceId, Ir};
use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_plan::{BodyPlan, FusionCandidates};

/// The clock of every design: a free-running oscillator, its delay an expression of its param.
pub(crate) const CLOCK: &str = "module Osc(out clk: Bit = false) {\n    f: f64 = 100M where f > 0.0;\n}\n\
digital for Osc {\n    on clk.changed() {\n        clk <- !clk after 0.5 / f;\n    }\n}\n\n";

/// A toggle flop: one reaction at each rising edge.
pub(crate) const TOGGLE: &str = "module T(in clk: Bit, out q: Bit = false) {}\ndigital for T {\n    on clk.rise() {\n        q <- !q;\n    }\n}\n\n";

/// A design elaborated from source, with the plan of each body that runs.
pub(crate) struct FusionSource {
    /// The elaborated design.
    pub(crate) ir: Ir,
    /// One plan per body, by body index; `None` for a body with nothing to run.
    pub(crate) plans: Vec<Option<BodyPlan>>,
}

impl FusionSource {
    /// `top` of `source`, elaborated, and each body planned that has an `analog` block, a node with an initial
    /// potential or a digital form (the transpiler's and the interpreter's rule).
    pub(crate) fn of(source: &str, top: &str) -> FusionSource {
        let ir = SourceElaboration::ir(source, top);
        let plans = ir.bodies().map(|body| FusionSource::runs(body).then(|| BodyPlan::build(body).unwrap_or_else(|e| panic!("body {}: {e}", body.name())))).collect();
        FusionSource { ir, plans }
    }

    /// Whether `body` runs: an `analog` block, a node with an initial potential, or a digital form.
    fn runs(body: Body<'_>) -> bool {
        let digital = !(body.carriers().is_empty() && body.drives().is_empty() && body.events().is_empty() && body.reactions().is_empty() && body.streams().is_empty());
        body.analog().is_some() || body.nodes().iter().any(|node| node.initial_value.is_some()) || digital
    }

    /// The instance at `path`.
    pub(crate) fn instance(&self, path: &str) -> InstanceId {
        self.ir.instance_at(path).unwrap_or_else(|| panic!("no instance {path}")).id()
    }

    /// The path of `instance`.
    pub(crate) fn path(&self, instance: InstanceId) -> String {
        self.ir.instance(instance).path().to_string()
    }

    /// The standing of every instance.
    pub(crate) fn candidates(&self) -> FusionCandidates {
        FusionCandidates::of(&self.ir, &self.plans)
    }
}

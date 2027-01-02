//! The designs the fusion tests plan: MSL elaborated over the real standard library, each body that runs planned by
//! the transpiler's rule, and the clock and the flops most designs share.

use piperine_ir::{Body, InstanceId, Ir};
use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_plan::{BodyPlan, DesignNets, DomainGrouping, FusedBoundary, FusedDomain, FusedState, FusionCandidates, FusionInputs, NetUsage};

/// The clock of every design: a free-running oscillator, its delay an expression of its param.
pub(crate) const CLOCK: &str = "module Osc(out clk: Bit = false) {\n    f: f64 = 100M where f > 0.0;\n}\n\
digital for Osc {\n    on clk.changed() {\n        clk <- !clk after 0.5 / f;\n    }\n}\n\n";

/// A toggle flop: one reaction at each rising edge.
pub(crate) const TOGGLE: &str = "module T(in clk: Bit, out q: Bit = false) {}\ndigital for T {\n    on clk.rise() {\n        q <- !q;\n    }\n}\n\n";

/// A 32-bit counter of rising edges.
pub(crate) const SOURCE: &str = "module Src(in clk: Bit, out q: Bit<u32> = 0) {}\ndigital for Src {\n    on clk.rise() {\n        q <- q + 1;\n    }\n}\n\n";

/// A combinational step: one definition.
pub(crate) const MIX: &str = "module Mix(in a: Bit<u32>, out y: Bit<u32>) {\n    y = (a ^ (a >> 3)) + 7;\n}\n\n";

/// The buck's DPWM as the bench runs it: its own source with the constants of the spec written in.
pub(crate) struct DpwmSource;

impl DpwmSource {
    /// The `dpwm` bench design: the oscillator, the DPWM with its `Never` monitor, and a counter.
    pub(crate) fn design() -> String {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/buck/src/dpwm.msl");
        let dpwm = std::fs::read_to_string(path).expect("the buck's dpwm.msl").replace(
            "use crate::spec::{DEAD_COUNTS, N_PERIOD, SAMPLE_COUNT};",
            "const N_PERIOD: u9 = 400;\nconst DEAD_COUNTS: u9 = 4;\nconst SAMPLE_COUNT: u9 = 0;",
        );
        format!(
            "{dpwm}\n{SOURCE}module Top() {{\n    signal clk: Bit;\n    signal run: Bit = true;\n    signal duty: Bit<u12> = 1000;\n    signal oc: Bit = false;\n    signal sink_oc: Bit = false;\n\
             \x20   signal hs: Bit;\n    signal ls: Bit;\n    signal sample: Bit;\n    signal cut: Bit;\n    pub signal n: Bit<u32>;\n\
             \x20   let osc = Osc(clk) {{ f: 100M }};\n    let pwm = Dpwm(clk, run, duty, oc, sink_oc, hs, ls, sample, cut);\n    let src = Src(clk, n);\n}}\n"
        )
    }
}

/// A design elaborated from source, with the plan of each body that runs.
pub(crate) struct FusionSource {
    /// The elaborated design.
    pub(crate) ir: Ir,
    /// One plan per body, by body index; `None` for a body with nothing to run.
    pub(crate) plans: Vec<Option<BodyPlan>>,
    /// What each instance does with the nets.
    pub(crate) usage: NetUsage,
    /// What the design does with each net.
    pub(crate) nets: DesignNets,
}

impl FusionSource {
    /// `top` of `source`, elaborated, and each body planned that has an `analog` block, a node with an initial
    /// potential or a digital form (the transpiler's rule).
    pub(crate) fn of(source: &str, top: &str) -> FusionSource {
        FusionSource::planned(SourceElaboration::ir(source, top))
    }

    /// A design built by hand, each body planned by the same rule.
    pub(crate) fn planned(ir: Ir) -> FusionSource {
        let plans: Vec<Option<BodyPlan>> = ir.bodies().map(|body| FusionSource::runs(body).then(|| BodyPlan::build(body).unwrap_or_else(|e| panic!("body {}: {e}", body.name())))).collect();
        let usage = NetUsage::of(&ir, &plans);
        let nets = DesignNets::of(&ir, &plans, &usage);
        FusionSource { ir, plans, usage, nets }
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

    /// The domains of the design, and the standing of every instance once the grouping holds.
    pub(crate) fn domains(&self) -> (Vec<FusedDomain>, FusionCandidates) {
        let mut candidates = self.candidates();
        let domains = DomainGrouping::of(&self.ir, &self.usage, &mut candidates);
        (domains, candidates)
    }

    /// The paths of each domain's members, domain by domain.
    pub(crate) fn member_paths(&self, domains: &[FusedDomain]) -> Vec<Vec<String>> {
        domains.iter().map(|domain| domain.members.iter().map(|m| self.path(*m)).collect()).collect()
    }

    /// What the steps of the fusion plan read.
    pub(crate) fn inputs(&self) -> FusionInputs<'_> {
        FusionInputs { ir: &self.ir, plans: &self.plans, usage: &self.usage, nets: &self.nets }
    }

    /// The only domain of the design, its edge and its state, the derived slots in member and function order.
    pub(crate) fn only_domain(&self) -> (FusedDomain, FusedBoundary, FusedState) {
        let (domains, _) = self.domains();
        assert_eq!(domains.len(), 1, "one domain: {:?}", self.member_paths(&domains));
        let domain = domains.into_iter().next().unwrap_or_else(|| unreachable!());
        let boundary = FusedBoundary::of(&self.inputs(), &domain);
        let state = FusedState::of(&self.inputs(), &domain, &boundary, &domain.definitions(&self.usage));
        (domain, boundary, state)
    }
}

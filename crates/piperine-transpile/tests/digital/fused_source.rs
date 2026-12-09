//! The designs the fused-unit tests print and compile: the bench cases of the digital bench at their small sizes, each
//! elaborated from its MSL over the real standard library, planned by the transpiler and fused by the fusion plan.

use std::sync::Arc;

use piperine_ir::Ir;
use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_parity::digital_cases::BenchCases;
use piperine_plan::{BodyPlan, FusionPlan};
use piperine_transpile::Transpiler;

/// A design of the fused tests: its transpiler (the design and the plan of each body) and its fusion plan.
pub struct FusedDesign {
    /// The bench case's name.
    pub name: String,
    /// The design, each body planned.
    pub transpiler: Transpiler,
    /// The design's fusion plan.
    pub fusion: FusionPlan,
}

impl FusedDesign {
    /// `top` of `source`, elaborated, planned and fused: its library holds the units of its domains.
    pub fn of(name: &str, source: &str, top: &str) -> FusedDesign {
        let ir = SourceElaboration::ir(source, top);
        let transpiler = Transpiler::new(Arc::new(ir)).unwrap_or_else(|e| panic!("{name}: {e}")).fusing();
        let fusion = transpiler.fusion().cloned().unwrap_or_else(|| FusionPlan::of(transpiler.ir(), transpiler.plans()));
        FusedDesign { name: name.to_string(), transpiler, fusion }
    }

    /// The bench case `name`, planned and fused.
    pub fn bench(name: &str) -> FusedDesign {
        let case = BenchCases::named(name).unwrap_or_else(|| panic!("no bench case {name}"));
        FusedDesign::of(name, &case.source, case.top)
    }

    /// The bench cases at their small sizes, `dpwm` among them: every single design and the 100 of each series.
    pub fn bench_cases() -> Vec<FusedDesign> {
        ["counter64", "fsm", "dpwm", "pipeline100_require", "flops100", "pipeline100", "chain100"].iter().map(|name| FusedDesign::bench(name)).collect()
    }

    /// The design.
    pub fn ir(&self) -> &Ir {
        self.transpiler.ir()
    }

    /// The plan of every body.
    pub fn plans(&self) -> &[Option<BodyPlan>] {
        self.transpiler.plans()
    }
}

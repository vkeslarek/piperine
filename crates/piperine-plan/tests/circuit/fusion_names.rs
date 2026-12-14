//! A placement of a module with a value input keeps an instance with its own path (Appendix C.1.2): the IR holds the
//! instance at its path, with its params and its branch, and the fusion plan keeps the path whatever it fuses, the analog
//! source as a device of its own and a digital step with a value input as a member of the domain it joins.

use piperine_ir::BranchKind;
use piperine_plan::{FusionExclusion, FusionPlan, InstanceStanding};

use crate::fusion_source::{CLOCK, FusionSource, SOURCE};

/// The designs of the names a fused value-input instance keeps.
struct ValueInputNames;

impl ValueInputNames {
    /// `Top`: the library's `VoltageSource` (its waveform template left out) over a resistor, and a counter whose count a step scales by its value input `k`.
    fn design() -> String {
        format!(
            "use std::spice::source::VoltageSource;\n\
             pub module Resistor(p: Electrical, n: Electrical) {{ r: f64 where r > 0.0; }}\nanalog for Resistor {{ i(p, n) +> v(p, n) / r; }}\n\
             {CLOCK}{SOURCE}module Scale(in a: Bit<u32>, out y: Bit<u32>, k: u32) {{\n    y = a * k;\n}}\n\n\
             module Top() {{\n    signal a: Electrical;\n    signal clk: Bit;\n    signal n: Bit<u32>;\n    signal m: Bit<u32>;\n\
             \x20   let v1 = VoltageSource(a, gnd) {{ dc: Some(1.0) }};\n    let r1 = Resistor(a, gnd) {{ r: 1k }};\n\
             \x20   let osc = Osc(clk);\n    let src = Src(clk, n);\n    let scale = Scale(n, m, 3);\n}}\n"
        )
    }
}

#[test]
fn sm11_ac2_keep_path_branch_currents_instance_value_input() {
    let design = FusionSource::of(&ValueInputNames::design(), "Top");
    // the source is an instance at its own path: the library's, its template `W` the default `no_waveform` (SM-20), its params
    // with the waveform template among them (held as the template's number), and its branch, a switch branch since the library
    // writes its potential contribution under an `if` over the analysis (§11 rule 2); re-pinned by T518 from the copy of
    // `main`'s source, whose one unconditional contribution was a potential branch and whose value input was the param `waveform`
    let v1 = design.ir.instance_at("Top.v1").unwrap_or_else(|| panic!("no instance Top.v1"));
    assert_eq!(v1.body().name(), "VoltageSource::<module `no_waveform`>~waveform=0");
    let params: Vec<&str> = v1.body().params().iter().map(|param| param.name.as_str()).collect();
    assert_eq!(params, ["waveform", "dc", "acmag", "acphase"]);
    let branches: Vec<BranchKind> = v1.body().branches().iter().map(|branch| branch.kind).collect();
    assert_eq!(branches, [BranchKind::Switch]);
    // the step with a value input is an instance too, its value input the param it was given
    let scale = design.ir.instance_at("Top.scale").unwrap_or_else(|| panic!("no instance Top.scale"));
    assert_eq!(scale.body().params().iter().map(|param| param.name.as_str()).collect::<Vec<_>>(), ["k"]);
    // whatever the plan fuses, each keeps its path: the source a device of its own, the step a member of its domain
    let plan = FusionPlan::of(&design.ir, &design.plans);
    assert_eq!(plan.standings.standing(v1.id()), &InstanceStanding::Left(FusionExclusion::AnalogPart));
    let members = design.member_paths(&plan.domains.iter().map(|domain| domain.domain.clone()).collect::<Vec<_>>());
    assert_eq!(members, [["Top.src", "Top.scale"]]);
}

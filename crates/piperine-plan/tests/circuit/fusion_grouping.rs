//! The fused domains of a design (design.md §8.1 step 2): instances keyed by the nets they watch, a watched net's
//! writer joined to its watchers, a combinational chain joined to the domain that feeds it, and an instance that would
//! share a commit with an outside writer or close a loop through an unfused definition left out by name.

use piperine_ir::{IrReal, TypeConstant, ValueType};
use piperine_ir_fixtures::digital::Buck;
use piperine_ir_fixtures::mixed_design::TopDesign;
use piperine_plan::{FusedNet, FusionExclusion, InstanceStanding};

use crate::fusion_source::{CLOCK, DpwmSource, FusionSource, MIX, SOURCE, TOGGLE};

#[test]
fn two_clocks_are_two_domains() {
    let source = format!(
        "{CLOCK}{TOGGLE}module Top() {{\n    signal a: Bit;\n    signal b: Bit;\n    signal p: Bit;\n    signal q: Bit;\n    signal r: Bit;\n\
         \x20   let fast = Osc(a);\n    let slow = Osc(b) {{ f: 10M }};\n    let ta = T(a, p);\n    let tb = T(b, q);\n    let tc = T(a, r);\n}}\n"
    );
    let design = FusionSource::of(&source, "Top");
    let (domains, _) = design.domains();
    assert_eq!(design.member_paths(&domains), [vec!["Top.ta", "Top.tc"], vec!["Top.tb"]]);
    let triggers: Vec<Vec<String>> = domains.iter().map(|d| d.triggers.iter().map(|net| net.path(&design.ir)).collect()).collect();
    assert_eq!(triggers, [vec!["Top.a"], vec!["Top.b"]]);
}

#[test]
fn a_register_that_triggers_a_member_joins_its_domain() {
    // `half` toggles at each rising edge of `clk`; `slow` toggles at each rising edge of `half`: a derived clock
    let source = format!(
        "{CLOCK}{TOGGLE}module Top() {{\n    signal clk: Bit;\n    signal half: Bit;\n    signal quarter: Bit;\n\
         \x20   let osc = Osc(clk);\n    let fast = T(clk, half);\n    let slow = T(half, quarter);\n}}\n"
    );
    let design = FusionSource::of(&source, "Top");
    let (domains, _) = design.domains();
    assert_eq!(design.member_paths(&domains), [vec!["Top.fast", "Top.slow"]]);
    assert_eq!(domains[0].triggers.iter().map(|net| net.path(&design.ir)).collect::<Vec<_>>(), ["Top.clk"], "`half` is written inside: no trigger");
}

#[test]
fn a_chain_of_definitions_joins_the_domain_that_feeds_it() {
    let source = format!(
        "{CLOCK}{SOURCE}{MIX}module Top() {{\n    signal clk: Bit;\n    signal c0: Bit<u32>;\n    signal c1: Bit<u32>;\n    signal c2: Bit<u32>;\n    signal c3: Bit<u32>;\n\
         \x20   let osc = Osc(clk);\n    let src = Src(clk, c0);\n    let m1 = Mix(c0, c1);\n    let m2 = Mix(c1, c2);\n    let m3 = Mix(c2, c3);\n}}\n"
    );
    let design = FusionSource::of(&source, "Top");
    let (domains, _) = design.domains();
    assert_eq!(design.member_paths(&domains), [vec!["Top.src", "Top.m1", "Top.m2", "Top.m3"]]);
}

#[test]
fn a_commit_shared_with_an_outside_writer_leaves_its_instance_out() {
    // MSL gives a scalar carrier one writer (E0220), and arrays and resolved nets stay out by step 1, so the shared
    // commit is built by hand: two flip-flops on two clocks commit one `q`, each from outside the other's domain
    let mut top = TopDesign::new();
    let osc = Buck::oscillator(&mut top.builder);
    let dff = Buck::dff(&mut top.builder);
    top.place("fast", osc, vec![TypeConstant::Real(IrReal::new(200e6))], &[("a", ValueType::Bool)]);
    top.place("slow", osc, vec![TypeConstant::Real(IrReal::new(20e6))], &[("b", ValueType::Bool)]);
    top.place("first", dff, vec![], &[("a", ValueType::Bool), ("d", ValueType::Bool), ("q", ValueType::Bool)]);
    top.place("second", dff, vec![], &[("b", ValueType::Bool), ("d", ValueType::Bool), ("q", ValueType::Bool)]);
    top.place("third", dff, vec![], &[("a", ValueType::Bool), ("d", ValueType::Bool), ("p", ValueType::Bool)]);
    let design = FusionSource::planned(top.finish());
    let (domains, candidates) = design.domains();
    for path in ["Top.first", "Top.second"] {
        assert_eq!(candidates.standing(design.instance(path)), &InstanceStanding::Left(FusionExclusion::SharedWriter("Top.q".to_string())), "{path}");
    }
    assert_eq!(design.member_paths(&domains), [vec!["Top.third"]]);
}

#[test]
fn fusing_never_closes_a_loop_through_an_unfused_definition() {
    // `src` -> c0 -> m1 -> c1 -> `wide` (left out: an array) -> c2 -> m2 -> c3, read by `sink`'s reaction: fused whole,
    // the unit would read c2, which `wide` computes from c1, which the unit writes
    let source = format!(
        "{CLOCK}{SOURCE}{MIX}module Wide(in a: Bit<u32>, out y: Bit<u32>) {{\n    signal pad: [Bit; 2] = [false; 2];\n    y = a + 1;\n}}\n\
         module Sink(in clk: Bit, in d: Bit<u32>, out q: Bit<u32> = 0) {{}}\ndigital for Sink {{\n    on clk.rise() {{\n        q <- d;\n    }}\n}}\n\
         module Top() {{\n    signal clk: Bit;\n    signal c0: Bit<u32>;\n    signal c1: Bit<u32>;\n    signal c2: Bit<u32>;\n    signal c3: Bit<u32>;\n    signal s: Bit<u32>;\n\
         \x20   let osc = Osc(clk);\n    let src = Src(clk, c0);\n    let m1 = Mix(c0, c1);\n    let wide = Wide(c1, c2);\n    let m2 = Mix(c2, c3);\n    let sink = Sink(clk, c3, s);\n}}\n"
    );
    let design = FusionSource::of(&source, "Top");
    let (domains, candidates) = design.domains();
    assert_eq!(candidates.standing(design.instance("Top.wide")), &InstanceStanding::Left(FusionExclusion::ArrayCarrier));
    assert_eq!(candidates.standing(design.instance("Top.m2")), &InstanceStanding::Left(FusionExclusion::FalseLoop("Top.c2".to_string())));
    assert_eq!(design.member_paths(&domains), [vec!["Top.src", "Top.m1", "Top.sink"]]);
}

#[test]
fn the_dpwm_and_its_monitor_are_one_domain() {
    let design = FusionSource::of(&DpwmSource::design(), "Top");
    let (domains, candidates) = design.domains();
    assert_eq!(domains.len(), 1, "{:?}", design.member_paths(&domains));
    let bodies: Vec<&str> = domains[0].members.iter().map(|m| design.ir.instance(*m).body().name()).collect();
    assert!(bodies.contains(&"Dpwm") && bodies.contains(&"Never") && bodies.contains(&"Src"), "{bodies:?}");
    assert_eq!(candidates.standing(design.instance("Top.osc")), &InstanceStanding::Left(FusionExclusion::DelayedCommit));
    let clk = design.ir.net_at("Top.clk").expect("the clock net").id();
    assert_eq!(domains[0].triggers, [FusedNet::Design(clk)]);
}

#[test]
fn a_design_with_no_fusable_logic_has_no_domain() {
    let source = format!("{CLOCK}module Top() {{\n    signal clk: Bit;\n    let osc = Osc(clk);\n}}\n");
    let design = FusionSource::of(&source, "Top");
    let (domains, candidates) = design.domains();
    assert!(domains.is_empty());
    assert!(candidates.candidates().is_empty());
    assert_eq!(candidates.left().len(), 1);
}

#[test]
fn a_member_reading_the_previous_of_a_definition_of_its_domain_stays_on_the_engine() {
    // `Late` latches whether `c1`, a definition of the domain, moved since its last change (`c1.prev()`): the unit's
    // `evaluate` writes `c1` and may not read it, so it cannot keep that value; `Late` leaves, named by the form
    let source = format!(
        "{CLOCK}{SOURCE}{MIX}module Late(in clk: Bit, in d: Bit<u32>, out q: Bit = false) {{}}\ndigital for Late {{\n    on clk.rise() {{\n        q <- d.prev() != d;\n    }}\n}}\n\
         module Top() {{\n    signal clk: Bit;\n    signal c0: Bit<u32>;\n    signal c1: Bit<u32>;\n    signal moved: Bit;\n\
         \x20   let osc = Osc(clk);\n    let src = Src(clk, c0);\n    let m1 = Mix(c0, c1);\n    let late = Late(clk, c1, moved);\n}}\n"
    );
    let design = FusionSource::of(&source, "Top");
    let (domains, standings) = design.domains();
    assert_eq!(design.member_paths(&domains), [vec!["Top.src", "Top.m1"]]);
    let late = design.instance("Top.late");
    assert_eq!(standings.standing(late), &InstanceStanding::Left(FusionExclusion::UnprintedForm("the previous value of `Top.c1`, which a definition of its domain writes".to_string())));
}

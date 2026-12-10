//! The mode of a fused domain (design.md §9, spec DP-P6 AC 1): `ModeRule` counts the register slots a member reaction
//! commits at the top level of its block, on every trigger; at or above `ModeRule::THRESHOLD` of the domain's register
//! slots the domain is `Full`, below it `Tracked`, and the report prints the mode, the counts, the share and the
//! threshold.

use piperine_plan::{FusionMode, FusionModeRequest, FusionPlan, ModeRule};

use crate::fusion_source::{CLOCK, FusionSource, TOGGLE};

/// The designs of this module.
struct ModeDesigns;

impl ModeDesigns {
    /// Four toggle flops on one clock: every register is committed on every edge.
    fn flops() -> FusionSource {
        let source = format!(
            "{CLOCK}{TOGGLE}module Top() {{\n    signal clk: Bit;\n    signal q0: Bit;\n    signal q1: Bit;\n    signal q2: Bit;\n    signal q3: Bit;\n\
             \x20   let osc = Osc(clk);\n    let t0 = T(clk, q0);\n    let t1 = T(clk, q1);\n    let t2 = T(clk, q2);\n    let t3 = T(clk, q3);\n}}\n"
        );
        FusionSource::of(&source, "Top")
    }

    /// A sequencer of three steps, one flag each: every commit is under an `if`.
    fn sequencer() -> FusionSource {
        let source = format!(
            "{CLOCK}module Seq(in clk: Bit, out a: Bit = true, out b: Bit = false, out c: Bit = false) {{}}\n\
             digital for Seq {{\n    on clk.rise() {{\n        if a {{\n            a <- false;\n            b <- true;\n        }}\n\
             \x20       if b {{\n            b <- false;\n            c <- true;\n        }}\n        if c {{\n            c <- false;\n            a <- true;\n        }}\n    }}\n}}\n\n\
             module Top() {{\n    signal clk: Bit;\n    signal a: Bit;\n    signal b: Bit;\n    signal c: Bit;\n    let osc = Osc(clk);\n    let seq = Seq(clk, a, b, c);\n}}\n"
        );
        FusionSource::of(&source, "Top")
    }

    /// A counter committed on every edge and a flag committed only when the counter wraps at 3.
    fn counter_and_flag() -> FusionSource {
        let source = format!(
            "{CLOCK}module Wrap(in clk: Bit, out n: Bit<u8> = 0, out w: Bit = false) {{}}\n\
             digital for Wrap {{\n    on clk.rise() {{\n        n <- n + 1;\n        if n == 3 {{\n            w <- !w;\n        }}\n    }}\n}}\n\n\
             module Top() {{\n    signal clk: Bit;\n    signal n: Bit<u8>;\n    signal w: Bit;\n    let osc = Osc(clk);\n    let wrap = Wrap(clk, n, w);\n}}\n"
        );
        FusionSource::of(&source, "Top")
    }

    /// The plan of `design`, which has one domain.
    fn plan(design: &FusionSource) -> FusionPlan {
        let plan = FusionPlan::of(&design.ir, &design.plans);
        assert_eq!(plan.domains.len(), 1, "{}", plan.report(&design.ir).text());
        plan
    }
}

#[test]
fn the_mode_of_a_domain_follows_the_rule_and_is_reported() {
    for design in [ModeDesigns::flops(), ModeDesigns::sequencer(), ModeDesigns::counter_and_flag()] {
        let plan = ModeDesigns::plan(&design);
        let mode = plan.domains[0].mode;
        let expected = if mode.share() >= ModeRule::THRESHOLD { FusionMode::Full } else { FusionMode::Tracked };
        assert_eq!(mode.mode, expected, "the rule: share {} against {}", mode.share(), ModeRule::THRESHOLD);
        assert_eq!(mode.registers, plan.domains[0].state.registers.len());
        let report = plan.report(&design.ir);
        assert_eq!(report.domains[0].mode, mode);
        let line = format!(
            "mode {}: {} of {} registers committed on every trigger, share {:.2} {} threshold {:.2}",
            mode.mode.text(),
            mode.committed,
            mode.registers,
            mode.share(),
            if mode.mode == FusionMode::Full { ">=" } else { "<" },
            ModeRule::THRESHOLD
        );
        assert!(report.text().lines().next().is_some_and(|first| first.starts_with("domain 1: ") && first.ends_with(&line)), "{line} in:\n{}", report.text());
    }
    assert_eq!(FusionModeRequest::default(), FusionModeRequest::Chosen);
    for chosen in [FusionMode::Full, FusionMode::Tracked] {
        assert_eq!(FusionModeRequest::Chosen.mode(chosen), chosen);
        assert_eq!(FusionModeRequest::Full.mode(chosen), FusionMode::Full);
        assert_eq!(FusionModeRequest::Tracked.mode(chosen), FusionMode::Tracked);
    }
}

#[test]
fn a_commit_under_an_if_is_not_unconditional() {
    let design = ModeDesigns::counter_and_flag();
    let mode = ModeDesigns::plan(&design).domains[0].mode;
    assert_eq!((mode.committed, mode.registers), (1, 2), "`n` on every edge; `w` only under its `if`");
    assert!((mode.share() - 0.5).abs() < 1e-12);
}

#[test]
fn a_domain_of_flops_is_full_and_a_sequencer_is_tracked() {
    let flops = ModeDesigns::plan(&ModeDesigns::flops()).domains[0].mode;
    assert_eq!((flops.mode, flops.committed, flops.registers), (FusionMode::Full, 4, 4));
    let sequencer = ModeDesigns::plan(&ModeDesigns::sequencer()).domains[0].mode;
    assert_eq!((sequencer.mode, sequencer.committed, sequencer.registers), (FusionMode::Tracked, 0, 3));
}

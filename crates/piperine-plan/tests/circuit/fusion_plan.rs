//! The fusion plan of a design and its report (design.md §8.1 step 3, §8.4 "Closed", §8.6): a domain behind a clock
//! whose delay is a literal is closed, one behind an expression delay is not and names the input, every instance
//! left out is listed with its reason, an operator runs in the unit of its placer, and the plan of one design is one plan.

use piperine_plan::{FrameUnit, FusionExclusion, FusionPlan};

use crate::fusion_source::{CLOCK, DpwmSource, FusionSource, SOURCE, TOGGLE};

/// A clock whose half period is a literal: it commits at the first microstep of each instant.
const LITERAL_CLOCK: &str = "module Tick(out clk: Bit = false) {}\ndigital for Tick {\n    on clk.changed() {\n        clk <- !clk after 5n;\n    }\n}\n\n";

/// The designs of this module.
struct PlanDesigns;

impl PlanDesigns {
    /// A counter and a toggle on the clock `clock` (`Osc` or `Tick`).
    fn counter_behind(clock: &str) -> FusionSource {
        let source = format!(
            "{CLOCK}{LITERAL_CLOCK}{SOURCE}{TOGGLE}module Top() {{\n    signal clk: Bit;\n    signal n: Bit<u32>;\n    signal q: Bit;\n\
             \x20   let osc = {clock}(clk);\n    let src = Src(clk, n);\n    let t = T(clk, q);\n}}\n"
        );
        FusionSource::of(&source, "Top")
    }

    /// The plan of `design`.
    fn plan(design: &FusionSource) -> FusionPlan {
        FusionPlan::of(&design.ir, &design.plans)
    }
}

#[test]
fn a_domain_behind_a_literal_delay_is_closed() {
    let design = PlanDesigns::counter_behind("Tick");
    let plan = PlanDesigns::plan(&design);
    let report = plan.report(&design.ir);
    assert_eq!(report.domains.len(), 1);
    assert_eq!(report.domains[0].members, ["Top.src", "Top.t"]);
    assert!(plan.domains[0].stability.is_closed(), "the clock commits `after 5n`: {:?}", plan.domains[0].stability);
    assert!(report.domains[0].closed);
    assert!(report.text().contains("domain 1: Top.src, Top.t (closed)"), "{}", report.text());
}

#[test]
fn a_domain_behind_an_expression_delay_is_not_and_names_the_input() {
    let design = PlanDesigns::counter_behind("Osc");
    let plan = PlanDesigns::plan(&design);
    assert_eq!(plan.domains.len(), 1);
    let stability = &plan.domains[0].stability;
    assert!(!stability.is_closed());
    assert_eq!(stability.unstable, ["Top.clk"], "`0.5 / f` is no literal");
    let report = plan.report(&design.ir);
    assert!(!report.domains[0].closed);
    assert!(report.text().contains("(not closed: Top.clk)"), "{}", report.text());
}

#[test]
fn the_report_lists_each_instance_left_out_with_its_reason() {
    let source = format!(
        "{CLOCK}{SOURCE}module Late(in clk: Bit, out q: Bit<u32> = 0) {{}}\ndigital for Late {{\n    on clk.rise() {{\n        q <- q + 1 after 1n;\n    }}\n}}\n\
         module Stop(in clk: Bit) {{}}\ndigital for Stop {{\n    on settle() {{\n        log(Severity::Warning, \"s\");\n    }}\n}}\n\
         module Top() {{\n    signal clk: Bit;\n    signal n: Bit<u32>;\n    signal m: Bit<u32>;\n    let osc = Osc(clk);\n    let src = Src(clk, n);\n    let late = Late(clk, m);\n    let stop = Stop(clk);\n}}\n"
    );
    let design = FusionSource::of(&source, "Top");
    let report = PlanDesigns::plan(&design).report(&design.ir);
    let left: Vec<(&str, &FusionExclusion)> = report.left.iter().map(|(path, exclusion)| (path.as_str(), exclusion)).collect();
    assert_eq!(left, [("Top.osc", &FusionExclusion::DelayedCommit), ("Top.late", &FusionExclusion::DelayedCommit), ("Top.stop", &FusionExclusion::TimerOrSettle)]);
    let text = report.text();
    for (path, exclusion) in &report.left {
        assert!(text.contains(&format!("left out: {path}: {}", exclusion.text())), "{path} in:\n{text}");
    }
    assert_eq!(report.domains.iter().map(|d| d.members.clone()).collect::<Vec<_>>(), [vec!["Top.src".to_string()]]);
}

#[test]
fn two_plans_of_one_design_are_equal() {
    let source = DpwmSource::design();
    let (first, second) = (FusionSource::of(&source, "Top"), FusionSource::of(&source, "Top"));
    let (one, two) = (PlanDesigns::plan(&first), PlanDesigns::plan(&second));
    assert!(!one.domains.is_empty());
    assert_eq!(one, two);
    assert_eq!(one, PlanDesigns::plan(&first), "planned twice from one elaboration");
}

#[test]
fn call03_ac2_not_refuse_change_meaning_placement_because_how() {
    // CALL-03 AC 2: an operator runs in the unit of its placer, and the domains and the instances left out are those of the design
    // that writes the operator's code in the placer
    let source = |y: &str, late: &str| {
        format!(
            "{CLOCK}{SOURCE}module Twice(x: u32) -> u32 {{ x + x }}\n\
             module Add(in a: Bit<u32>, out y: Bit<u32>) {{ {y} }}\n\
             module Late(in a: Bit<u32>, out y: Bit<u32> = 0) {{ {late} }}\n\
             module Top() {{\n    signal clk: Bit;\n    signal n: Bit<u32>;\n    signal m: Bit<u32>;\n    signal l: Bit<u32>;\n\
             \x20   let osc = Osc(clk);\n    let src = Src(clk, n);\n    let add = Add(n, m);\n    let late = Late(n, l);\n}}\n"
        )
    };
    let placed = FusionSource::of(&source("let twice = Twice(a); y = twice;", "let twice = Twice(a); y = twice after 1n;"), "Top");
    let written = FusionSource::of(&source("y = a + a;", "y = a + a after 1n;"), "Top");
    let (merged, flat) = (PlanDesigns::plan(&placed), PlanDesigns::plan(&written));
    let (report, expected) = (merged.report(&placed.ir), flat.report(&written.ir));
    assert_eq!(report.domains.iter().map(|domain| domain.members.clone()).collect::<Vec<_>>(), [vec!["Top.src".to_string(), "Top.add".to_string()]]);
    assert_eq!(report.domains.iter().map(|domain| &domain.members).collect::<Vec<_>>(), expected.domains.iter().map(|domain| &domain.members).collect::<Vec<_>>());
    assert_eq!(report.left, expected.left);
    let unit = |path: &str| merged.frames.at(path).unwrap_or_else(|| panic!("no frame {path}: {:?}", merged.frames)).unit;
    assert_eq!(unit("Top.add.twice"), FrameUnit::Domain(0));
    assert_eq!(unit("Top.late.twice"), FrameUnit::Device(placed.instance("Top.late")), "its placer has a definition with `after`");
    assert_eq!(merged.frames.all().len(), 2);
    assert!(flat.frames.all().is_empty());
}

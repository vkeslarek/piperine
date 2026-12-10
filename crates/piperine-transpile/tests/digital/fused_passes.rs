//! The passes of a closed domain in one call (design.md §8.4): after pass 1, a domain whose boundary inputs all
//! change only at an instant's first microstep runs its order again over what the engine would hold at the next
//! microstep, one group per pass, until no member is triggered, a pass faults or finishes (dropped with its records,
//! to run again at its own microstep), or the passes reach `pass_limit`. A domain that is not closed returns pass 1.

use piperine_abi::device::ReactionOutcome;
use piperine_plan::{FusedDomainPlan, FusedSites};

use crate::fused_source::FusedDesign;
use crate::fused_units::{Scenario, UnitLibrary, UnitRun};

/// The design of these tests: five domains on five clocks.
pub(crate) struct PassSources;

impl PassSources {
    /// A clock whose delay is a literal: its edges land at an instant's first microstep, so its watchers are closed.
    const TICK: &'static str = "module Tick(out clk: Bit = false) {}\ndigital for Tick {\n    on clk.changed() {\n        clk <- !clk after 5n;\n    }\n}\n\n";

    /// A clock whose delay is an expression: a domain it drives is not closed.
    const OSC: &'static str = "module Osc(out clk: Bit = false) {\n    f: f64 = 100M where f > 0.0;\n}\n\
digital for Osc {\n    on clk.changed() {\n        clk <- !clk after 0.5 / f;\n    }\n}\n\n";

    /// The members: a toggle flop, a recorder of rising edges, a divider by an input, a member that ends the run, an
    /// inverter (a definition) and a flop that captures the inverse of a value at a rising edge.
    const MEMBERS: &'static str = "module T(in clk: Bit, out q: Bit = false) {}\ndigital for T {\n    on clk.rise() {\n        q <- !q;\n    }\n}\n\n\
module R(in d: Bit) {}\ndigital for R {\n    on d.rise() {\n        require(\"seen\", true);\n    }\n}\n\n\
module D(in d: Bit, in z: Bit<u32>, out y: Bit<u32> = 0) {}\ndigital for D {\n    on d.rise() {\n        y <- 100 / z;\n    }\n}\n\n\
module F(in d: Bit) {}\ndigital for F {\n    on d.rise() {\n        fatal(\"stop\");\n    }\n}\n\n\
module Inv(in a: Bit, out y: Bit) {\n    y = !a;\n}\n\n\
module Cap(in d: Bit, in v: Bit, out q: Bit = false) {}\ndigital for Cap {\n    on d.rise() {\n        q <- !v;\n    }\n}\n\n";

    /// A ripple counter of four stages (`a`), two flops on one clock (`b`), a flop whose rise is recorded and divides by
    /// zero (`e`), a flop whose rise ends the run (`g`), a ripple of two stages on a clock that is not closed (`h`), and
    /// a flop whose rise captures the inverse of its value, a definition, in a second flop (`p`).
    pub(crate) fn design() -> FusedDesign {
        let top = "module Top() {\n    signal c1: Bit;\n    signal c2: Bit;\n    signal c3: Bit;\n    signal c4: Bit;\n    signal c5: Bit;\n\
            \x20   signal q0: Bit;\n    signal q1: Bit;\n    signal q2: Bit;\n    signal q3: Bit;\n    signal b0: Bit;\n    signal b1: Bit;\n\
            \x20   signal e: Bit;\n    signal z: Bit<u32> = 0;\n    signal y: Bit<u32>;\n    signal g: Bit;\n    signal h0: Bit;\n    signal h1: Bit;\n\
            \x20   let k1 = Tick(c1);\n    let a0 = T(c1, q0);\n    let a1 = T(q0, q1);\n    let a2 = T(q1, q2);\n    let a3 = T(q2, q3);\n\
            \x20   let k2 = Tick(c2);\n    let b0f = T(c2, b0);\n    let b1f = T(c2, b1);\n\
            \x20   let k3 = Tick(c3);\n    let ef = T(c3, e);\n    let er = R(e);\n    let ed = D(e, z, y);\n\
            \x20   let k4 = Tick(c4);\n    let gf = T(c4, g);\n    let gs = F(g);\n\
            \x20   let o5 = Osc(c5);\n    let h0f = T(c5, h0);\n    let h1f = T(h0, h1);\n\
            \x20   signal c6: Bit;\n    signal r0: Bit;\n    signal n0: Bit;\n    signal m: Bit;\n\
            \x20   let k6 = Tick(c6);\n    let p0 = T(c6, r0);\n    let i0 = Inv(r0, n0);\n    let p1 = Cap(r0, n0, m);\n}\n";
        let source = format!("{}{}{}{top}", PassSources::TICK, PassSources::OSC, PassSources::MEMBERS);
        FusedDesign::of("passes", &source, "Top")
    }

    /// The index of the domain whose first member is `path`.
    fn domain(library: &UnitLibrary, path: &str) -> usize {
        library.design.fusion.domains.iter().position(|d| d.domain.members.first().is_some_and(|m| library.ir().instance(*m).path() == path)).unwrap_or_else(|| {
            panic!("no domain from {path}: {}", library.design.fusion.report(library.ir()).text())
        })
    }

    /// The rising edge of the domain's clock, its only boundary input but `z`, at the start values.
    fn rising(library: &UnitLibrary, domain: &FusedDomainPlan) -> Scenario {
        let registers = domain.state.initial_registers();
        let mut inputs = Scenario::quiet_inputs(library, domain, 3);
        for (input, held) in domain.boundary.inputs.iter().zip(inputs.iter_mut()) {
            *held = if input.name == "Top.z" { (0u32.to_le_bytes().to_vec(), 0u32.to_le_bytes().to_vec(), false) } else { (vec![1], vec![0], true) };
        }
        Scenario { before: registers.clone(), after: registers, changed: false, inputs }
    }

    /// The groups of a call's commits: each opens with a commit through statement 0.
    fn groups(made: &[(u32, Vec<u8>)]) -> Vec<Vec<(u32, Vec<u8>)>> {
        let mut groups: Vec<Vec<(u32, Vec<u8>)>> = Vec::new();
        for commit in made {
            if commit.0 == FusedSites::REGISTERS || groups.is_empty() {
                groups.push(Vec::new());
            }
            groups.last_mut().expect("a group").push(commit.clone());
        }
        groups
    }

    /// Runs the reaction of the domain whose first member is `path` on its clock's rising edge with `limit` passes;
    /// returns the domain, the outcome and the groups.
    fn run(library: &UnitLibrary, path: &str, limit: u32) -> (FusedDomainPlan, ReactionOutcome, Vec<Vec<(u32, Vec<u8>)>>) {
        let k = PassSources::domain(library, path);
        let domain = library.domain(k).clone();
        let mut unit = library.unit(k);
        let scenario = PassSources::rising(library, &domain);
        assert!(UnitRun::fires(&unit, &domain, &scenario), "{path}: the edge triggers the domain");
        let (returned, made) = UnitRun::cells(&unit, &domain, &scenario).react_bounded(&mut unit, limit);
        let outcome = returned.unwrap_or_else(|e| panic!("{path}: {e}"));
        (domain, outcome, PassSources::groups(&made))
    }

    /// The paths of the members of `domain`.
    fn members(library: &UnitLibrary, domain: &FusedDomainPlan) -> Vec<String> {
        domain.domain.members.iter().map(|m| library.ir().instance(*m).path().to_string()).collect()
    }

    /// The byte of register `name` in a group's `registers` commit.
    fn bit(domain: &FusedDomainPlan, group: &[(u32, Vec<u8>)], name: &str) -> u8 {
        let slot = domain.state.registers.iter().find(|slot| slot.name == name).unwrap_or_else(|| panic!("no register {name}"));
        group[0].1[slot.offset as usize]
    }
}

#[test]
fn a_ripple_counter_returns_one_group_per_stage() {
    UnitLibrary::with("passes", PassSources::design, |library| {
        let (domain, outcome, groups) = PassSources::run(library, "Top.a0", 64);
        assert_eq!(PassSources::members(library, &domain), ["Top.a0", "Top.a1", "Top.a2", "Top.a3"]);
        assert!(domain.stability.is_closed(), "the ripple's clock is a literal delay");
        assert_eq!(outcome, ReactionOutcome::Continue);
        assert_eq!(groups.len(), 4, "one group per stage: {groups:?}");
        for (g, group) in groups.iter().enumerate() {
            assert_eq!(group.len(), 1, "group {g}: its `registers` commit alone");
            let held: Vec<u8> = ["Top.q0", "Top.q1", "Top.q2", "Top.q3"].iter().map(|q| PassSources::bit(&domain, group, q)).collect();
            let expected: Vec<u8> = (0..4).map(|stage| u8::from(stage <= g)).collect();
            assert_eq!(held, expected, "group {g}: stage {g} toggled, at its own microstep");
        }
    });
}

#[test]
fn a_single_clock_domain_returns_one_group() {
    UnitLibrary::with("passes", PassSources::design, |library| {
        let (domain, _, groups) = PassSources::run(library, "Top.b0f", 64);
        assert!(domain.stability.is_closed());
        assert_eq!(groups.len(), 1, "pass 2 triggers nothing: {groups:?}");
        assert_eq!((PassSources::bit(&domain, &groups[0], "Top.b0"), PassSources::bit(&domain, &groups[0], "Top.b1")), (1, 1));
    });
}

#[test]
fn a_later_pass_that_faults_is_dropped_with_its_records() {
    UnitLibrary::with("passes", PassSources::design, |library| {
        let (domain, outcome, groups) = PassSources::run(library, "Top.ef", 64);
        assert_eq!(PassSources::members(library, &domain), ["Top.ef", "Top.er", "Top.ed"], "the recorder and the divider are fused");
        assert!(domain.stability.is_closed());
        assert_eq!(outcome, ReactionOutcome::Continue, "the fault is the engine's, at its own microstep");
        assert_eq!(groups.len(), 1, "pass 2 (the record and the division by zero) is dropped whole: {groups:?}");
        assert_eq!(groups[0].len(), 1, "no record, no `fault` commit");
        assert_eq!(PassSources::bit(&domain, &groups[0], "Top.e"), 1);
    });
}

#[test]
fn a_later_pass_that_finishes_is_dropped() {
    UnitLibrary::with("passes", PassSources::design, |library| {
        let (domain, outcome, groups) = PassSources::run(library, "Top.gf", 64);
        assert_eq!(PassSources::members(library, &domain), ["Top.gf", "Top.gs"], "the member that ends the run is fused");
        assert!(domain.stability.is_closed());
        assert_eq!(outcome, ReactionOutcome::Continue, "the finish is the engine's, at its own microstep");
        assert_eq!(groups.len(), 1, "pass 2 (the finish) is dropped: {groups:?}");
        assert_eq!(groups[0].len(), 1, "no `sim` record");
    });
}

#[test]
fn the_loop_stops_at_the_pass_limit() {
    UnitLibrary::with("passes", PassSources::design, |library| {
        let (domain, _, groups) = PassSources::run(library, "Top.a0", 2);
        assert_eq!(groups.len(), 2, "two passes: {groups:?}");
        assert_eq!(PassSources::bit(&domain, &groups[1], "Top.q1"), 1);
        assert_eq!(PassSources::bit(&domain, &groups[1], "Top.q2"), 0, "stage 2 is the engine's, at its own microstep");
    });
}

#[test]
fn a_domain_that_is_not_closed_returns_one_group() {
    UnitLibrary::with("passes", PassSources::design, |library| {
        let (domain, _, groups) = PassSources::run(library, "Top.h0f", 64);
        assert!(!domain.stability.is_closed(), "its clock's delay is an expression");
        assert_eq!(groups.len(), 1, "pass 1 alone, though `h0` rose: {groups:?}");
        assert_eq!((PassSources::bit(&domain, &groups[0], "Top.h0"), PassSources::bit(&domain, &groups[0], "Top.h1")), (1, 0));
    });
}

#[test]
fn a_later_pass_reads_the_definitions_of_its_own_microstep() {
    UnitLibrary::with("passes", PassSources::design, |library| {
        let (domain, _, groups) = PassSources::run(library, "Top.p0", 64);
        assert_eq!(PassSources::members(library, &domain), ["Top.p0", "Top.i0", "Top.p1"], "{}", library.design.fusion.report(library.ir()).text());
        assert!(domain.stability.is_closed());
        assert_eq!(groups.len(), 2, "pass 1 raises `r0`; pass 2 captures: {groups:?}");
        assert_eq!((PassSources::bit(&domain, &groups[0], "Top.r0"), PassSources::bit(&domain, &groups[0], "Top.m")), (1, 0));
        assert_eq!(PassSources::bit(&domain, &groups[1], "Top.m"), 1, "pass 2 read `n0 = !r0` as its own microstep holds it (false), not as the call's frame did");
    });
}

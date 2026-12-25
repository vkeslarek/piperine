//! The differential run: the whole corpus, and the designs written for one claim each.

use piperine_parity::fused_run::{Comparison, FusedRun};
use piperine_parity::mixed_design::BuiltDesign;
use piperine_plan::{FusionExclusion, FusionReport};

use crate::cases::{Case, ParallelCorpus, Elaboration, FusionCases};

/// A design of this directory, compiled once, and the runs made of it.
pub struct Scenario {
    built: BuiltDesign,
    case: Case,
}

impl Scenario {
    /// The design `file` of this directory, which runs for `stop` seconds.
    pub fn of(file: &str, stop: f64) -> Scenario {
        let case = FusionCases::written(file, stop);
        let scratch = tempfile::tempdir().expect("scratch");
        match case.elaborate(scratch.path()) {
            Elaboration::Built(built) => Scenario { built: *built, case },
            Elaboration::Refused(reason) => panic!("{file}: {reason}"),
        }
    }

    /// This design with at most `step` seconds between the points of its transient.
    pub fn with_step(mut self, step: f64) -> Scenario {
        self.case.step = step;
        self
    }

    /// The run of the design under both choices.
    pub fn compare(&self) -> Comparison {
        FusedRun::of(&self.built).compare(self.case.stop, self.case.step)
    }

    /// The run of the design under both choices, an instant allowed `bound` microsteps.
    pub fn compare_bounded(&self, bound: usize) -> Comparison {
        FusedRun::of(&self.built).with_microsteps(bound).compare(self.case.stop, self.case.step)
    }

    /// The run of the design under `choice` with a sink that reads everything.
    pub fn run_reading_everything(&self, choice: piperine_plan::FusionChoice) -> piperine_parity::fused_run::Observed {
        FusedRun::of(&self.built).run(choice, piperine_solver::protocol::SinkInterest::Everything, self.case.stop, self.case.step)
    }

    /// What the plan fused and left out.
    pub fn report(&self) -> FusionReport {
        FusedRun::of(&self.built).report()
    }

    /// The comparison, asserted identical.
    pub fn identical(&self) -> Comparison {
        let comparison = self.compare();
        assert_eq!(comparison.difference(), None, "{}", self.case.name);
        comparison
    }
}

/// What a run of the whole corpus found.
struct CorpusRun {
    differences: Vec<String>,
    refused: Vec<String>,
    designs: usize,
    fused_designs: usize,
}

impl CorpusRun {
    /// Runs every design of the target under both choices, the designs on the threads of [`ParallelCorpus`].
    fn of(cases: &[Case]) -> CorpusRun {
        let scratch = tempfile::tempdir().expect("scratch");
        let outcomes = ParallelCorpus::each(cases, |case| match case.elaborate(scratch.path()) {
            Elaboration::Refused(reason) => Err(reason),
            Elaboration::Built(built) => Ok(FusedRun::of(&built).compare(case.stop, case.step)),
        });
        let mut run = CorpusRun { differences: Vec::new(), refused: Vec::new(), designs: cases.len(), fused_designs: 0 };
        for (case, outcome) in cases.iter().zip(outcomes) {
            match outcome {
                Err(reason) => run.refused.push(format!("{}: {reason}", case.name)),
                Ok(comparison) => run.compared(case, comparison),
            }
        }
        run
    }

    /// Takes the comparison of one design.
    fn compared(&mut self, case: &Case, comparison: Comparison) {
        eprintln!("{}: {} domain(s), {} observations, {} records, error {:?}", case.name, comparison.domains, comparison.fused.observations.len(), comparison.fused.records.len(), comparison.fused.error);
        self.fused_designs += usize::from(comparison.domains > 0);
        if let Some(difference) = comparison.difference() {
            self.differences.push(format!("{}: {difference}", case.name));
        }
    }
}

#[test]
fn every_design_runs_the_same_fused_and_unfused() {
    let cases = FusionCases::all();
    let run = CorpusRun::of(&cases);
    eprintln!("{} designs, {} with a fused domain, {} refused", run.designs, run.fused_designs, run.refused.len());
    // two designs of the corpus are written to be refused by the front end (a `where` that is false, two sites of one
    // stream that disagree): there is nothing to run, fused or not
    let refused: Vec<&str> = run.refused.iter().map(|line| line.split(':').next().expect("a name")).collect();
    assert_eq!(refused, ["aggregates/params_where/Bench", "aggregates/records_conflict/Bench"], "{:?}", run.refused);
    assert!(run.differences.is_empty(), "fused and unfused runs differ:\n{}", run.differences.join("\n"));
}

#[test]
fn a_derived_clock_runs_the_same_fused_and_unfused() {
    for file in ["derived_clock", "ripple_counter", "changed_chain"] {
        let scenario = Scenario::of(file, 2e-7);
        let comparison = scenario.identical();
        assert!(comparison.domains >= 1, "{file}: {}", scenario.report().text());
        assert!(comparison.fused.observations.len() > 40, "{file}: the run observed something");
    }
    // the divider and the counter it clocks are one domain, which holds the derived clock's two microsteps
    let report = Scenario::of("derived_clock", 2e-7).report();
    assert_eq!(report.domains[0].members, ["Top.divide", "Top.count"]);
    // the count of `half` rising edges: 20 edges of the clock, 10 of its half
    let counted = Scenario::of("derived_clock", 2e-7).identical().fused.changes("Top.n");
    assert_eq!(counted.last().map(|(_, bytes)| bytes.clone()), Some(vec![10]));
}

#[test]
fn a_closed_domain_runs_its_passes_in_one_call_and_lands_each_at_its_microstep() {
    let closed = Scenario::of("closed_domain", 2e-7);
    let report = closed.report();
    let domain = report.domains.iter().find(|domain| domain.members.contains(&"Top.second".to_string())).expect("the domain of the sampler");
    assert!(domain.closed, "a literal delay keeps every input stable: {}", report.text());
    assert_eq!(domain.members, ["Top.source", "Top.first", "Top.second"]);
    let comparison = closed.identical();
    // three passes at each rising edge: the count and its two copies land at three microsteps of one instant
    let q = comparison.fused.changes("Top.q");
    let z = comparison.fused.changes("Top.z");
    assert!(q.len() > 10 && z.len() > 10, "q changed {} times, z {}", q.len(), z.len());
    assert_eq!(q.last().map(|c| c.0), z.last().map(|c| c.0), "the sample lands in the instant of the count");
}

#[test]
fn a_domain_with_an_unstable_input_runs_later_passes_through_the_engine() {
    let open = Scenario::of("open_domain", 2e-7);
    let report = open.report();
    let domain = report.domains.iter().find(|domain| domain.members.contains(&"Top.second".to_string())).expect("the domain of the sampler");
    assert!(!domain.closed, "an oscillator whose delay is an expression is not stable: {}", report.text());
    assert_eq!(domain.unstable, ["Top.clk"]);
    open.identical();
}

#[test]
fn a_fused_domain_at_the_bound_fails_as_the_event_engine() {
    let scenario = Scenario::of("reaches_the_bound", 2e-7);
    let comparison = scenario.identical();
    let error = comparison.fused.error.as_deref().expect("the ring never goes quiet");
    assert!(error.contains("E0501") && error.contains("the bound is 1000 microsteps"), "{error}");
    // a smaller bound is the unit's own pass limit, and the error is the same text with the bound named
    let bounded = scenario.compare_bounded(8);
    assert_eq!(bounded.difference(), None);
    let error = bounded.fused.error.as_deref().expect("the ring never goes quiet");
    assert!(error.contains("E0501") && error.contains("the bound is 8 microsteps"), "{error}");
}

#[test]
fn a_fault_or_a_finish_in_a_later_pass_comes_at_its_microstep() {
    let first = Scenario::of("fault_first_pass", 2e-7).identical();
    assert!(first.fused.error.as_deref().is_some_and(|e| e.contains("fault 0 in `Top.overrun`")), "{:?}", first.fused.error);
    let later = Scenario::of("fault_later_pass", 2e-7).identical();
    assert!(later.fused.error.as_deref().is_some_and(|e| e.contains("fault 0 in `Top.reader`") && e.contains("tick 25000000")), "{:?}", later.fused.error);
    // the finish of the third count comes after the change that made it, in the instant of the third rising edge
    let finish = Scenario::of("finish_later_pass", 2e-7).identical();
    assert_eq!(finish.fused.error, None);
    let sim = finish.fused.stream("sim");
    assert_eq!(sim.len(), 1, "one `sim` record ends the run");
    assert!(sim[0].holds("finish"));
    assert!((sim[0].time.expect("a time") - 25e-9).abs() < 1e-12, "{}", sim[0].time.expect("a time"));
    let counts = finish.fused.changes("Top.q");
    assert_eq!(counts.last().map(|c| c.1.clone()), Some(vec![3]));
}

#[test]
fn a_fused_record_keeps_its_stream_site_instant_and_order_once() {
    for (file, stream, expected, instance) in [("monitor_in_reaction", "tick", 20, "Top.counter"), ("previous_value", "previous", 20, "Top.sample")] {
        let comparison = Scenario::of(file, 2e-7).identical();
        let records: Vec<&_> = comparison.fused.stream(stream);
        assert_eq!(records.len(), expected, "{file}: one record per rising edge, none twice");
        let instants: Vec<f64> = records.iter().map(|record| record.time.expect("a time")).collect();
        assert!(instants.windows(2).all(|pair| pair[0] < pair[1]), "{file}: in order of time: {instants:?}");
        assert!(records.iter().all(|record| record.instance == instance), "{file}: the instance of the member");
    }
    // the `Never` monitor shares the clock and the domain with the counter
    let report = Scenario::of("monitor_in_reaction", 2e-7).report();
    assert!(report.domains[0].members.contains(&"Top.never".to_string()), "{}", report.text());
}

#[test]
fn a_design_with_no_fusable_logic_runs_on_the_event_engine_and_says_so() {
    let scenario = Scenario::of("no_fusable_logic", 2e-7);
    let report = scenario.report();
    assert!(report.domains.is_empty());
    assert_eq!(report.left, [("Top.osc".to_string(), FusionExclusion::DelayedCommit)]);
    assert!(report.text().contains("left out: Top.osc: a definition with `after`"), "{}", report.text());
    let comparison = scenario.identical();
    assert_eq!(comparison.domains, 0);
}

#[test]
fn the_records_of_two_reactions_of_one_instant_come_in_the_order_they_were_made() {
    let comparison = Scenario::of("record_order", 2e-8).identical();
    let messages: Vec<String> = comparison.fused.stream("log").iter().map(|record| format!("{:?}", record.fields[1].1)).collect();
    assert_eq!(messages.len(), 6, "{messages:?}");
    assert_eq!(&messages[..3], ["Text(\"a\")", "Text(\"b\")", "Text(\"c\")"], "a, b, c at the first edge");
}

#[test]
fn a_commit_to_a_field_of_a_carrier_lands_at_the_field() {
    // `u.b <- u.b + 3` commits the second field of the register: the unit lands it at the field's byte of the slot
    let comparison = Scenario::of("field_commit", 2e-7).identical();
    assert!(comparison.fused.changes("Top.u").len() > 2, "the pair moves at every edge");
}

#[test]
fn the_commits_of_one_reaction_apply_in_order_across_the_boundary_of_a_unit() {
    let scenario = Scenario::of("commits_of_one_reaction", 3e-8);
    let report = scenario.report();
    let fused: Vec<&str> = report.domains.iter().flat_map(|domain| &domain.members).map(String::as_str).collect();
    for member in ["Top.m0", "Top.m1", "Top.m2", "Top.m3", "Top.m4", "Top.m5", "Top.m6", "Top.m7.inner", "Top.m8", "Top.m9"] {
        assert!(fused.contains(&member), "{member} is fused:\n{}", report.text());
    }
    let comparison = scenario.identical();
    for observed in [&comparison.fused, &comparison.unfused] {
        assert_eq!(observed.error, None);
        let checks: Vec<String> = observed.stream("checks").iter().map(|record| format!("{record:?}")).collect();
        assert_eq!(checks.len(), 13, "every check of the design ran");
        assert!(checks.iter().all(|check| !check.contains("false")), "{}", checks.join("\n"));
        // the port of a whole commit followed by one of an element: both hold
        assert_eq!(observed.changes("Top.whole").last().map(|(_, bytes)| bytes.clone()), Some(vec![1, 9]));
    }
}

#[test]
fn the_previous_value_of_a_register_committed_twice_is_the_value_before_the_microstep() {
    // two commits of one reaction settle to one write: `prev()` never reads the value between them, and a pass that
    // puts the value back leaves the previous value alone
    let comparison = Scenario::of("previous_of_two_commits", 2e-7).identical();
    let before: Vec<u8> = comparison.fused.changes("Top.before").iter().map(|(_, bytes)| bytes[0]).collect();
    assert_eq!(before[..3], [0, 1, 5], "the previous values seen: the initial 0, then 1 and 5, never the 9 between two commits");
}

#[test]
fn a_delay_that_rounds_to_no_tick_lands_inside_the_instant_fused_as_unfused() {
    // `after 0.1f` at a tick of 1 fs is the next microstep: the domain's third pass reads the net as it is then, so
    // the unit runs one pass a call and the engine brings each later pass at its own microstep
    let scenario = Scenario::of("delay_below_a_tick", 2e-7);
    assert!(scenario.report().text().contains("(closed)"), "the plan, which does not know the tick, holds the domain closed:\n{}", scenario.report().text());
    let comparison = scenario.identical();
    let seen: Vec<u8> = comparison.fused.changes("Top.seen").iter().map(|(_, bytes)| bytes[0]).collect();
    assert_eq!(seen[..4], [0, 1, 2, 3], "the reader sees the value of the same edge: {seen:?}");
}

#[test]
fn a_net_only_a_member_reaction_reads_closes_no_loop_through_an_unfused_definition() {
    // `acc` defines `y` from its register and its reaction reads `d`, which `inc` (left out) defines from `y`: the
    // unit's function reads what its definitions read, so the engine finds no cycle and the register is fused
    let scenario = Scenario::of("loop_through_a_reaction_read", 2e-7);
    let report = scenario.report();
    assert!(report.domains.iter().any(|domain| domain.members == ["Top.acc"]), "the register is fused:\n{}", report.text());
    let comparison = scenario.identical();
    assert_eq!(comparison.fused.error, None);
    let q: Vec<u8> = comparison.fused.changes("Top.q").iter().map(|(_, bytes)| bytes[0]).collect();
    assert_eq!(q[..4], [0, 2, 4, 6], "q takes y + k = q + 2 at each rising edge: {q:?}");
}

#[test]
fn two_faults_of_one_microstep_report_the_first_instance_in_instance_order() {
    // `b` (left out) stands between the members `a` and `c`; `b` and `c` fault at the third edge, and the unit runs
    // `c` where `a` stands: the fault reported is still `b`'s
    let comparison = Scenario::of("two_faults_in_one_microstep", 2e-7).identical();
    assert!(comparison.fused.error.as_deref().is_some_and(|error| error.contains("fault 0 in `Top.b`")), "{:?}", comparison.fused.error);
}

#[test]
fn an_event_on_a_net_a_definition_of_its_own_domain_drives_sits_in_the_domain() {
    // `count` reacts to each change of `d`, which its own definition drives from its register: the head is served by
    // the `changed` byte of the unit's `derived`, at the microstep after the register's
    let scenario = Scenario::of("event_on_a_defined_net", 2e-7);
    let report = scenario.report();
    assert!(report.domains.iter().any(|domain| domain.members == ["Top.count", "Top.follow"]), "{}", report.text());
    let comparison = scenario.identical();
    let halves: Vec<String> = comparison.fused.stream("half").iter().skip(1).take(3).map(|record| format!("{:?}", record.fields)).collect();
    assert_eq!(halves, ["[(\"d\", Integer(1)), (\"q\", Integer(2))]", "[(\"d\", Integer(2)), (\"q\", Integer(4))]", "[(\"d\", Integer(3)), (\"q\", Integer(6))]"]);
}

#[test]
fn the_records_of_a_microstep_keep_the_instance_order_around_an_instance_left_out() {
    let comparison = Scenario::of("records_around_an_instance_left_out", 2e-8).identical();
    let instances: Vec<&str> = comparison.fused.stream("seen").iter().map(|record| record.instance.as_str()).collect();
    assert_eq!(instances[..3], ["Top.a", "Top.b", "Top.c"], "{instances:?}");
}

#[test]
fn a_fault_in_a_definition_of_a_member_names_the_member() {
    // `lookup` is fused with the counter and its definition indexes past its table at the fourth edge: the unit's
    // function names the member, and the fault is the one the member's own function gives
    let scenario = Scenario::of("fault_in_a_definition", 2e-7);
    let report = scenario.report();
    assert!(report.domains.iter().any(|domain| domain.members == ["Top.counter", "Top.lookup"]), "{}", report.text());
    let comparison = scenario.identical();
    assert!(comparison.fused.error.as_deref().is_some_and(|error| error.contains("fault 0 in `Top.lookup`")), "{:?}", comparison.fused.error);
}

#[test]
fn two_faults_of_one_evaluation_report_the_function_the_per_instance_order_runs_first() {
    // `a` and `c` (left out) and `b` (fused with the counter) read past their tables on the same change of `n`; the unit
    // stands at the counter's place, before `a`, and runs `b`'s definition first: the fault reported is still `a`'s
    let scenario = Scenario::of("two_faults_in_one_evaluation", 2e-7);
    let report = scenario.report();
    assert!(report.domains.iter().any(|domain| domain.members == ["Top.counter", "Top.b"]), "{}", report.text());
    let comparison = scenario.identical();
    assert!(comparison.fused.error.as_deref().is_some_and(|error| error.contains("fault 0 in `Top.a`")), "{:?}", comparison.fused.error);
}

#[test]
fn a_function_left_out_that_faults_on_an_earlier_definition_of_a_unit_is_reported_first() {
    // `a` (fused) copies the count into `m`; `f` (left out) reads `m` past its table, and `b` (fused) reads the count past
    // its table, on the same change. Unfused `a`, then `f`, then `b` run: the fault reported is `f`'s, though the unit's
    // call fails at `b` and lands nothing
    let scenario = Scenario::of("fault_fed_by_an_earlier_definition", 2e-7);
    let report = scenario.report();
    assert!(report.domains.iter().any(|domain| domain.members == ["Top.counter", "Top.a", "Top.b"]), "{}", report.text());
    let comparison = scenario.identical();
    assert!(comparison.fused.error.as_deref().is_some_and(|error| error.contains("fault 0 in `Top.f`")), "{:?}", comparison.fused.error);
}

#[test]
fn two_definitions_of_a_unit_that_fault_are_reported_in_the_per_instance_order() {
    // `p` and `q` (fused) both read the count past their tables; `p` also reads `w`, which `f` (left out) drives. The
    // unit runs `p` first; unfused `q` runs before `f`, and `p` after it: the fault reported is `q`'s
    let scenario = Scenario::of("two_definitions_ordered_by_an_outside_function", 2e-7);
    let report = scenario.report();
    assert!(report.domains.iter().any(|domain| domain.members == ["Top.counter", "Top.p", "Top.q"]), "{}", report.text());
    let comparison = scenario.identical();
    assert!(comparison.fused.error.as_deref().is_some_and(|error| error.contains("fault 0 in `Top.q`")), "{:?}", comparison.fused.error);
}

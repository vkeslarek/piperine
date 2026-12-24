//! Which instances a fused domain may hold (design.md §8.1 step 1): each instance whose
//! body holds a form of the first cut's table stays on the event engine with that reason; a reaction that emits a
//! record is fused.

use piperine_plan::{FusionExclusion, InstanceStanding};

use crate::fusion_source::{CLOCK, FusionSource, TOGGLE};

/// One design per exclusion MSL can write, with the instance it leaves out.
struct ExclusionDesigns;

impl ExclusionDesigns {
    /// `(design, instance, exclusion)` for each exclusion of step 1 a source can hold. `ReadsHorizon` has no MSL
    /// form (spec R7: no MSL code reads `HORIZON`) and `Foreign` names a device the IR does not hold.
    fn all() -> Vec<(String, &'static str, FusionExclusion)> {
        vec![
            (Self::analog_part(), "Top.probe", FusionExclusion::AnalogPart),
            (Self::delayed_commit(), "Top.osc", FusionExclusion::DelayedCommit),
            (Self::resolved_net(), "Top.echo", FusionExclusion::ResolvedNet),
            (Self::timer(), "Top.tick", FusionExclusion::TimerOrSettle),
            (Self::settle(), "Top.closer", FusionExclusion::TimerOrSettle),
            (Self::array_carrier(), "Top.cells", FusionExclusion::ArrayCarrier),
            (Self::session_parameter(), "Top.gain", FusionExclusion::SessionParameter),
        ]
    }

    /// A reaction that reads the potential of an electrical node.
    fn analog_part() -> String {
        format!(
            "{CLOCK}module Probe(p: Electrical, in clk: Bit, out q: Bit = false) {{}}\n\
             digital for Probe {{\n    on clk.rise() {{\n        q <- v(p) > 0.5;\n    }}\n}}\n\
             module Top() {{\n    signal a: Electrical;\n    signal clk: Bit;\n    signal q: Bit;\n    let osc = Osc(clk);\n    let probe = Probe(a, clk, q);\n}}\n"
        )
    }

    /// The oscillator alone with a flop: its commit has an `after`.
    fn delayed_commit() -> String {
        format!("{CLOCK}{TOGGLE}module Top() {{\n    signal clk: Bit;\n    signal q: Bit;\n    let osc = Osc(clk);\n    let t = T(clk, q);\n}}\n")
    }

    /// A reader of a net of a resolved nature.
    fn resolved_net() -> String {
        "nature Total; impl Discrete<f64> for Total {}\nimpl Resolve<f64> for Total {\n    fn resolve<const N: usize>(d: [f64; N]) -> f64 {\n        d.iter().sum()\n    }\n}\n\
         module Source(w: Total) {\n    level: f64 = 1.0;\n    w = level;\n}\n\
         module Echo(w: Total) { signal seen: Bit<f64> = 0.0; }\ndigital for Echo {\n    on w.changed() { seen <- w.others() + 10.0; }\n}\n\
         module Top() {\n    signal n: Total;\n    let source = Source(n);\n    let echo = Echo(n);\n}\n"
            .to_string()
    }

    /// A reaction on `at(t)`.
    fn timer() -> String {
        "module Tick(out q: Bit = false) {}\ndigital for Tick {\n    on at(1n) {\n        q <- true;\n    }\n}\n\
         module Top() {\n    signal q: Bit;\n    let tick = Tick(q);\n}\n"
            .to_string()
    }

    /// A reaction on `settle`.
    fn settle() -> String {
        format!(
            "{CLOCK}module Closer(in clk: Bit, out q: Bit = false) {{}}\ndigital for Closer {{\n    on settle() {{\n        q <- clk;\n    }}\n}}\n\
             module Top() {{\n    signal clk: Bit;\n    signal q: Bit;\n    let osc = Osc(clk);\n    let closer = Closer(clk, q);\n}}\n"
        )
    }

    /// A reaction that commits an element of an array of carriers.
    fn array_carrier() -> String {
        format!(
            "{CLOCK}module Cells(in clk: Bit) {{\n    signal x: [Bit; 4] = [false; 4];\n}}\ndigital for Cells {{\n    on clk.rise() {{\n        x[0] <- !x[0];\n    }}\n}}\n\
             module Top() {{\n    signal clk: Bit;\n    let osc = Osc(clk);\n    let cells = Cells(clk);\n}}\n"
        )
    }

    /// A reaction that reads a session parameter.
    fn session_parameter() -> String {
        format!(
            "{CLOCK}module Gain(in clk: Bit, out q: Bit = false) {{}}\ndigital for Gain {{\n    on clk.rise() {{\n        q <- simparam(\"g\").is_some();\n    }}\n}}\n\
             module Top() {{\n    signal clk: Bit;\n    signal q: Bit;\n    let osc = Osc(clk);\n    let gain = Gain(clk, q);\n}}\n"
        )
    }
}

#[test]
fn every_exclusion_leaves_its_instance_out_with_its_reason() {
    for (source, path, exclusion) in ExclusionDesigns::all() {
        let design = FusionSource::of(&source, "Top");
        let candidates = design.candidates();
        let instance = design.instance(path);
        assert_eq!(candidates.standing(instance), &InstanceStanding::Left(exclusion.clone()), "{path}");
        assert!(!candidates.candidates().contains(&instance), "{path} is no candidate");
        let reasons: Vec<(String, String)> = candidates.left().into_iter().map(|(id, why)| (design.path(id), why.text())).collect();
        assert!(reasons.contains(&(path.to_string(), exclusion.text())), "{path}: the report's reason, in {reasons:?}");
    }
    // the texts the report prints, one per variant, none alike
    let texts: Vec<String> = [
        FusionExclusion::AnalogPart,
        FusionExclusion::DelayedCommit,
        FusionExclusion::ReadsHorizon,
        FusionExclusion::ResolvedNet,
        FusionExclusion::Foreign,
        FusionExclusion::TimerOrSettle,
        FusionExclusion::ArrayCarrier,
        FusionExclusion::SessionParameter,
        FusionExclusion::SharedWriter("Top.q".to_string()),
        FusionExclusion::FalseLoop("Top.y".to_string()),
        FusionExclusion::JoinsTwoDomains,
        FusionExclusion::UnprintedForm("a loop".to_string()),
        FusionExclusion::ObservedLet,
    ]
    .iter()
    .map(FusionExclusion::text)
    .collect();
    assert_eq!(texts[2], "reads `HORIZON`");
    assert_eq!(texts[4], "a foreign device");
    assert_eq!(texts[8], "`Top.q` is also written outside its domain");
    assert_eq!(texts[9], "fusing it closes a loop through `Top.y`");
    let mut distinct = texts.clone();
    distinct.sort();
    distinct.dedup();
    assert_eq!(distinct.len(), texts.len(), "each reason has its own text: {texts:?}");
}

#[test]
fn a_reaction_that_emits_is_fused() {
    let source = format!(
        "{CLOCK}module Bad(in clk: Bit, out bad: Bit = false) {{\n    signal n: Bit<u8> = 0;\n}}\n\
         digital for Bad {{\n    on clk.rise() {{\n        let s = n;\n        n <- s + 1;\n        if s == 2 {{ bad <- true; }}\n    }}\n}}\n\
         module Talk(in clk: Bit) {{}}\ndigital for Talk {{\n    on clk.rise() {{\n        log(Severity::Warning, \"x\");\n    }}\n}}\n\
         module Top() {{\n    signal clk: Bit;\n    signal bad: Bit;\n    let osc = Osc(clk);\n    let drive = Bad(clk, bad);\n    let never = Never(clk, bad);\n    let talk = Talk(clk);\n}}\n"
    );
    let design = FusionSource::of(&source, "Top");
    let candidates = design.candidates();
    for path in ["Top.never", "Top.talk", "Top.drive"] {
        let body = design.ir.instance(design.instance(path)).body();
        assert!(!body.streams().is_empty() || path == "Top.drive", "{path} emits a record");
        assert_eq!(candidates.standing(design.instance(path)), &InstanceStanding::Candidate, "{path}");
    }
    let fused: Vec<String> = candidates.candidates().into_iter().map(|id| design.path(id)).collect();
    assert_eq!(fused, ["Top.drive", "Top.never", "Top.talk"]);
}

#[test]
fn a_commit_after_zero_is_fused_and_a_definition_after_zero_is_not() {
    // `after 0` is the next microstep, the plain commit's (part III §12.1.4); a delayed definition is a pin, an event
    // and a reaction of its own, which the fused printer does not print (spec DP-P5 AC 5, amended 2026-12-09)
    let source = format!(
        "{CLOCK}module Next(in clk: Bit, out q: Bit = false) {{}}\ndigital for Next {{\n    on clk.rise() {{\n        q <- !q after 0.0;\n    }}\n}}\n\
         module Late(in clk: Bit, out q: Bit = false) {{}}\ndigital for Late {{\n    on clk.rise() {{\n        q <- !q after 1n;\n    }}\n}}\n\
         module Echo(in a: Bit, out y: Bit = false) {{\n    y = a after 0.0;\n}}\n\
         module Top() {{\n    signal clk: Bit;\n    signal p: Bit;\n    signal q: Bit;\n    signal y: Bit;\n    let osc = Osc(clk);\n    let next = Next(clk, p);\n    let late = Late(clk, q);\n    let echo = Echo(p, y);\n}}\n"
    );
    let design = FusionSource::of(&source, "Top");
    let candidates = design.candidates();
    assert_eq!(candidates.standing(design.instance("Top.next")), &InstanceStanding::Candidate);
    assert_eq!(candidates.standing(design.instance("Top.late")), &InstanceStanding::Left(FusionExclusion::DelayedCommit));
    assert_eq!(candidates.standing(design.instance("Top.echo")), &InstanceStanding::Left(FusionExclusion::DelayedCommit));
}

#[test]
fn the_oscillator_is_left_out_for_its_delay() {
    let design = FusionSource::of(&ExclusionDesigns::delayed_commit(), "Top");
    let candidates = design.candidates();
    assert_eq!(candidates.standing(design.instance("Top.osc")), &InstanceStanding::Left(FusionExclusion::DelayedCommit));
    assert_eq!(candidates.left().into_iter().map(|(id, why)| (design.path(id), why.text())).collect::<Vec<_>>(), [("Top.osc".to_string(), "a definition with `after`, or a commit with a nonzero `after`".to_string())]);
    assert_eq!(candidates.standing(design.instance("Top.t")), &InstanceStanding::Candidate);
    // the top declares the carriers its children meet on and runs nothing of its own
    assert_eq!(candidates.standing(design.instance("Top")), &InstanceStanding::Inert);
}

/// The scan the candidates made of an array net before the set of array nets: whether a carrier of `instance` is bound
/// to a net that an array carrier of the net's declarer holds.
struct ArrayNetScan;

impl ArrayNetScan {
    /// Whether `instance` binds a carrier to an array net, by the scan of each net's declarer.
    fn binds(instance: piperine_ir::InstanceHandle<'_>) -> bool {
        (0..instance.body().carriers().len()).filter_map(|c| instance.net(c)).any(|net| {
            let declarer = net.declared_by();
            declarer.body().carriers().iter().enumerate().any(|(c, carrier)| carrier.count.is_some() && declarer.net(c).is_some_and(|held| held.id() == net.id()))
        })
    }

    /// Flops on two elements of an array signal of the top, one on a plain signal, and the array design of the
    /// exclusion table.
    fn designs() -> Vec<String> {
        let elements = format!(
            "{CLOCK}{TOGGLE}module Top() {{\n    signal clk: Bit;\n    signal xs: [Bit; 4] = [false; 4];\n    signal q: Bit;\n    let osc = Osc(clk);\n    let first = T(clk, xs[0]);\n    let second = T(clk, xs[2]);\n    let plain = T(clk, q);\n}}\n"
        );
        vec![elements, ExclusionDesigns::array_carrier()]
    }
}

#[test]
fn an_array_net_is_excluded_as_the_scan_excludes_it() {
    for source in ArrayNetScan::designs() {
        let design = FusionSource::of(&source, "Top");
        let candidates = design.candidates();
        for instance in design.ir.instances() {
            let standing = candidates.standing(instance.id());
            if matches!(standing, InstanceStanding::Candidate | InstanceStanding::Left(FusionExclusion::ArrayCarrier)) {
                assert_eq!(standing == &InstanceStanding::Left(FusionExclusion::ArrayCarrier), ArrayNetScan::binds(instance), "{}", instance.path());
            }
        }
    }
    let design = FusionSource::of(&ArrayNetScan::designs()[0], "Top");
    let candidates = design.candidates();
    for path in ["Top.first", "Top.second"] {
        assert_eq!(candidates.standing(design.instance(path)), &InstanceStanding::Left(FusionExclusion::ArrayCarrier), "{path} is on an element of `xs`");
    }
    assert_eq!(candidates.standing(design.instance("Top.plain")), &InstanceStanding::Candidate);
}

#[test]
fn a_let_the_host_reads_is_no_analog_part() {
    // the body has a function more, which a unit does not hold: it is left out by that name, and as no analog part
    let source = format!(
        "{CLOCK}module Twice(in clk: Bit, out q: Bit<u8> = 0) {{\n    let double = q * 2;\n}}\ndigital for Twice {{\n    on clk.rise() {{\n        q <- q + 1;\n    }}\n}}\n\
         module Top() {{\n    signal clk: Bit;\n    signal q: Bit<u8>;\n    let osc = Osc(clk);\n    let twice = Twice(clk, q);\n}}\n"
    );
    let unread = FusionSource::of(&source, "Top");
    let instance = unread.instance("Top.twice");
    assert_eq!(unread.candidates().standing(instance), &InstanceStanding::Candidate);
    let read = FusionSource::planned(unread.ir.with_observed(&[(unread.ir.instance(instance).body().id(), 0)]));
    assert_eq!(read.candidates().standing(instance), &InstanceStanding::Left(FusionExclusion::ObservedLet));
}

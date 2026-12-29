//! Which of two commits to one signal in one microstep is the value (§12.1.2, ABI §9.2): the one of the later reaction in
//! source, whatever its statement's position in its reaction; in one reaction the later statement, and of one statement the
//! later run. Each design runs fused and with every instance as its own device, against values worked out by hand.
#![cfg(unix)]

use std::fs;

use piperine_api::{Advanced, Project, RequestOverrides, Session};
use piperine_parity::compile_cache::CompileCache;
use piperine_plan::FusionChoice;
use piperine_solver::prelude::{AnalysisContext, TransientAnalysisOptions};

/// A design whose top `Top` holds a clock `c` on `clk`, which rises first at 5 ns, and the parts a test gives.
struct CommitOrderDesign {
    /// The design's text.
    text: String,
}

impl CommitOrderDesign {
    /// The clock, then `parts`: the modules of the test and its `Top`.
    fn of(parts: &str) -> CommitOrderDesign {
        CommitOrderDesign { text: format!("module Clk(out clk: Bit = false) {{ }}\ndigital for Clk {{ on clk.changed() {{ clk <- !clk after 5n; }} }}\n{parts}") }
    }

    /// The first byte of each of `nets` after 12 ns of a transient (one rising edge), run with `fusion`; `fused` says whether
    /// the run must have been fused.
    fn run(&self, fusion: Option<FusionChoice>, fused: bool, nets: &[&str]) -> Vec<u8> {
        let directory = tempfile::tempdir().expect("a directory");
        let file = directory.path().join("commit_order.msl");
        fs::write(&file, &self.text).expect("the design is written");
        let project = Project::file(&file).unwrap_or_else(|failure| panic!("{failure}"));
        let overrides = RequestOverrides { analysis: Some("op".into()), top: Some("Top".into()), ..RequestOverrides::default() };
        let mut spec = project.request(None, &overrides).unwrap_or_else(|failure| panic!("{failure}"));
        spec.options.fusion = fusion;
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|failure| panic!("{failure}"));
        let report = &session.outcome().fusion;
        assert_eq!(report.decision.is_fused(), fused, "{}", report.text());
        let circuit = Advanced::circuit(&mut session).expect("a circuit");
        let mut analysis = circuit.transient(TransientAnalysisOptions::new(12e-9, 1e-9), AnalysisContext::default()).expect("a transient");
        let result = analysis.solve().unwrap_or_else(|error| panic!("{error}"));
        let last = result.get(result.len() - 1).expect("the last point");
        nets.iter().map(|net| last.digital_named(net).unwrap_or_else(|| panic!("the net `{net}` in the result"))[0]).collect()
    }

    /// Checks `nets` against `expected`, fused and unfused.
    fn holds(&self, nets: &[&str], expected: &[u8]) {
        assert_eq!(self.run(None, true, nets), expected, "fused");
        assert_eq!(self.run(Some(FusionChoice::Members), false, nets), expected, "every instance its own device");
    }
}

#[test]
fn the_later_reaction_wins_over_a_later_statement_of_an_earlier_one() {
    // the first reaction commits `y` through its statement 1, the second through its statement 0
    let design = CommitOrderDesign::of(
        "module M(in clk: Bit, out x: Bit<u8> = 0, out y: Bit<u8> = 0) { }
digital for M {
    on clk.rise() { x <- 1; y <- 1; }
    on clk.rise() { y <- 2; }
}
module Top() { signal clk: Bit; signal x: Bit<u8>; signal y: Bit<u8>; let c = Clk(clk); let m = M(clk, x, y); }
",
    );
    design.holds(&["Top.x", "Top.y"], &[1, 2]);
}

#[test]
fn the_later_reaction_wins_in_each_instance_and_for_a_signal_another_member_reads() {
    // `a` holds 1 + 10 and `b` 2 + 10; `s`, which the first reaction sets to 7, is 20 for the reader `r`
    let design = CommitOrderDesign::of(
        "module M(in clk: Bit, out x: Bit<u8> = 0, out y: Bit<u8> = 0) { k: u8 = 1; }
digital for M {
    on clk.rise() { x <- k; y <- k; }
    on clk.rise() { y <- k + 10; }
}
module N(in clk: Bit, out t: Bit<u8> = 0, out s: Bit<u8> = 0) { }
digital for N {
    on clk.rise() { t <- 5; s <- 7; }
    on clk.rise() { s <- 20; }
}
module Reader(in s: Bit<u8>, out z: Bit<u8> = 0) { }
digital for Reader { on s.changed() { z <- s + 1; } }
module Top() {
    signal clk: Bit;
    signal xa: Bit<u8>;
    signal ya: Bit<u8>;
    signal xb: Bit<u8>;
    signal yb: Bit<u8>;
    signal t: Bit<u8>;
    signal s: Bit<u8>;
    signal z: Bit<u8>;
    let c = Clk(clk);
    let a = M { k: 1 }(clk, xa, ya);
    let b = M { k: 2 }(clk, xb, yb);
    let n = N(clk, t, s);
    let r = Reader(s, z);
}
",
    );
    design.holds(&["Top.xa", "Top.ya", "Top.xb", "Top.yb", "Top.t", "Top.s", "Top.z"], &[1, 11, 2, 12, 5, 20, 21]);
}

#[test]
fn a_function_both_reactions_call_does_not_move_their_order() {
    // step(4) = 5, then step(6) = 7
    let design = CommitOrderDesign::of(
        "fn step(v: u8) -> u8 { v + 1 }
module M(in clk: Bit, out x: Bit<u8> = 0, out y: Bit<u8> = 0) { }
digital for M {
    on clk.rise() { x <- step(1); y <- step(4); }
    on clk.rise() { y <- step(6); }
}
module Top() { signal clk: Bit; signal x: Bit<u8>; signal y: Bit<u8>; let c = Clk(clk); let m = M(clk, x, y); }
",
    );
    design.holds(&["Top.x", "Top.y"], &[2, 7]);
}

#[test]
fn the_later_reaction_wins_an_element_of_an_array() {
    // both commit `held[1]`; `held[0]` keeps the 6 only the first writes
    let design = CommitOrderDesign::of(
        "module M(in clk: Bit, out y: Bit<u8>, out z: Bit<u8>) {
    signal held: [Bit<u8>; 2] = [0; 2];
    y = held[1];
    z = held[0];
}
digital for M {
    on clk.rise() { held[0] <- 6; held[1] <- 3; }
    on clk.rise() { held[1] <- 4; }
}
module Mark(in clk: Bit, out n: Bit<u8> = 0) { }
digital for Mark { on clk.rise() { n <- n + 1; } }
module Double(in n: Bit<u8>, out d: Bit<u8>) { d = n * 2; }
module Top() {
    signal clk: Bit;
    signal y: Bit<u8>;
    signal z: Bit<u8>;
    signal n: Bit<u8>;
    signal d: Bit<u8>;
    let c = Clk(clk);
    let m = M(clk, y, z);
    let k = Mark(clk, n);
    let e = Double(n, d);
}
",
    );
    design.holds(&["Top.y", "Top.z", "Top.n", "Top.d"], &[4, 6, 1, 2]);
}

#[test]
fn a_statement_later_in_source_wins_over_a_later_run_of_an_earlier_one() {
    // the loop runs `x <- 2` first and `x <- 1` last; the statement of the 2 is the later one in source (§12.1.2). `w` has one
    // statement, run twice: the last run, 11, is its value
    let design = CommitOrderDesign::of(
        "module M(in clk: Bit, out x: Bit<u8> = 0, out w: Bit<u8> = 0) { }
digital for M {
    on clk.rise() {
        for i in 0..2 {
            if i == 1 { x <- 1; w <- 11; }
            if i == 0 { x <- 2; }
        }
    }
}
module Top() { signal clk: Bit; signal x: Bit<u8>; signal w: Bit<u8>; let c = Clk(clk); let m = M(clk, x, w); }
",
    );
    design.holds(&["Top.x", "Top.w"], &[2, 11]);
}

#[test]
fn the_later_reaction_on_settle_wins() {
    // the commits of a settle phase land together at the next time point (§15 S1); a `settle` event keeps the run unfused
    let design = CommitOrderDesign::of(
        "module M(out x: Bit<u8> = 0, out y: Bit<u8> = 0) { }
digital for M {
    on settle() { x <- 1; y <- 1; }
    on settle() { y <- 2; }
}
module Top() { signal clk: Bit; signal x: Bit<u8>; signal y: Bit<u8>; let c = Clk(clk); let m = M(x, y); }
",
    );
    assert_eq!(design.run(None, false, &["Top.x", "Top.y"]), [1, 2]);
}

#[test]
fn the_next_solve_reads_the_settle_commit_that_wins() {
    // the loop commits `level` as 2, then as 1; the statement of the 2 is the later one, so `level` is 2 and gives 2 V. The
    // later reaction commits `shared` as 2, which gives 20 V. The solve at 10 ns reads both: `seen` holds the 22 V it found
    let design = CommitOrderDesign::of(
        "module Follow(a: Electrical, out seen: Bit<u8> = 0) {
    signal level: Bit<u8> = 0;
    signal shared: Bit<u8> = 0;
    signal other: Bit<u8> = 0;
}
analog for Follow { v(a) +> if level == 2 { 2.0 } else { 0.0 } + if shared == 2 { 20.0 } else { 0.0 }; }
digital for Follow {
    on settle() {
        for k in 0u8..2 { if k == 1 { level <- 1; } else { level <- 2; } }
        other <- 5;
        shared <- 1;
    }
    on settle() { shared <- 2; }
    on at(10n) { seen <- if (v(a) - 22.0).abs() < 1e-9 { 22 } else { 1 }; }
}
module Top() { signal clk: Bit; signal a: Electrical; signal seen: Bit<u8>; let c = Clk(clk); let f = Follow(a, seen); }
",
    );
    assert_eq!(design.run(None, false, &["Top.seen"]), [22]);
}

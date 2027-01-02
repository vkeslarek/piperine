//! Probe functions in `piperine_language::elaboration` (§14.1): a function whose body is one call of
//! `potential` or `flow` over its own parameters is a probe, so a call of it elaborates to the probe of the branch its
//! arguments name, on every nature its bound admits. Sources are written over the embedded standard library.

use piperine_language_fixtures::elaboration::SourceElaboration;

/// The natures and the user's probe function the tests read through.
const NATURES: &str = "nature Wire;\nimpl Potential<Voltage> for Wire { const UNITS: str = \"V\"; const ABSTOL: f64 = 1u; }\n";

/// A design over `NATURES` whose three readers drive a `VSignal` output with what `read` writes of an `Electrical`, a
/// `VSignal` and a `Wire` node; `items` holds the declarations `read` names.
struct ProbeReaders;

impl ProbeReaders {
    /// The design, its probes written as `read` with the node in the place of `{}`.
    fn design(items: &str, read: &str) -> String {
        let probe = |node: &str| read.replace("{}", node);
        format!(
            "{NATURES}{items}\n\
             module FromElectrical(a: Electrical, o: VSignal) {{ }}\nanalog for FromElectrical {{ potential(o) +> {}; }}\n\
             module FromSignal(a: VSignal, o: VSignal) {{ }}\nanalog for FromSignal {{ potential(o) +> {}; }}\n\
             module FromWire(a: Wire, o: VSignal) {{ }}\nanalog for FromWire {{ potential(o) +> {}; }}\n\
             module DriveSignal(o: VSignal) {{ }}\nanalog for DriveSignal {{ potential(o) +> 1.0; }}\n\
             module DriveWire(o: Wire) {{ }}\nanalog for DriveWire {{ potential(o) +> 1.0; }}\n\
             module Top() {{ signal e: Electrical; signal s: VSignal; signal w: Wire; signal x: VSignal; signal y: VSignal; signal z: VSignal;\n\
             let r1 = FromElectrical(e, x); let r2 = FromSignal(s, y); let r3 = FromWire(w, z); let d1 = DriveSignal(s); let d2 = DriveWire(w); }}\n",
            probe("a"),
            probe("a"),
            probe("a"),
        )
    }
}

#[test]
fn name15_ac4_user_fn_volts_reads_electrical_vsignal_user() {
    let volts = "fn volts<N: Potential<Voltage>>(a: N) -> f64 { potential(a) }";
    let through_function = SourceElaboration::ir(&ProbeReaders::design(volts, "2.0 * volts({})"), "Top");
    let direct = SourceElaboration::ir(&ProbeReaders::design(volts, "2.0 * potential({})"), "Top");
    assert_eq!(through_function.to_string(), direct.to_string(), "one definition reads Electrical, VSignal and the user's Wire as a probe");
    let through_std = SourceElaboration::ir(&ProbeReaders::design(volts, "2.0 * v({})"), "Top");
    assert_eq!(through_std.to_string(), direct.to_string(), "std's `v` is the same probe");
}

/// A design whose `Reader` drives its output with `read`, over the probe functions `items`.
struct BranchReader;

impl BranchReader {
    /// The source: a `Reader` with the nodes `p`, `q` and the output `o`, placed by `Top`.
    fn source(items: &str, read: &str) -> String {
        format!(
            "{items}\nmodule Reader(p: Electrical, q: Electrical, o: VSignal) {{ }}\nanalog for Reader {{ potential(o) +> {read}; }}\n\
             module Top() {{ signal p: Electrical; signal q: Electrical; signal o: VSignal; let r = Reader(p, q, o); }}\n"
        )
    }

    /// The codes the source is refused with: those of resolution when it reports any, else those elaborating `Top` reports,
    /// empty when it elaborates.
    fn codes(items: &str, read: &str) -> Vec<String> {
        let source = Self::source(items, read);
        let resolved = SourceElaboration::codes(SourceElaboration::design(&source).diagnostics());
        if !resolved.is_empty() {
            return resolved;
        }
        SourceElaboration::run(&source, "Top").err().map(|found| SourceElaboration::codes(&found)).unwrap_or_default()
    }

    /// The IR's text of the source.
    fn ir(items: &str, read: &str) -> String {
        SourceElaboration::ir(&Self::source(items, read), "Top").to_string()
    }

    /// The structure of the IR of the source without its `type` lines: the probe of a function that chooses stands at its own place in the
    /// text, and a function with an `Option<Electrical>` parameter reaches the arena
    /// entry of that instance of the `std` enum which a probe written out does not; the bodies are what is compared.
    fn bodies(items: &str, read: &str) -> String {
        let printed = SourceElaboration::ir(&Self::source(items, read), "Top").print_structural();
        printed.lines().filter(|line| !line.starts_with("type ")).collect::<Vec<_>>().join("\n")
    }
}

/// Two probe functions over the branch of two nodes, the second node required in one and optional in the other.
const TWO: &str = "fn two(a: Electrical, b: Electrical) -> f64 { v(a, b) }\nfn upto(a: Electrical, b: Option<Electrical>) -> f64 { v(a, b) }\nfn one(a: Electrical) -> f64 { v(a) }";

#[test]
fn a_probe_function_call_binds_its_arguments_as_every_call_does() {
    // positional: the nodes in the order written are the parameters', the branch (p, q)
    assert_eq!(BranchReader::ir(TWO, "two(p, q)"), BranchReader::ir(TWO, "v(p, q)"));
    assert_ne!(BranchReader::ir(TWO, "two(p, q)"), BranchReader::ir(TWO, "v(q, p)"), "the branch has a sign");
    // a named argument binds the optional parameter it names: the branch (p, q), whatever the order of the parameters
    assert_eq!(BranchReader::bodies(TWO, "upto(p, b: q)"), BranchReader::bodies(TWO, "v(p, q)"));
    // a required parameter is positional only, as at every call (§3.2.8): naming them in another order is `E0140`
    assert_eq!(BranchReader::codes(TWO, "two(b: q, a: p)"), ["E0140", "E0140"]);
    // more arguments than the function's parameters is `E0141`, the arity of every call
    assert_eq!(BranchReader::codes(TWO, "one(p, q)"), ["E0141"]);
}

/// Functions that may be left without their second node (§3.2.8), each reading it another way.
const OPTIONAL: &str = "fn matched(a: Electrical, b: Electrical?) -> f64 { match b { Some(n) => v(a, n), None => v(a) } }\n\
    fn tested(a: Electrical, b: Electrical?) -> f64 { if let Some(n) = b { v(a, n) } else { v(a) } }\n\
    fn passed(a: Electrical, b: Electrical?) -> f64 { let c = b; matched(a, c) }\n\
    fn generic<N: Potential<Voltage>>(a: N, b: N?) -> f64 { v(a, b) }\n\
    fn paired(a: Electrical, b: Electrical?) -> f64 { match (b, 1) { (Some(n), _) => v(a, n), (None, _) => v(a) } }\n\
    fn unread(a: Electrical, b: Electrical?) -> f64 { v(a) }\n\
    fn forced(a: Electrical, b: Electrical?) -> f64 { v(a, b.unwrap()) }\n\
    fn at_run(a: Electrical, b: Electrical?) -> f64 { match if v(a) > 0.5 { b } else { None } { Some(n) => v(a, n), None => 0.0 } }";

#[test]
fn a_function_reads_the_node_it_may_be_left_without() {
    // given, each reads the branch (p, q); left out, the potential of `p`: the body is that of the probe written out
    for function in ["matched", "tested", "passed", "paired"] {
        assert_eq!(BranchReader::bodies(OPTIONAL, &format!("{function}(p, q)")), BranchReader::bodies(OPTIONAL, "v(p, q)"), "{function}, given");
        assert_eq!(BranchReader::bodies(OPTIONAL, &format!("{function}(p)")), BranchReader::bodies(OPTIONAL, "v(p)"), "{function}, left out");
    }
    // a probe of a node left out is the probe against ground (§14.1)
    assert_eq!(BranchReader::bodies(TWO, "upto(p)"), BranchReader::bodies(TWO, "v(p)"));
    assert_eq!(BranchReader::bodies(OPTIONAL, "generic(p, q)"), BranchReader::bodies(OPTIONAL, "v(p, q)"));
    assert_eq!(BranchReader::bodies(OPTIONAL, "unread(p)"), BranchReader::bodies(OPTIONAL, "v(p)"));
}

#[test]
fn a_node_left_out_has_no_payload_and_the_run_does_not_choose_whether_it_is_given() {
    assert_eq!(BranchReader::bodies(OPTIONAL, "forced(p, q)"), BranchReader::bodies(OPTIONAL, "v(p, q)"));
    // `unwrap` of a node left out panics where the code is lowered (H.4 rule 2)
    assert_eq!(BranchReader::codes(OPTIONAL, "forced(p)"), ["E0104"]);
    // §1.4.7: whether the node is there is known at elaboration, so a pattern over a choice of the run is `E0133`
    assert_eq!(BranchReader::codes(OPTIONAL, "at_run(p, q)"), ["E0133"]);
}

#[test]
fn a_node_the_run_chooses_is_refused_at_the_authors_line() {
    // a method of `std` reads the choice: the refusal stands where the author wrote it, not in `std/option.msl`
    let asked = "fn asked(a: Electrical, b: Electrical?) -> f64 { let c = if v(a) > 0.5 { b } else { None }; if c.is_some() { 1.0 } else { 0.0 } }";
    let source = BranchReader::source(asked, "asked(p, q)");
    let design = SourceElaboration::design(&source);
    let found = SourceElaboration::run(&source, "Top").expect_err("the run chooses the node");
    assert_eq!(SourceElaboration::codes(&found), ["E0133"]);
    let file = design.files().into_iter().find(|file| file.id() == found[0].file).expect("the file of the diagnostic");
    let span = found[0].diagnostic.primary.0;
    assert_eq!((file.name(), &file.text()[span.range()]), ("top.msl", "if v(a) > 0.5 { b } else { None }"));
}

#[test]
fn a_table_bound_by_a_let_of_a_block_is_refused_naming_the_let() {
    let source = "module Looked(p: Electrical, n: Electrical) {}\n\
                  analog for Looked { let points = [(0.0, 0.0), (1.0, 2.0)]; v(p, n) +> table_model(0.5, points, \"1C\"); }\n\
                  module Top() { signal a: Electrical; let m = Looked(a, gnd); }\n";
    let found = SourceElaboration::run(source, "Top").expect_err("a `let` is no param and no constant");
    assert_eq!(SourceElaboration::codes(&found), ["E0321"]);
    assert!(found[0].diagnostic.message.contains("it reads the local `points`, which is neither a param nor a constant"), "{}", found[0].diagnostic.message);
}

#[test]
fn a_probe_function_also_named_as_a_value_is_still_a_probe() {
    // §14.1: a call of it reads the branch its arguments name, the second node left out included, whatever else names the function
    let volts = "fn volts<N: Potential<Voltage>>(a: N, b: N?) -> f64 { potential(a, b) }\nfn named() -> f64 { let held: fn(Electrical, Electrical?) -> f64 = volts; 2.0 }";
    for (through, direct) in [("volts({})", "potential({})"), ("volts({}, gnd)", "potential({}, gnd)")] {
        let through_function = SourceElaboration::ir(&ProbeReaders::design(volts, &format!("named() * {through}")), "Top");
        let written = SourceElaboration::ir(&ProbeReaders::design(volts, &format!("named() * {direct}")), "Top");
        assert_eq!(through_function.to_string(), written.to_string(), "{through}");
    }
}

#[test]
fn a_value_of_the_run_beside_a_node_is_e0112_and_no_contribution_leaves_by_a_node_left_out() {
    // §3.1.5: whether the enum holds the node and what stands beside it are known together at elaboration, and `v(q)` is known to the run
    let settled = "enum Result<T, E> { Ok(T), Err(E) }\nfn settled(a: Electrical, w: Result<Electrical, f64>) -> f64 { match w { Result::Ok(n) => v(a, n), Result::Err(x) => x } }";
    assert_eq!(BranchReader::codes(settled, "settled(p, Result::Err(v(q)))"), ["E0112"]);
    // a function the run chooses takes a node as any other does, one that may be left out too: each call names it (§3 rule 7; re-pinned
    // from `E0112`, which only a body that held no site had; its values are in the `session` tests of `piperine-api`)
    let chosen = "fn chosen(a: Electrical, b: Electrical?) -> f64 { let g = |m: Electrical?| 1.0; if v(a) > 0.5 { g = |m: Electrical?| 2.0; } g(b) }";
    assert_eq!(BranchReader::codes(chosen, "chosen(p, q)"), Vec::<String>::new());
    assert_eq!(BranchReader::codes(chosen, "chosen(p)"), Vec::<String>::new());
    // `None` and `Some(..)` are written for a reference that may be left out as for any optional parameter (§3.2.10; re-pinned from
    // `E0180`, finding 31), the node of a probe and the parameter of `or` included
    let either = "fn either(a: Electrical, c: Electrical, b: Electrical?) -> f64 { v(a, b.or(Some(c))) }";
    assert_eq!(BranchReader::codes(either, "either(p, q)"), Vec::<String>::new());
    let one = "fn one(a: Electrical, b: Electrical?) -> f64 { v(a, b) }";
    for call in ["one(p, Some(q))", "one(p, None)", "v(p, Some(q))", "v(p, None)"] {
        assert_eq!(BranchReader::codes(one, call), Vec::<String>::new(), "{call}");
    }
    // a contribution stands in an `analog` block, where a `?` leaves nothing (§1.5.15), and never in a `fn` (§3 rule 6)
    let block = "module Joins() { signal p: Electrical; signal q: Electrical; }\nanalog for Joins { let b: Electrical? = Some(q); i(p, b?) +> v(p); }";
    let refused = SourceElaboration::run(block, "Joins").expect_err("a `?` in an `analog` block");
    assert_eq!(SourceElaboration::codes(&refused), ["E0185"]);
    let function = "fn joined(a: Electrical, b: Electrical?) -> ()? { i(a, b?) +> v(a); Some(()) }";
    assert_eq!(BranchReader::codes(function, "v(p, q)"), ["E0121"]);
}

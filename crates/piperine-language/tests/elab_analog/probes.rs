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
    let volts = "fn volts<N: Potential<Voltage>>(a: N) -> f64 { potential(a, None) }";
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

    /// The IR's text of the source without its `type` lines: a function with an `Option<Electrical>` parameter reaches the arena
    /// entry of that instance of the `std` enum (T250, C148), which a probe written out does not; the bodies are what is compared.
    fn bodies(items: &str, read: &str) -> String {
        Self::ir(items, read).lines().filter(|line| !line.starts_with("type ")).collect::<Vec<_>>().join("\n")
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

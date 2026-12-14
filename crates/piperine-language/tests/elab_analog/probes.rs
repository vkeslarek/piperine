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
    /// The IR's text without its type arena: a call of a generic function types the bound it checks (`Voltage` of
    /// `Potential<Voltage>`), which adds the line of that struct and nothing else.
    fn bodies(ir: &piperine_ir::Ir) -> String {
        ir.to_string().lines().filter(|line| !line.starts_with("type ")).collect::<Vec<_>>().join("\n")
    }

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
    assert_eq!(ProbeReaders::bodies(&through_function), ProbeReaders::bodies(&direct), "one definition reads Electrical, VSignal and the user's Wire as a probe");
    let through_std = SourceElaboration::ir(&ProbeReaders::design(volts, "2.0 * v({})"), "Top");
    assert_eq!(ProbeReaders::bodies(&through_std), ProbeReaders::bodies(&direct), "std's `v` is the same probe");
}

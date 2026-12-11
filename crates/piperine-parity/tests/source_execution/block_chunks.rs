//! Scope: an `analog` block of the structured form (a contribution under an `if`, a trace, a switch branch) printed in
//! runs of a small bound, compiled and run against its print as one function: the same bits at every analysis, and the
//! same `E0418` fault where a switch branch receives both quantities in one solve.

use piperine_solver::prelude::AnalysisContext;
use piperine_transpile::Transpiler;

use super::named_values::{TwinDesign, TwinRun};

/// The bench whose device has a block of a chain of `let`s with contributions between its links: a contribution under
/// an `if`, a trace, a `ddt` and a switch branch whose kind a bit input selects.
pub(super) struct StructuredBlock;

impl StructuredBlock {
    /// The links of the chain.
    const LINKS: usize = 40;
    /// The bound the split print uses: several runs, each cutting through the chain.
    const BOUND: usize = 6;

    /// The design: the switch branch of the device takes a potential when `en` holds and a flow otherwise; with `both`,
    /// it takes both when `en` holds (`E0418`).
    fn text(en: bool, both: bool) -> String {
        let mut lines = vec!["let x0 = v(a) * 0.5;".to_string()];
        for link in 1..Self::LINKS {
            lines.push(format!("let x{link} = x{previous} * 0.9 + v(a) * 1.0e-3;", previous = link - 1));
            match link {
                9 => lines.push("i(a, gnd) +> x9 * 1.0e-4;".to_string()),
                14 => lines.push("if v(a) > 0.5 { i(a, gnd) +> x14 * 1.0e-5; } else { i(a, gnd) +> x12 * 2.0e-5; }".to_string()),
                20 => lines.push("emit(\"newton\", v: x20);".to_string()),
                25 if both => lines.push("if en { v(b, gnd) +> x25 * 0.5; i(b, gnd) +> x24 * 1.0e-3; }".to_string()),
                25 => lines.push("if en { v(b, gnd) +> x25 * 0.5; } else { i(b, gnd) +> v(b) * 1.0e-3 + x24 * 1.0e-6; }".to_string()),
                31 => lines.push("i(a, gnd) +> ddt(x31 * 1.0e-12);".to_string()),
                _ => {}
            }
        }
        lines.push(format!("i(a, gnd) +> x{} * 1.0e-4;", Self::LINKS - 1));
        format!(
            "module Device(a: Electrical, b: Electrical, in en: Bit) {{}}
            analog for Device {{ {} }}
            module Bench() {{
                signal s: Electrical;
                signal o: Electrical;
                signal q: Electrical;
                signal en: Bit = {en};
                let source = AcLevel {{ volts: 1.0 }}(s);
                let series = Resistor {{ r: 1000.0 }}(s, o);
                let device = Device(o, q, en);
                let load = Resistor {{ r: 1000.0 }}(q, gnd);
            }}",
            lines.join("\n                ")
        )
    }

    /// The text of the operating point of `design` printed in runs of `bound`, or of its fault.
    fn operating_point(design: &TwinDesign, bound: usize) -> String {
        let mut running = design.running_at(bound).unwrap_or_else(|rejection| panic!("{rejection}"));
        match running.circuit.dc(AnalysisContext::default()).and_then(|mut dc| dc.solve()) {
            Ok(solved) => format!("solved {:?}", solved.get_node(&TwinRun::node(&running, "o")).map(f64::to_bits)),
            Err(error) => error.to_string(),
        }
    }
}

impl StructuredBlock {
    /// Asserts that a block with a contribution under an `if`, a trace, a `ddt` and a switch
    /// branch, printed in runs of 6 and printed whole, runs an operating point, a DC sweep, an AC sweep and a transient
    /// to the same bits, with the switch branch a potential and a flow.
    pub(super) fn runs_bit_for_bit() {
        for en in [true, false] {
            let design = TwinDesign::new(&StructuredBlock::text(en, false));
            let running = design.running_at(StructuredBlock::BOUND).unwrap_or_else(|rejection| panic!("{rejection}"));
            let source = Transpiler::new(running.ir.clone()).and_then(|transpiler| transpiler.with_block_bound(StructuredBlock::BOUND).source()).unwrap_or_else(|error| panic!("{error}"));
            let device = &source[source.find("analog for Device").or_else(|| source.find("Device.analog")).unwrap_or(0)..];
            assert!(device.contains("fn terms_block_5<") && device.contains("_on_ = false;") && device.contains("E0418"), "the structured block of the device is printed in runs:\n{device}");
            let split = TwinRun::bits(running);
            let unsplit = TwinRun::bits(design.running_at(usize::MAX).unwrap_or_else(|rejection| panic!("{rejection}")));
            assert_eq!(split.len(), unsplit.len(), "en {en}: the same points");
            for ((name, bits), (twin_name, twin_bits)) in split.iter().zip(&unsplit) {
                assert_eq!(name, twin_name, "the same point");
                assert_eq!(bits, twin_bits, "en {en}, {name}: {} split against {} unsplit", f64::from_bits(*bits), f64::from_bits(*twin_bits));
            }
        }
    }
}

#[test]
fn a_split_switch_branch_raises_e0418_as_the_unsplit_one() {
    // FS-24, §11 rule 2: the switch branch receives a potential and a flow in one solve; printed in runs of 6 and
    // printed whole, the operating point fails alike, with E0418
    let design = TwinDesign::new(&StructuredBlock::text(true, true));
    let (split, unsplit) = (StructuredBlock::operating_point(&design, StructuredBlock::BOUND), StructuredBlock::operating_point(&design, usize::MAX));
    assert_eq!(split, unsplit, "split and unsplit end alike");
    assert!(split.contains("E0418"), "{split}");
}

//! The size of the source `rustc` builds for one library device, held by two counts per circuit: the bytes of the printed
//! source and the functions in it. Each has a ceiling a little over what is printed today, so a change that grows a
//! device is seen here, without a build. The seconds are measured outside the gate.

use std::sync::Arc;

use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_transpile::Transpiler;

/// One circuit of one device and the most its printed source may hold.
struct SourceCeiling {
    /// The `use` line of the device.
    import: &'static str,
    /// The instance placed in `Top`.
    instance: &'static str,
    /// The most bytes of the printed source.
    bytes: usize,
    /// The most functions of the printed source.
    functions: usize,
}

impl SourceCeiling {
    /// The bytes and the functions of the printed source of the circuit.
    fn counts(&self) -> (usize, usize) {
        let text = format!("{}\nmodule Top() {{ signal d: Electrical; signal g: Electrical; signal e: Electrical; signal f: Electrical; {} }}", self.import, self.instance);
        let ir = SourceElaboration::ir(&text, "Top");
        let source = Transpiler::new(Arc::new(ir)).expect("checked").source().expect("source");
        let functions = source.lines().filter(|line| Self::opens_a_function(line.trim_start())).count();
        (source.len(), functions)
    }

    /// Whether `line` is the first line of a function.
    fn opens_a_function(line: &str) -> bool {
        ["fn ", "pub fn ", "pub(crate) fn ", "pub(super) fn "].iter().any(|start| line.starts_with(start))
    }
}

/// Re-pinned when the partials of `terms` became scalar statements beside the block of values (derivatives design 6.5):
/// the text of a device grew by its tangents. The partials a narrowed shape declares no longer run in order, so their
/// rows take more of the text than those of every read did.
/// The diode re-pinned when the block was narrowed to what each function reads: the terms compute no `ddx` that nobody
/// reads, so they call a junction function and its partials, and the noise, whose strength reads the `ddx`, keeps its
/// own tangent of 13 junction functions. Its bytes fell from 250 786 to 196 699.
/// The diode re-pinned from 152 functions to 158 when the presence of a param came to select the structure of a body (MSL
/// §8.1.2): `ic`, `tnom`, `fv_max`, `bv_max`, `id_max` and `pd_max` each have their condition `variant of <param>` checked
/// by a function and its block (12 functions more), while `derated_power` and the five byte methods of one enum are no
/// longer printed (6 fewer).
/// The circuits: a diode, a level 2 MOSFET, a bipolar transistor, a BSIM4 and two coupled lines.
const CIRCUITS: [SourceCeiling; 5] = [
    SourceCeiling { import: "use std::spice::diode::Diode;", instance: "let x = Diode {}(d, g);", bytes: 197_000, functions: 158 },
    SourceCeiling { import: "use std::spice::mosfet::Mos2;", instance: "let x = Mos2 {}(d, g, gnd, gnd);", bytes: 1_560_000, functions: 182 },
    SourceCeiling { import: "use std::spice::bipolar::Bjt;", instance: "let x = Bjt {}(d, g, gnd, gnd);", bytes: 562_000, functions: 140 },
    SourceCeiling {
        import: "use std::spice::bsim::{Bsim4V7, MosfetPolarity};",
        instance: "let x = Bsim4V7 { polarity: MosfetPolarity::Nmos }(d, g, gnd, gnd);",
        bytes: 3_700_000,
        functions: 314,
    },
    SourceCeiling {
        import: "use std::spice::line::CoupledTransmissionLines;",
        instance: "let x = CoupledTransmissionLines::<2> { r: [[1e-4, 1e-4], [1e-4, 1e-4]], l: [[3e-7, 6e-8], [6e-8, 3e-7]], g: [[0.0, 0.0], [0.0, 0.0]], c: [[1e-10, -1e-11], [-1e-11, 1e-10]], length: 0.3 }([d, g], [e, f]);",
        bytes: 2_050_000,
        functions: 860,
    },
];

#[test]
fn the_source_of_one_device_stays_within_its_ceiling() {
    let counts: Vec<_> = CIRCUITS.iter().map(SourceCeiling::counts).collect();
    let over: Vec<_> = CIRCUITS
        .iter()
        .zip(&counts)
        .filter(|(circuit, (bytes, functions))| *bytes > circuit.bytes || *functions > circuit.functions)
        .map(|(circuit, counted)| (circuit.import, *counted))
        .collect();
    assert_eq!(over, [], "(bytes, functions) over the ceiling; all counts: {counts:?}");
}

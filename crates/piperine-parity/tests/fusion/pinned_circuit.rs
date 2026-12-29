//! The circuit of four bench cases pinned as text (every net and every device with the binding of each of its pins),
//! taken before the bind read the plan's tables (feature `front-end-scaling`, FS-P3 AC 1): a change to how the bind
//! finds a port, a window or the instance a net meets never changes the circuit it binds.
//! Re-pinned when the params of an instance became one net: the oscillator's `f` is a field of its `param:block`, and the
//! delay it gives is a net of its own (`after:7`), read at its pin.

use std::path::{Path, PathBuf};

use piperine_parity::digital_cases::{BenchCase, BenchCases, BenchSeries, SeriesKind};
use piperine_parity::project::ParityProject;
use piperine_plan::PlanNetlist;
use piperine_solver::prelude::CircuitInstance;

/// One bench case and the file its circuit is pinned in.
struct PinnedCircuit {
    case: BenchCase,
}

impl PinnedCircuit {
    /// The four cases: `flops100`, `pipeline100`, `chain100` and `grid` at two rows of a thousand.
    fn cases() -> Vec<PinnedCircuit> {
        let named = |name: &str| BenchCases::named(name).unwrap_or_else(|| panic!("the bench case `{name}`"));
        let grid = BenchSeries { kind: SeriesKind::Grid }.case(2 * BenchSeries::ROW_SIZE);
        [named("flops100"), named("pipeline100"), named("chain100"), grid].into_iter().map(|case| PinnedCircuit { case }).collect()
    }

    /// The file the circuit of the case is pinned in.
    fn file(&self) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fusion/pinned").join(format!("{}.circuit.txt", self.case.name))
    }

    /// The nets of `circuit`, then each digital net with its size and kind, then each device with the binding of
    /// each of its pins.
    fn text(circuit: &CircuitInstance) -> String {
        let mut lines: Vec<String> = circuit.nets().iter().map(|net| format!("net {}", net.label())).collect();
        let plan = circuit.bound().digital.plan();
        lines.extend(plan.nets.iter().map(|net| format!("digital net {} size {} {:?}", net.name, net.size, net.kind)));
        lines.extend(plan.instances.iter().map(|instance| format!("device {} {:?}", instance.path, instance.pins)));
        lines.join("\n")
    }

    /// The circuit of the case, every instance its own device, then as the library binds it (each fused domain one
    /// device).
    fn circuit(&self, scratch: &Path) -> String {
        let root = scratch.join(format!("{}.msl", self.case.name));
        std::fs::write(&root, &self.case.source).expect("the case's source is written");
        let running = ParityProject::new(&root).compile(self.case.top).unwrap_or_else(|refusal| panic!("{}: {refusal}", self.case.name));
        let members = PlanNetlist::new(&running.ir).circuit(running.compiled()).unwrap_or_else(|e| panic!("{}: {e}", self.case.name));
        format!("members:\n{}\nunits:\n{}\n", PinnedCircuit::text(&members), PinnedCircuit::text(&running.circuit))
    }

    /// The difference between the circuit and its pin, named; `None` when they are the same text.
    fn difference(&self, scratch: &Path) -> Option<String> {
        let circuit = self.circuit(scratch);
        let pinned = std::fs::read_to_string(self.file()).unwrap_or_else(|e| panic!("the pin {}: {e}", self.file().display()));
        (circuit != pinned).then(|| format!("{}: the circuit differs from {}", self.case.name, self.file().display()))
    }
}

#[test]
fn the_circuit_of_a_design_is_what_it_was() {
    let scratch = tempfile::tempdir().expect("scratch");
    let differences: Vec<String> = PinnedCircuit::cases().iter().filter_map(|pinned| pinned.difference(scratch.path())).collect();
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}

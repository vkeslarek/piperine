//! The digital twins against the recorded results of Verilator: `Counter` of section 12.1, the flip-flop, the pipelines and the transmitter of Appendix E
//! and the buck's `Dpwm`, each run from its own text under the harness beside its Verilog twin, every named net equal in tick and bits. The differences
//! between the two languages that a twin is written not to show are in the head of its `.v` file.

use std::path::{Path, PathBuf};

use piperine_conformance::change_list::{ChangeList, OracleRecord, VerilogTwin};
use piperine_conformance::suite_designs::SuiteDesigns;
use piperine_language_fixtures::gallery::GalleryText;
use piperine_language_fixtures::spec_corpus::SpecCorpus;
use piperine_parity::mixed_design::BuiltDesign;
use piperine_parity::project::ParityProject;

/// A harness of `oracle/` and the texts of the specification it places.
pub(crate) struct TwinProgram {
    /// The harness, by its path under `oracle/`.
    pub(crate) harness: &'static str,
    /// Each fence that stands before it: the file of the specification and a text only that fence of the file holds.
    pub(crate) fences: &'static [(&'static str, &'static str)],
    /// The models of the gallery's fixtures that the fences name.
    pub(crate) fixtures: &'static [&'static str],
}

impl TwinProgram {
    /// The module every harness declares.
    pub(crate) const TOP: &str = "Twin";

    /// The file at `path` under `oracle/`.
    pub(crate) fn oracle(path: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("oracle").join(path)
    }

    /// The program whole: the fences, the fixtures, then the harness.
    fn text(&self) -> String {
        let blocks = SpecCorpus::corpus();
        let mut text = String::new();
        for (file, held) in self.fences {
            let fence = blocks.iter().find(|block| block.file == *file && block.text.contains(held)).unwrap_or_else(|| panic!("{file} has no fence with `{held}`"));
            text.push_str(&fence.text);
            text.push('\n');
        }
        for fixture in self.fixtures {
            text.push_str(&GalleryText::fixture(fixture));
            text.push('\n');
        }
        let path = TwinProgram::oracle(self.harness);
        text + &std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
    }

    /// The program compiled, with the buck package as its dependency `buck`.
    pub(crate) fn built(&self) -> BuiltDesign {
        let directory = tempfile::tempdir().expect("a temporary directory");
        let root = directory.path().join("twin.msl");
        std::fs::write(&root, self.text()).expect("write the program");
        let buck = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/buck/src/lib.msl");
        SuiteDesigns::shared().built(&ParityProject::new(&root).dependency("buck", &buck), TwinProgram::TOP)
    }
}

/// A design and the Verilog twin it is held to.
struct DigitalTwin {
    /// The name of the pair in `oracle/verilog/`.
    name: &'static str,
    /// How many ticks of one femtosecond one unit of the testbench's time is.
    ticks_per_unit: i64,
    /// The program.
    program: TwinProgram,
    /// The end of the run in seconds, the time of the testbench's `$finish`.
    stop: f64,
    /// Every net the testbench prints and its width in bits.
    nets: &'static [(&'static str, usize)],
}

impl DigitalTwin {
    /// The digital gallery of the specification.
    const GALLERY: &str = "appendix_e_gallery_digital.md";
    /// One nanosecond, the unit of a testbench under `` `timescale 1ns/1ns ``.
    const NANOSECOND: i64 = 1_000_000;
    /// One picosecond.
    const PICOSECOND: i64 = 1_000;
    /// The largest step of a run; a design with no node takes its instants from its events alone.
    const STEP: f64 = 1e-8;

    /// Runs the design and holds every net of the record to it, all the differences reported at once.
    fn hold(&self) {
        let record = VerilogTwin::new(self.name, self.ticks_per_unit).record().unwrap_or_else(|fault| panic!("{fault}"));
        let recorded: Vec<&str> = record.nets.iter().map(|list| list.net.as_str()).collect();
        for net in &recorded {
            assert!(self.nets.iter().any(|(name, _)| name == net), "the record of `{}` has the net `{net}`, which nothing compares", self.name);
        }
        let seen = self.program.built().run(self.stop, DigitalTwin::STEP);
        let faults: Vec<String> = self
            .nets
            .iter()
            .filter_map(|(net, width)| {
                let given = ChangeList::of_run(&seen, &format!("{}.{net}", TwinProgram::TOP), net, *width);
                let wanted = record.net(net).unwrap_or_else(|fault| panic!("{fault}"));
                given.difference_from(wanted, ("the design", "the record"))
            })
            .collect();
        assert!(faults.is_empty(), "`{}` differs from its twin:\n{}", self.name, faults.join("\n"));
    }
}

#[test]
fn counter_equals_its_record() {
    // 260 edges: the count wraps past 255, and `full` is high for the one count after 254 was read
    DigitalTwin {
        name: "counter",
        ticks_per_unit: DigitalTwin::NANOSECOND,
        program: TwinProgram { harness: "verilog/counter.msl", fences: &[("part_iv_behavior.md", "module Counter(")], fixtures: &[] },
        stop: 2602e-9,
        nets: &[("clk", 1), ("count", 8), ("full", 1)],
    }
    .hold();
}

#[test]
fn flip_flop_equals_its_record() {
    // a reset with no edge, an edge under reset, a release, both events in one instant and an input that changes with the edge
    DigitalTwin {
        name: "flip_flop",
        ticks_per_unit: DigitalTwin::NANOSECOND,
        program: TwinProgram { harness: "verilog/flip_flop.msl", fences: &[(DigitalTwin::GALLERY, "module Dff<")], fixtures: &[] },
        stop: 105e-9,
        nets: &[("clk", 1), ("rst_n", 1), ("d", 8), ("q", 8)],
    }
    .hold();
}

#[test]
fn pipeline_equals_its_record() {
    // signed products, a bubble in the pipe, a sum that wraps at 40 levels, and an `Option` line whose first value is an `out` port's own initial value
    DigitalTwin {
        name: "pipeline",
        ticks_per_unit: DigitalTwin::NANOSECOND,
        program: TwinProgram { harness: "verilog/pipeline.msl", fences: &[(DigitalTwin::GALLERY, "module MacPipe(")], fixtures: &[] },
        stop: 5702e-9,
        nets: &[("a", 16), ("b", 16), ("valid", 1), ("acc", 40), ("valid_out", 1), ("shown", 8)],
    }
    .hold();
}

#[test]
fn uart_equals_its_record() {
    // two bytes, the second asked for while the first is on the line
    DigitalTwin {
        name: "uart",
        ticks_per_unit: DigitalTwin::NANOSECOND,
        program: TwinProgram { harness: "verilog/uart.msl", fences: &[(DigitalTwin::GALLERY, "module UartTx(")], fixtures: &["Tx"] },
        stop: 1002e-9,
        nets: &[("clk", 1), ("tick", 1), ("start", 1), ("data", 8), ("txd", 1), ("busy", 1)],
    }
    .hold();
}

#[test]
fn dpwm_equals_its_record() {
    // ten periods at the duty word 1325, one cut by the high side's current limit and one by the low side's
    DigitalTwin {
        name: "dpwm",
        ticks_per_unit: DigitalTwin::PICOSECOND,
        program: TwinProgram { harness: "verilog/dpwm.msl", fences: &[], fixtures: &[] },
        stop: 20e-6,
        nets: &[("oc", 1), ("sink_oc", 1), ("hs", 1), ("ls", 1), ("sample", 1), ("cut", 1)],
    }
    .hold();
}

#[test]
fn a_late_edge_is_named_with_its_tick_and_both_values() {
    // the first edge of `q` in the flip-flop's record, one tick later than Verilator put it
    let record = OracleRecord::parse(include_str!("../../oracle/verilog/flip_flop.changes")).expect("the record");
    let recorded = record.net("q").expect("the net `q`");
    let mut late = recorded.clone();
    late.changes[1].0 += 1;
    let difference = late.difference_from(recorded, ("the design", "the record"));
    assert_eq!(difference.as_deref(), Some("net `q`: at tick 10000000 the design holds `00001001`, the record `00000101`"));
}

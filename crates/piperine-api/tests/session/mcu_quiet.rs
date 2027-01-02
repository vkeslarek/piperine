//! A firmware that polls while its serial port listens runs ahead of the circuit by half a bit, and does exactly what it
//! does in step with it: the fixture `mcu_quiet` with its latency, and held to 0 by an edge interrupt on a pad nothing
//! drives.

use piperine_api::{Project, Record, RequestOverrides, Session, TableCell};
use piperine_mcu_fixtures::fixture_library::McuFixtureLibrary;
use piperine_mcu_fixtures::runner_program::McuRunnerProgram;
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Kept;

/// The board: the receive line carries the byte 0x55 one frame after another at 115 200 baud.
#[derive(Clone, Copy)]
struct ListeningBoard {
    /// When the first start edge comes, in nanoseconds: where it falls against the polls.
    first_edge: f64,
    /// Whether the firmware runs in a copy of its library of its own.
    isolated: bool,
    /// Whether the supply falls under the brown-out level from 500 µs to 1 ms.
    dips: bool,
}

/// What a run of the board did.
struct Heard {
    /// The records, each with its instant.
    records: Vec<Record>,
    /// For pads 5 and 6, each change: the instant in femtoseconds and the new level.
    changes: [Vec<(u64, bool)>; 2],
    /// The time points of the run.
    points: usize,
}

impl ListeningBoard {
    /// The source of the board; `in_step` adds the watcher of no latency.
    fn source(&self, in_step: bool) -> String {
        let supply = if self.dips { "on every(500u, 500u) { down <- !down; }" } else { "" };
        format!(
            "use std::mcu::{{Mcu, McuIo}};\n\
             module Resistor(p: Electrical, n: Electrical) {{ r: f64; }}\n\
             analog for Resistor {{ i(p, n) +> v(p, n) / r; }}\n\
             module Supply(p: Electrical) {{ volts: f64; }}\n\
             analog for Supply {{ v(p) +> volts; }}\n\
             module Dipping(p: Electrical) {{ signal down: Bit = false; }}\n\
             digital for Dipping {{ {supply} }}\nanalog for Dipping {{ v(p) +> transition(if down {{ 1.0 }} else {{ 3.3 }}, 0.0, 0.1u, 0.1u); }}\n\
             module Line(p: Electrical) {{ signal low: Bit = false; }}\n\
             digital for Line {{ on every({first}n, 8680.5n) {{ low <- !low; }} }}\n\
             analog for Line {{ v(p) +> transition(if low {{ 0.0 }} else {{ 3.3 }}, 0.0, 10n, 10n); }}\n\
             #[link(\"{library}\")]\nextern \"cosim\" module Firmware(io: McuIo) {{ isolated: bool = {isolated}; }}\n\
             module Top() {{\n    signal v3: Electrical;\n    signal vdd: Electrical;\n    signal pad: [Electrical; 24];\n    \
             let rail = Supply(v3) {{ volts: 3.3 }};\n    let own = Dipping(vdd);\n    \
             let mcu = Mcu(pad, [pad[8]], [], vdd, vdd, gnd) {{ firmware: Firmware }};\n    \
             let listen = Resistor(pad[0], v3) {{ r: 10k }};\n    let watch = Resistor(pad[1], {strap}) {{ r: 10k }};\n    \
             let often = Resistor(pad[7], v3) {{ r: 10k }};\n    let line = Line(pad[4]);\n}}\n",
            first = self.first_edge,
            library = McuFixtureLibrary::path(McuFixtureLibrary::QUIET).display(),
            isolated = self.isolated,
            strap = if in_step { "v3" } else { "gnd" },
        )
    }

    /// Runs 1.2 ms.
    fn run(&self, in_step: bool) -> Heard {
        let directory = tempfile::tempdir().expect("a directory for the design");
        let file = directory.path().join("top.msl");
        std::fs::write(&file, self.source(in_step)).expect("the design is written");
        let project = Project::file(&file).unwrap_or_else(|failure| panic!("{}", failure.report()));
        let overrides = RequestOverrides {
            top: Some("Top".into()),
            analysis: Some("transient".into()),
            stop: Some(1.2e-3),
            print: vec!["Top.pad[5]".into(), "Top.pad[6]".into()],
            ..RequestOverrides::default()
        };
        let spec = project.request(None, &overrides).unwrap_or_else(|failure| panic!("{}", failure.report()));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|failure| panic!("{}", failure.report()));
        let mut kept = Kept::default();
        let table = session.run(&mut kept).unwrap_or_else(|failure| panic!("{}", failure.report()));
        let points: Vec<[f64; 3]> = table
            .rows
            .iter()
            .map(|row| {
                [0, 1, 2].map(|column| match row[column] {
                    TableCell::Real(value) => value,
                    ref other => panic!("a time or a voltage, not {other:?}"),
                })
            })
            .collect();
        // A change begins at the last point where the pad still stood still: the instant the core wrote it for.
        let changes = [1, 2].map(|column| {
            (0..points.len() - 1)
                .filter(|&index| (points[index][column] > 1.65) != (points[index + 1][column] > 1.65))
                .map(|index| {
                    let mut start = index;
                    while start > 0 && (points[start][column] - points[start - 1][column]).abs() > 1e-6 {
                        start -= 1;
                    }
                    ((points[start][0] * 1e15).round() as u64, points[index + 1][column] > 1.65)
                })
                .collect()
        });
        Heard { records: kept.0, changes, points: points.len() }
    }
}

#[test]
fn a_serial_port_that_listens_lets_the_firmware_run_ahead_and_changes_nothing_it_does() {
    McuRunnerProgram::placed();
    let plain = ListeningBoard { first_edge: 20_000.0, isolated: false, dips: false };
    for board in [
        plain,
        ListeningBoard { first_edge: 20_130.0, isolated: true, ..plain },
        ListeningBoard { first_edge: 20_310.0, dips: true, ..plain },
    ] {
        let (ahead, in_step) = (board.run(false), board.run(true));
        assert_eq!(format!("{:#?}", ahead.records), format!("{:#?}", in_step.records), "at {} ns", board.first_edge);
        assert_eq!(format!("{:?}", ahead.records).contains("brown-out"), board.dips, "the supply's dip restarts the firmware");
        assert_eq!(ahead.changes, in_step.changes, "at {} ns", board.first_edge);
        assert!(ahead.changes.iter().all(|pad| pad.len() >= 5), "bytes taken and pad 5 beating: {:?}", ahead.changes);
        assert!(4 * ahead.points < 3 * in_step.points, "{} points ahead, {} in step", ahead.points, in_step.points);
    }
}

//! A firmware that polls every 100 ns for 21.5 ms while its serial port listens, and with no port: the time points the
//! wait costs (`.specs/features/mcu-toolkit/step-cost.md`). It prints and asserts nothing:
//! `cargo test --release -p piperine-api --test digital_bench quiet_waits -- --nocapture`.

use std::time::Instant;

use piperine_api::{Project, RequestOverrides, Session};
use piperine_mcu_fixtures::fixture_library::McuFixtureLibrary;
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Kept;
use piperine_solver::protocol::{InstantCause, StepEnd};

/// The board: the 24-pad chip of `mcu_quiet`, its receive line held high, its straps as `listening` says.
struct QuietBoard {
    /// Whether the serial port is open.
    listening: bool,
}

impl QuietBoard {
    /// The source of the board.
    fn source(&self) -> String {
        format!(
            "use std::mcu::{{Mcu, McuIo}};\n\
             module Resistor(p: Electrical, n: Electrical) {{ r: f64; }}\n\
             analog for Resistor {{ i(p, n) +> v(p, n) / r; }}\n\
             module Supply(p: Electrical) {{ volts: f64; }}\n\
             analog for Supply {{ v(p) +> volts; }}\n\
             #[link(\"{library}\")]\nextern \"cosim\" module Firmware(io: McuIo) {{}}\n\
             module Top() {{\n    signal v3: Electrical;\n    signal pad: [Electrical; 24];\n    \
             let rail = Supply(v3) {{ volts: 3.3 }};\n    \
             let mcu = Mcu(pad, [pad[8]], [], v3, v3, gnd) {{ firmware: Firmware }};\n    \
             let listen = Resistor(pad[0], {strap}) {{ r: 10k }};\n    let watch = Resistor(pad[1], gnd) {{ r: 10k }};\n    \
             let line = Resistor(v3, pad[4]) {{ r: 10k }};\n}}\n",
            library = McuFixtureLibrary::path(McuFixtureLibrary::QUIET).display(),
            strap = if self.listening { "v3" } else { "gnd" },
        )
    }

    /// Runs 21.5 ms and prints what it cost.
    fn measure(&self) {
        let directory = tempfile::tempdir().expect("a directory for the design");
        let file = directory.path().join("top.msl");
        std::fs::write(&file, self.source()).expect("the design is written");
        let project = Project::file(&file).unwrap_or_else(|failure| panic!("{}", failure.report()));
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("transient".into()), stop: Some(21.5e-3), ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|failure| panic!("{}", failure.report()));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|failure| panic!("{}", failure.report()));
        let started = Instant::now();
        let table = session.run(&mut Kept::default()).unwrap_or_else(|failure| panic!("{}", failure.report()));
        let seconds = started.elapsed().as_secs_f64();
        let steps = session.outcome().statistics.as_ref().expect("a transient leaves its statistics").steps();
        println!(
            "QUIET receiver={} points={} accepted={} scheduled_instants={} seconds={seconds:.2}",
            if self.listening { "on" } else { "off" },
            table.rows.len(),
            steps.accepted(),
            steps.instants_for(InstantCause::Scheduled),
        );
        for end in StepEnd::ALL.into_iter().filter(|end| steps.ended(*end) > 0) {
            println!("QUIET   {} steps: {end:?}", steps.ended(end));
        }
    }
}

#[test]
fn quiet_waits() {
    for listening in [true, false] {
        QuietBoard { listening }.measure();
    }
}

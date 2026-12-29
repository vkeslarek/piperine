//! A `cross` read as a `bool` where no `on` waits on it (Part IV §13 rules 2 and 22, §14.9): in the body of a reaction, through a
//! function, in a loop, under a constant and in a guard. The solver locates it, so its instant is a time point, and the read is true in
//! the microstep it fires in; the settle phase is no microstep, so a read there is false (Part V §15). Each instant is where a straight
//! line of 1 V per nanosecond passes zero.
#![cfg(unix)]

use piperine_api::{Project, RequestOverrides, Session, Table, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// The crossings read in bodies and guards alone: `x`, `y`, `z`, `w`, `g` and `s` pass zero at 1.25 ns, 2.25 ns and so on. When
/// `HEARD` stands for a crossing at the same instant, its reaction reads each; otherwise the reactions wait for a time past the stop.
const SOURCE: &str = "\
const WANTED: bool = true;
fn crossed(node: Tracked) -> Event { cross(node) }
module Top() {
    signal x: Tracked;
    signal y: Tracked;
    signal z: Tracked;
    signal w: Tracked;
    signal g: Tracked;
    signal s: Tracked;
    signal heard: [Tracked; 5];
    signal seen: [Bit<u8>; 6] = [0; 6];
}
analog for Top {
    potential(x) +> now() * 1.0e9 - 1.25;
    potential(y) +> now() * 1.0e9 - 2.25;
    potential(z) +> now() * 1.0e9 - 3.25;
    potential(w) +> now() * 1.0e9 - 4.25;
    potential(g) +> now() * 1.0e9 - 5.25;
    potential(s) +> now() * 1.0e9 - 6.25;
    potential(heard[0]) +> now() * 1.0e9 - 1.25;
    potential(heard[1]) +> now() * 1.0e9 - 2.25;
    potential(heard[2]) +> now() * 1.0e9 - 3.25;
    potential(heard[3]) +> now() * 1.0e9 - 4.25;
    potential(heard[4]) +> now() * 1.0e9 - 5.25;
}
digital for Top {
    on HEARD(0) { if cross(x) { seen[0] <- 1; } }
    on HEARD(1) { if crossed(y) { seen[1] <- 1; } }
    on HEARD(2) { if WANTED { if cross(z) { seen[2] <- 1; } } }
    on HEARD(3) { for i in 0..2 { if cross(w) { seen[3] <- 1; } } }
    on HEARD(4) && cross(g) { seen[4] <- 1; }
    on settle() { if cross(s) { seen[5] <- 1; } }
}
";

/// A transient of 8 ns over [`SOURCE`] with steps of at most 1 ns.
struct CrossingReads {
    /// The time, then the elements of `seen`, at each point.
    table: Table,
}

impl CrossingReads {
    /// The run where the reactions wait for `heard`, `{}` in it standing for the number of the reaction.
    fn waiting_for(heard: &str) -> CrossingReads {
        let source = (0..5).fold(SOURCE.to_string(), |source, number| source.replace(&format!("HEARD({number})"), &heard.replace("{}", &number.to_string())));
        let directory = tempfile::tempdir().expect("a temporary directory");
        let file = directory.path().join("crossings.msl");
        std::fs::write(&file, source).expect("write the design");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let print = (0..6).map(|element| format!("seen[{element}]")).collect();
        let overrides = RequestOverrides { analysis: Some("transient".into()), top: Some("Top".into()), stop: Some(8e-9), max_step: Some(1e-9), print, ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{}", f.report()));
        CrossingReads { table: session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}")) }
    }

    /// Asserts that a time point stands within 10 fs after each of the six crossings.
    fn assert_located(&self) {
        let times: Vec<f64> = self.table.rows.iter().map(|row| if let TableCell::Real(time) = row[0] { time } else { panic!("a time, found {row:?}") }).collect();
        for wanted in [1.25e-9, 2.25e-9, 3.25e-9, 4.25e-9, 5.25e-9, 6.25e-9] {
            assert!(times.iter().any(|time| (0.0..=1e-14).contains(&(time - wanted))), "a time point at {wanted}: {times:?}");
        }
    }

    /// What `seen` holds at the end.
    fn seen(&self) -> Vec<TableCell> {
        self.table.rows.last().expect("a row")[1..].to_vec()
    }
}

#[test]
fn a_crossing_read_in_a_body_is_located_and_true_in_its_microstep() {
    let run = CrossingReads::waiting_for("cross(heard[{}])");
    run.assert_located();
    // the settle phase is no microstep: the crossing there did not fire
    assert_eq!(run.seen(), [1, 1, 1, 1, 1, 0].map(TableCell::Integer));
}

#[test]
fn a_crossing_only_a_body_reads_is_located_when_no_reaction_runs() {
    let run = CrossingReads::waiting_for("at(20n + {}.0)");
    run.assert_located();
    assert_eq!(run.seen(), [0; 6].map(TableCell::Integer));
}

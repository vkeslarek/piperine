//! What the standard library of §22 does where a case file cannot look: in an analysis at a transient's last instant, in a
//! continued transient, and in the densities and phasors of a small-signal analysis. Expected values are worked from the
//! rules.

use piperine_api::{Project, Record, RecordField, RequestAnalysis, RequestGrid, RequestOverrides, Session, Table, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::sinks::{Ignore, Kept};

/// A design of these tests and what its runs give.
struct LibraryInstantBench;

impl LibraryInstantBench {
    /// A source that records each `init()` and each settled point.
    const INIT: &'static str = "module Top() { signal o: Electrical; }\nanalog for Top { v(o) +> 1.0; }\n\
        digital for Top { on init() { emit(\"init\", v: v(o)); } on settle() { emit(\"settled\", v: v(o)); } }\n";

    /// A timer from 3 ns every 10 ns.
    const TIMER: &'static str = "module Top() { signal o: Electrical; }\nanalog for Top { v(o) +> 1.0; }\n\
        digital for Top { on every(3n, 10n) { emit(\"tick\", v: v(o)); } }\n";

    /// An edge of 20 ns that starts at 10 ns.
    const EDGE: &'static str = "module Top() {\n signal x: Bit<f64> = 0.0;\n signal o: Electrical;\n let y = transition(x, 0.0, 20n, 20n);\n}\n\
        analog for Top { v(o) +> y; }\n\
        digital for Top {\n on at(10n) { x <- 1.0; }\n on at(15n) { emit(\"y\", v: v(o)); }\n on at(25n) { emit(\"y\", v: v(o)); }\n on at(35n) { emit(\"y\", v: v(o)); }\n}\n";

    /// `y[n] = x(n T) + 0.5 y[n-1]`, `T` = 10 ns, over an input of 3 V that is 5 V from 25 ns: H(1) = 2.
    const SAMPLED: &'static str = "module Top() {\n signal a: Electrical;\n signal o: Electrical;\n let y = zi_nd::<1, 1>(v(a), 10n) { num: [1.0], den: [-0.5] };\n}\n\
        analog for Top { v(a) +> if now() < 25n { 3.0 } else { 5.0 }; v(o) +> y; }\n";

    /// A white source of 4e-18 V^2/Hz through `1 / (1 + s tau)` with its corner at 1 kHz.
    const FILTERED_NOISE: &'static str = "module Top() { signal o: Electrical; }\n\
        analog for Top { v(o) +> laplace_nd::<1, 2>(white_noise(4e-18, \"n\")) { num: [1.0], den: [1.0, 1.5915494309189535e-4] }; }\n";

    /// Two integrals of a unit stimulus, the second held by its `reset`.
    const INTEGRALS: &'static str = "module Top() {\n signal a: Electrical;\n signal o: Electrical;\n signal h: Electrical;\n signal clear: Bit = false;\n \
        let y = idt(v(a), Some(0.0));\n let z = idt(v(a), Some(0.0), reset: clear);\n}\n\
        analog for Top { v(a) +> ac_stim(1.0); v(o) +> y; v(h) +> z; }\ndigital for Top { on init() { clear <- true; } }\n";

    /// A `slew` of 1 V/ns over an input that goes up 5 V from 1 ns to 2 ns, with a unit stimulus.
    const SLEW_UP: &'static str = "module Top() {\n signal a: Electrical;\n signal o: Electrical;\n let y = slew(v(a), Some(1G), Some(1G));\n}\n\
        analog for Top { v(a) +> ac_stim(1.0) + if now() < 1n { 0.0 } else if now() < 2n { (now() - 1n) * 5G } else { 5.0 }; v(o) +> y; }\n";

    /// [`LibraryInstantBench::SLEW_UP`] with the input going down.
    const SLEW_DOWN: &'static str = "module Top() {\n signal a: Electrical;\n signal o: Electrical;\n let y = slew(v(a), Some(1G), Some(1G));\n}\n\
        analog for Top { v(a) +> ac_stim(1.0) + if now() < 1n { 5.0 } else if now() < 2n { 5.0 - (now() - 1n) * 5G } else { 0.0 }; v(o) +> y; }\n";

    /// A session over `design` with `overrides`, printing `print`.
    fn open(design: &str, print: &[&str], overrides: RequestOverrides) -> Session {
        let directory = tempfile::tempdir().expect("a directory");
        let file = directory.path().join("bench.msl");
        std::fs::write(&file, design).expect("the design is written");
        let project = Project::file(&file).unwrap_or_else(|failure| panic!("{failure}"));
        let print = print.iter().map(|entry| entry.to_string()).collect();
        let overrides = RequestOverrides { top: Some("Top".into()), print, ..overrides };
        let request = project.request(None, &overrides).unwrap_or_else(|failure| panic!("{failure}"));
        Session::open(&project, &request, &CompileCache::shared().settings()).unwrap_or_else(|failure| panic!("{failure}"))
    }

    /// A transient of `design` to `stop` with steps of at most `max_step`, not yet run.
    fn transient(design: &str, print: &[&str], stop: f64, max_step: f64) -> Session {
        let overrides = RequestOverrides { analysis: Some("transient".into()), stop: Some(stop), max_step: Some(max_step), ..RequestOverrides::default() };
        LibraryInstantBench::open(design, print, overrides)
    }

    /// The run of `session`, its records added to `records`.
    fn run(session: &mut Session, records: &mut Kept) -> Table {
        session.run(records).unwrap_or_else(|failure| panic!("{failure}"))
    }

    /// The analysis at the last instant of `session`, its records added to `records`.
    fn here(session: &mut Session, analysis: RequestAnalysis, records: &mut Kept) -> Table {
        session.analyze_here(analysis, &[], records).unwrap_or_else(|failure| panic!("{failure}"))
    }

    /// Moves the stop of `session` to `stop`.
    fn continue_to(session: &mut Session, stop: f64) {
        session.continue_to(stop).unwrap_or_else(|failure| panic!("{failure}"));
    }

    /// The records of `stream` among `records`.
    fn stream<'records>(records: &'records Kept, stream: &str) -> Vec<&'records Record> {
        records.0.iter().filter(|record| record.stream == stream).collect()
    }

    /// The times of `records`, in picoseconds.
    fn picoseconds(records: &[&Record]) -> Vec<i64> {
        records.iter().map(|record| (record.time.expect("a time") * 1e12).round() as i64).collect()
    }

    /// The real field `v` of `record`.
    fn value(record: &Record) -> f64 {
        match record.fields.iter().find(|(name, _)| name == "v") {
            Some((_, RecordField::Real(value))) => *value,
            other => panic!("a real field `v`, found {other:?}"),
        }
    }

    /// The real in row `row`, column `column`.
    fn real(table: &Table, row: usize, column: usize) -> f64 {
        match table.rows[row][column] {
            TableCell::Real(value) => value,
            ref other => panic!("a real, found {other:?}"),
        }
    }

    /// The `ac` request at 1 kHz alone.
    fn ac() -> RequestAnalysis {
        RequestAnalysis::Ac { from: 1e3, to: 1e3, grid: RequestGrid::Points(1) }
    }

    /// The point of `quantity` of `design` at 1 kHz.
    fn kilohertz(design: &'static str, quantity: &'static str) -> Point<'static> {
        Point::new(design, quantity, Coordinate::Frequency(1e3))
    }
}

#[test]
fn init_does_not_fire_in_an_analysis_at_the_last_instant() {
    // §22.1.6 rule 4
    let mut session = LibraryInstantBench::transient(LibraryInstantBench::INIT, &["o"], 1e-8, 1e-9);
    let mut run = Kept::default();
    LibraryInstantBench::run(&mut session, &mut run);
    assert_eq!(LibraryInstantBench::stream(&run, "init").len(), 1, "the transient fires it once");
    let mut there = Kept::default();
    LibraryInstantBench::here(&mut session, RequestAnalysis::Op, &mut there);
    assert!(!LibraryInstantBench::stream(&there, "settled").is_empty(), "the analysis runs its reactions");
    assert!(LibraryInstantBench::stream(&there, "init").is_empty(), "`init()` fired at the last instant");
}

#[test]
fn every_keeps_its_count_over_a_continuation() {
    // §22.1.7 rule 5: the sequence 3, 13, 23 ns goes on with 33 and 43 ns
    let mut session = LibraryInstantBench::transient(LibraryInstantBench::TIMER, &["o"], 27e-9, 1e-9);
    let mut records = Kept::default();
    LibraryInstantBench::run(&mut session, &mut records);
    LibraryInstantBench::continue_to(&mut session, 50e-9);
    LibraryInstantBench::run(&mut session, &mut records);
    assert_eq!(LibraryInstantBench::picoseconds(&LibraryInstantBench::stream(&records, "tick")), [3_000, 13_000, 23_000, 33_000, 43_000]);
}

#[test]
fn an_edge_in_progress_finishes_in_the_continued_run() {
    // §22.2.11 rule 12: the stop of 20 ns is half way up an edge from 10 to 30 ns, so the output is 0.75 at 25 ns; an edge
    // started again at the old stop would be at 0.625
    let mut session = LibraryInstantBench::transient(LibraryInstantBench::EDGE, &["o"], 20e-9, 1e-9);
    let mut records = Kept::default();
    LibraryInstantBench::run(&mut session, &mut records);
    LibraryInstantBench::continue_to(&mut session, 40e-9);
    LibraryInstantBench::run(&mut session, &mut records);
    let read = LibraryInstantBench::stream(&records, "y");
    assert_eq!(LibraryInstantBench::picoseconds(&read), [15_000, 25_000, 35_000]);
    for (record, (time, wanted)) in read.iter().zip([(15e-9, 0.25), (25e-9, 0.75), (35e-9, 1.0)]) {
        ToleranceContract::TRAN_VOLTAGE.assert(&Point::new("edge", "v(o)", Coordinate::Time(time)), wanted, LibraryInstantBench::value(record));
    }
}

#[test]
fn a_sampled_filter_at_the_last_instant_gives_its_direct_current_gain_and_keeps_its_samples() {
    // §22.2.12, under the table: at 28 ns the samples of 10 and 20 ns left 6 and the input is 5. There the filter is
    // H(1) x = 10 (rule 7), and nothing seeds the samples from it (rule 8), so the sample of 30 ns is 5 + 0.5 * 6 = 8
    let mut session = LibraryInstantBench::transient(LibraryInstantBench::SAMPLED, &["o"], 28e-9, 1e-9);
    let table = LibraryInstantBench::run(&mut session, &mut Kept::default());
    let last = |table: &Table| LibraryInstantBench::real(table, table.rows.len() - 1, 1);
    ToleranceContract::TRAN_VOLTAGE.assert(&Point::new("sampled", "v(o)", Coordinate::Time(28e-9)), 6.0, last(&table));
    let op = LibraryInstantBench::here(&mut session, RequestAnalysis::Op, &mut Kept::default());
    ToleranceContract::DC_VOLTAGE.assert(&Point::new("sampled", "v(o)", Coordinate::OperatingPoint), 10.0, LibraryInstantBench::real(&op, 0, 1));
    LibraryInstantBench::continue_to(&mut session, 33e-9);
    let table = LibraryInstantBench::run(&mut session, &mut Kept::default());
    ToleranceContract::TRAN_VOLTAGE.assert(&Point::new("sampled", "v(o)", Coordinate::Time(33e-9)), 8.0, last(&table));
}

#[test]
fn a_laplace_filter_shapes_the_noise_put_through_it() {
    // §22.2.14 rule 7: a density of 2 nV/sqrt(Hz) times |H(j w)| = 1 / sqrt(1 + (f / 1 kHz)^2)
    let overrides = RequestOverrides { analysis: Some("noise".into()), output: Some("o".into()), from: Some(1e3), to: Some(1e4), per_decade: Some(1), ..RequestOverrides::default() };
    let mut session = LibraryInstantBench::open(LibraryInstantBench::FILTERED_NOISE, &[], overrides);
    let table = session.run(&mut Ignore).unwrap_or_else(|failure| panic!("{failure}"));
    assert_eq!(table.rows.len(), 2);
    for (row, frequency) in [1e3, 1e4].into_iter().enumerate() {
        let wanted = 2e-9 / (1.0 + (frequency / 1e3_f64).powi(2)).sqrt();
        ToleranceContract::NOISE_CLOSED_FORM.assert(&Point::new("filtered noise", "onoise", Coordinate::Frequency(frequency)), wanted, LibraryInstantBench::real(&table, row, 1));
    }
}

#[test]
fn an_integral_is_one_over_j_omega_in_a_sweep_and_silent_while_reset() {
    // §22.2.8, the last column of the table: `x / j w` with `ic`, and nothing while `reset` holds a constant `ic`
    let overrides = RequestOverrides { analysis: Some("ac".into()), from: Some(1e3), to: Some(1e3), points: Some(1), ..RequestOverrides::default() };
    let mut session = LibraryInstantBench::open(LibraryInstantBench::INTEGRALS, &["o", "h"], overrides);
    let table = session.run(&mut Ignore).unwrap_or_else(|failure| panic!("{failure}"));
    let wanted = 1.0 / (2.0 * std::f64::consts::PI * 1e3);
    ToleranceContract::AC_MAGNITUDE.assert(&LibraryInstantBench::kilohertz("integral", "mag(o)"), wanted, LibraryInstantBench::real(&table, 0, 1));
    ToleranceContract::AC_PHASE.assert(&LibraryInstantBench::kilohertz("integral", "phase(o)"), -90.0, LibraryInstantBench::real(&table, 0, 2));
    ToleranceContract::AC_MAGNITUDE.assert(&LibraryInstantBench::kilohertz("integral", "mag(h)"), 0.0, LibraryInstantBench::real(&table, 0, 3));
}

#[test]
fn a_slew_answers_a_small_signal_only_while_it_tracks() {
    // §22.2.10, the last column of the table: at 3 ns the input has moved 5 V and the output 2 V, so the mode is `Up` (or
    // `Down`) and the response is zero; by 8 ns it has caught up and the response is that of the input
    for (name, design) in [("slew up", LibraryInstantBench::SLEW_UP), ("slew down", LibraryInstantBench::SLEW_DOWN)] {
        for (stop, wanted) in [(3e-9, 0.0), (8e-9, 1.0)] {
            let mut session = LibraryInstantBench::transient(design, &["o"], stop, 1e-11);
            LibraryInstantBench::run(&mut session, &mut Kept::default());
            let table = LibraryInstantBench::here(&mut session, LibraryInstantBench::ac(), &mut Kept::default());
            ToleranceContract::AC_MAGNITUDE.assert(&LibraryInstantBench::kilohertz(name, "mag(o)"), wanted, LibraryInstantBench::real(&table, 0, 1));
        }
    }
}

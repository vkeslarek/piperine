//! The waveforms of `std::spice::source` in a transient: each corner is a time point (§17.2 rule 2: a carrier `analog` reads changes
//! there), and the value there is the one the corner is written with, in a train whose corners fall together and in one that began before
//! time 0. Every value is a closed form of the waveform, computed by hand beside its case.

use std::cell::RefCell;
use std::rc::Rc;

use piperine_api::{ApiProject, RequestOverrides, Session, Table, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::sinks::Ignore;

/// How near the time of a row is to the corner it stands on [s]: under the tick of 1 ps.
const SAME_TICK: f64 = 0.5e-12;

/// A design with one voltage source to ground for each of its waveforms, on the nodes `s0`, `s1`, and so on.
struct Sources {
    text: String,
    count: usize,
}

impl Sources {
    /// The design with the waveforms `waveforms`.
    fn new(waveforms: &[&str]) -> Sources {
        let placed: String = waveforms.iter().enumerate().map(|(k, waveform)| format!("    signal s{k}: Electrical;\n    let v{k} = VoltageSource(s{k}, gnd) {{ waveform: {waveform} }};\n")).collect();
        let names = "RandomKind, VoltageSource, amplitude_modulated, exponential, frequency_modulated, piecewise_linear, pulse, sine, transient_random";
        Sources { text: format!("use std::spice::source::{{{names}}};\nmodule Top() {{\n{placed}}}\n"), count: waveforms.len() }
    }

    /// The table of a transient up to `stop` seconds: a row at each time point.
    fn transient(&self, stop: f64) -> Table {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("sources.msl");
        std::fs::write(&file, &self.text).expect("write");
        let print = (0..self.count).map(|k| format!("s{k}")).collect();
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("transient".into()), stop: Some(stop), print, ..RequestOverrides::default() };
        let run = || {
            let project = ApiProject::file(&file)?;
            let spec = project.request(None, &overrides)?;
            Session::open(&project, &spec, &CompileCache::shared().settings())?.run(Rc::new(RefCell::new(Ignore)))
        };
        run().unwrap_or_else(|failure| panic!("{failure}\n{}", self.text))
    }

    /// The number a real cell holds; any other cell panics.
    fn real(cell: &TableCell) -> f64 {
        match cell {
            TableCell::Real(value) => *value,
            other => panic!("a real, found {other:?}"),
        }
    }

    /// The value of the first source at `time`, which a row of `table` stands on.
    fn at_the_corner(&self, table: &Table, time: f64) -> f64 {
        let row = table.rows.iter().find(|row| (Sources::real(&row[0]) - time).abs() < SAME_TICK);
        Sources::real(&row.unwrap_or_else(|| panic!("no time point at the corner {time:e} s\n{}", self.text))[1])
    }

    /// `waveform` has a time point at each time of `corners`, in microseconds, with the value written there.
    fn assert_lands(waveform: &str, stop: f64, corners: &[(f64, f64)]) {
        let sources = Sources::new(&[waveform]);
        let table = sources.transient(stop);
        for (microseconds, wanted) in corners {
            let time = microseconds * 1e-6;
            ToleranceContract::TRAN_VOLTAGE.assert(&Point::new(waveform, "s0", Coordinate::Time(time)), *wanted, sources.at_the_corner(&table, time));
        }
    }
}

#[test]
fn a_piecewise_linear_source_reaches_its_peak() {
    // §17.2 rule 2: the peak is a corner, so it is the 15 V written there and not a value of a line beside it, whether the first corner is at time 0,
    // later, or moved by the delay
    for (waveform, time) in [
        ("piecewise_linear::<3> { points: [(0.0, 0.0), (0.37m, 15.0), (2m, 0.0)] }", 0.37e-3),
        ("piecewise_linear::<3> { points: [(0.1m, 0.0), (0.37m, 15.0), (2m, 0.0)] }", 0.37e-3),
        ("piecewise_linear::<3> { points: [(0.0, 0.0), (0.37m, 15.0), (2m, 0.0)], td: 0.05m }", 0.42e-3),
    ] {
        let sources = Sources::new(&[waveform]);
        let table = sources.transient(2.5e-3);
        let peak = sources.at_the_corner(&table, time);
        assert!((peak - 15.0).abs() < 1e-12, "{waveform}: the peak is {peak}");
        let highest = table.rows.iter().map(|row| Sources::real(&row[1])).fold(f64::NEG_INFINITY, f64::max);
        assert!((highest - 15.0).abs() < 1e-12, "{waveform}: the highest value is {highest}");
    }
}

#[test]
fn a_piecewise_linear_source_lands_on_the_corners_of_each_turn() {
    // §17.2 rule 2: the list of length 3.013 us repeats whole: the turns begin at 3.013, 6.026 and 9.039 us of its clock, 1.5 V 1 us into each, -0.5 V at
    // its end
    let repeated = "points: [(0.0, 0.0), (1u, 1.5), (3.013u, -0.5)], r: Some(0.0)";
    Sources::assert_lands(&format!("piecewise_linear::<3> {{ {repeated} }}"), 8e-6, &[(1.0, 1.5), (3.013, -0.5), (4.013, 1.5), (6.026, -0.5), (7.026, 1.5)]);
    // 7.3 us of its clock are over at time 0: the third turn ends at 9.039 - 7.3 = 1.739 us
    Sources::assert_lands(&format!("piecewise_linear::<3> {{ {repeated}, td: -7.3u }}"), 6e-6, &[(1.739, -0.5), (2.739, 1.5), (4.752, -0.5), (5.752, 1.5)]);
    // time 0 is 2 us into the list, a quarter of the way from 1 V to 3 V
    Sources::assert_lands("piecewise_linear::<3> { points: [(0.0, 0.0), (1u, 1.0), (5u, 3.0)], td: -2u }", 5e-6, &[(0.0, 1.5), (3.0, 3.0), (5.0, 3.0)]);
}

#[test]
fn a_pulse_train_goes_on_through_corners_that_fall_together() {
    // §13 rule 4, §17.2 rule 2: a triangle: no width, and a period with no rest
    Sources::assert_lands("pulse { v1: 0.0, v2: 1.0, tr: 1u, tf: 1u, pw: Some(0.0), per: Some(2u) }", 5.5e-6, &[(1.0, 1.0), (2.0, 0.0), (3.0, 1.0), (4.0, 0.0), (5.0, 1.0)]);
    // a width, and no rest
    Sources::assert_lands("pulse { v1: 0.0, v2: 1.0, tr: 1u, tf: 1u, pw: Some(1u), per: Some(3u) }", 6.5e-6, &[(1.0, 1.0), (2.0, 1.0), (3.0, 0.0), (4.0, 1.0), (5.0, 1.0), (6.0, 0.0)]);
    // the period ends half way down the fall, and the next pulse begins there from `v1`
    Sources::assert_lands("pulse { v1: 0.0, v2: 1.0, tr: 1u, tf: 1u, pw: Some(1u), per: Some(2.5u) }", 5.5e-6, &[(1.0, 1.0), (2.0, 1.0), (2.5, 0.5), (3.5, 1.0), (4.5, 1.0), (5.0, 0.5)]);
    // two triangles, then `v1`
    Sources::assert_lands("pulse { v1: 0.0, v2: 1.0, td: 0.5u, tr: 1u, tf: 1u, pw: Some(0.0), per: Some(2u), np: Some(2) }", 6e-6, &[(0.5, 0.0), (1.5, 1.0), (2.5, 0.0), (3.5, 1.0), (4.5, 0.0), (6.0, 0.0)]);
}

#[test]
fn a_waveform_that_began_before_time_0_is_under_way_at_it() {
    // §13 rule 4: a time already past fires no `at`. 2.5 us into the pulse: half way down its fall; the next begins at 5 - 2.5 us
    Sources::assert_lands("pulse { v1: 0.0, v2: 1.0, td: -2.5u, tr: 1u, tf: 1u, pw: Some(1u), per: Some(5u) }", 6e-6, &[(0.0, 0.5), (0.5, 0.0), (2.5, 0.0), (3.5, 1.0), (4.5, 1.0), (5.5, 0.0)]);
    let sources = Sources::new(&[
        // a quarter of a period of 10 us: sin(pi/2)
        "sine { vo: 0.0, va: 1.0, freq: 100k, td: -2.5u }",
        // (1 - e^-2) - (1 - e^-1)
        "exponential { v1: 0.0, v2: 1.0, td1: -2u, tau1: 1u, td2: -1u, tau2: 1u }",
        // 1 - e^-2
        "exponential { v1: 0.0, v2: 1.0, td1: -2u, tau1: 1u, td2: 1u, tau2: 1u }",
        // no modulation: sin(pi/2)
        "frequency_modulated { vo: 0.0, va: 1.0, fc: 100k, mdi: 0.0, fm: 10k, td: -2.5u }",
        // (1 + 0.5 sin(pi/2)) sin(pi/2)
        "amplitude_modulated { vo: 0.0, vmo: 1.0, vma: 0.5, fm: 100k, fc: 100k, td: -2.5u }",
        // drawn at time 0, as ngspice draws with a delay that is not above 0, and not held at `param2`
        "transient_random { kind: RandomKind::Uniform, ts: 3u, td: -5u }",
    ]);
    let table = sources.transient(4e-6);
    let (first, last) = (&table.rows[0], &table.rows[table.rows.len() - 1]);
    for (k, wanted) in [1.0, (-1.0f64).exp() - (-2.0f64).exp(), 1.0 - (-2.0f64).exp(), 1.0, 1.5].into_iter().enumerate() {
        ToleranceContract::TRAN_VOLTAGE.assert(&Point::new("under way", &format!("s{k}"), Coordinate::Time(0.0)), wanted, Sources::real(&first[1 + k]));
    }
    let (held, drawn) = (Sources::real(&first[6]), Sources::real(&last[6]));
    assert!(held != 0.0 && drawn != 0.0 && held != drawn, "a draw at 0 and one at 3 us: {held}, {drawn}");
}

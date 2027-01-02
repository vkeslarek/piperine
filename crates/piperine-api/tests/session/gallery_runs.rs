//! The transient run of one gallery program: a fence of Appendix D, E or F with the fixtures of its row and a harness
//! of `tests/fixtures/gallery_runs/`, compiled and run as a host runs it, and its table read at chosen instants. Every
//! expected value of the gallery tests is derived in the test that states it.

use std::path::PathBuf;

use piperine_api::{CompositeCell, Failure, Project, RequestOverrides, Session, Table, TableCell};
use piperine_language_fixtures::gallery::GalleryText;
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// The top module every harness declares.
const TOP: &str = "Gallery";

/// The table of one transient, on the grid of its print step.
pub(super) struct GalleryRun {
    /// The signals printed, in the order of the columns after the time.
    signals: Vec<String>,
    /// The step of the grid, in seconds.
    print_step: f64,
    /// The rows: the time, then one cell per signal.
    rows: Vec<Vec<TableCell>>,
}

impl GalleryRun {
    /// The program that runs the fence number `index` of `section`: the fence, the fixtures of its row, then the harness.
    pub(super) fn program(section: &str, index: usize, harness: &str) -> String {
        let fence = GalleryText::galleries().into_iter().filter(|g| g.section == section).nth(index).unwrap_or_else(|| panic!("fence {index} of {section}"));
        let mut text = GalleryText::assemble(&fence.block.text, GalleryText::fixtures_of(section));
        text.push('\n');
        text.push_str(&GalleryRun::harness(harness));
        text
    }

    /// The harness `name` of `tests/fixtures/gallery_runs/`.
    pub(super) fn harness(name: &str) -> String {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/gallery_runs").join(format!("{name}.msl"));
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("harness {name}.msl: {e}"))
    }

    /// `program` run in a transient to `stop` seconds, `signals` sampled every `print_step` seconds.
    pub(super) fn transient(program: &str, stop: f64, print_step: f64, signals: &[&str]) -> GalleryRun {
        let table = GalleryRun::attempt(program, stop, print_step, signals).unwrap_or_else(|failure| panic!("{failure}"));
        let signals: Vec<String> = signals.iter().map(|signal| signal.to_string()).collect();
        assert_eq!(table.columns.len(), signals.len() + 1, "the time and one column per signal: {:?}", table.columns);
        GalleryRun { signals, print_step, rows: table.rows.to_vec() }
    }

    /// The table of that transient of `program`, or why there is none.
    pub(super) fn attempt(program: &str, stop: f64, print_step: f64, signals: &[&str]) -> Result<Table, Failure> {
        let directory = tempfile::tempdir().expect("a temporary directory");
        let file = directory.path().join("gallery.msl");
        std::fs::write(&file, program).expect("write the program");
        let overrides = RequestOverrides {
            analysis: Some("transient".into()),
            top: Some(TOP.into()),
            stop: Some(stop),
            print_step: Some(print_step),
            print: signals.iter().map(|signal| signal.to_string()).collect(),
            ..RequestOverrides::default()
        };
        let project = Project::file(&file)?;
        let spec = project.request(None, &overrides)?;
        Session::open(&project, &spec, &CompileCache::shared().settings())?.run(&mut Ignore)
    }

    /// The cell of `signal` in the row of the grid at `time`.
    fn cell(&self, signal: &str, time: f64) -> &TableCell {
        let column = 1 + self.signals.iter().position(|held| held == signal).unwrap_or_else(|| panic!("`{signal}` is not printed"));
        let row = self
            .rows
            .iter()
            .find(|row| matches!(row[0], TableCell::Real(held) if (held - time).abs() < self.print_step / 4.0))
            .unwrap_or_else(|| panic!("no row at {time:e} s"));
        &row[column]
    }

    /// Each `(time, value)` of `samples` is the real `signal` holds there, within `tolerance`.
    pub(super) fn assert_reals(&self, signal: &str, samples: &[(f64, f64)], tolerance: f64) {
        for &(time, expected) in samples {
            match self.cell(signal, time) {
                TableCell::Real(found) => assert!((found - expected).abs() <= tolerance, "`{signal}` at {time:e} s is {found}, expected {expected}"),
                other => panic!("`{signal}` at {time:e} s is no real: {other:?}"),
            }
        }
    }

    /// Each `(time, value)` of `samples` is the level `signal` holds there.
    pub(super) fn assert_levels(&self, signal: &str, samples: &[(f64, bool)]) {
        for &(time, expected) in samples {
            assert_eq!(self.cell(signal, time), &TableCell::Bool(expected), "`{signal}` at {time:e} s");
        }
    }

    /// Each `(time, value)` of `samples` is the integer `signal` holds there.
    pub(super) fn assert_integers(&self, signal: &str, samples: &[(f64, i128)]) {
        for &(time, expected) in samples {
            assert_eq!(self.cell(signal, time), &TableCell::Integer(expected), "`{signal}` at {time:e} s");
        }
    }

    /// The composite `signal` holds at `time`.
    fn composite(&self, signal: &str, time: f64) -> &CompositeCell {
        match self.cell(signal, time) {
            TableCell::Composite(found) => found,
            other => panic!("`{signal}` at {time:e} s is no composite: {other:?}"),
        }
    }

    /// Each `(time, level, strength)` of `samples` is the `Driven` value `signal` holds there: its `Logic` as the host
    /// writes it and the name of its `Strength`.
    pub(super) fn assert_drives(&self, signal: &str, samples: &[(f64, &str, &str)]) {
        for &(time, level, strength) in samples {
            let CompositeCell::Struct { fields, .. } = self.composite(signal, time) else { panic!("`{signal}` is no `Driven`") };
            let [(_, CompositeCell::Scalar(TableCell::Logic(found))), (_, CompositeCell::Variant { variant, .. })] = fields.as_slice() else {
                panic!("`{signal}` at {time:e} s: {fields:?}")
            };
            assert_eq!((found.as_str(), variant.as_str()), (level, strength), "`{signal}` at {time:e} s");
        }
    }

    /// Each `(time, variant, payload)` of `samples` is the variant `signal` holds there, with its one integer field.
    pub(super) fn assert_variants(&self, signal: &str, samples: &[(f64, &str, Option<i128>)]) {
        for &(time, name, payload) in samples {
            let CompositeCell::Variant { variant, fields, .. } = self.composite(signal, time) else { panic!("`{signal}` is no enum") };
            let held = match fields.as_slice() {
                [] => None,
                [(_, CompositeCell::Scalar(TableCell::Integer(value)))] => Some(*value),
                other => panic!("`{signal}` at {time:e} s: {other:?}"),
            };
            assert_eq!((variant.as_str(), held), (name, payload), "`{signal}` at {time:e} s");
        }
    }
}

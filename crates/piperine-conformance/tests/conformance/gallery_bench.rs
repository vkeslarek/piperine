//! What the walkthroughs of the three galleries share: `GalleryBench`, a gallery program that opens a session for each run made of it, and `GalleryReading`, the
//! table of one run read by column.

use std::path::Path;

use piperine_api::{Failure, Project, RequestOverrides, Session, Table, TableCell};
use piperine_conformance::suite_designs::SuiteDesigns;
use piperine_language_fixtures::gallery::GalleryText;
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::contract::ToleranceContract;
use piperine_parity::sinks::Ignore;

/// The top module of every gallery program.
const TOP: &str = "Gallery";

/// The tick of the digital engine: an instant of a run is a multiple of it.
pub(crate) const TICK: f64 = 1e-15;

/// One gallery program: the fence of a section, the fixtures of its row and a root module that places the model.
pub(crate) struct GalleryBench {
    /// The text of the program.
    program: String,
}

impl GalleryBench {
    /// The fence of `section` with the closure's harness `tests/fixtures/gallery_runs/<name>.msl` of `piperine-api`.
    pub(crate) fn harnessed(section: &str, name: &str) -> GalleryBench {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../piperine-api/tests/fixtures/gallery_runs").join(format!("{name}.msl"));
        let harness = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        GalleryBench::placed(section, &harness)
    }

    /// The fence of `section` with the root modules written in `root`, for a row the closure's harness does not reach.
    pub(crate) fn placed(section: &str, root: &str) -> GalleryBench {
        let fence = GalleryText::galleries().into_iter().find(|gallery| gallery.section == section).unwrap_or_else(|| panic!("a fence of {section}"));
        let mut program = GalleryText::assemble(&fence.block.text, GalleryText::fixtures_of(section));
        program.push('\n');
        program.push_str(root);
        GalleryBench { program }
    }

    /// The program with `source` written before it: a further block or a module its root does not hold.
    pub(crate) fn preceded_by(mut self, source: &str) -> GalleryBench {
        self.program.insert_str(0, source);
        self
    }

    /// The program with `written`, which it holds, replaced by `with`.
    pub(crate) fn replacing(mut self, written: &str, with: &str) -> GalleryBench {
        assert!(self.program.contains(written), "the program writes `{written}`");
        self.program = self.program.replace(written, with);
        self
    }

    /// The session of the program under `overrides`, or why it did not open.
    pub(crate) fn open(&self, overrides: RequestOverrides) -> Result<Session, Failure> {
        let directory = tempfile::tempdir().expect("a temporary directory");
        let file = directory.path().join("gallery.msl");
        std::fs::write(&file, &self.program).expect("write the program");
        let overrides = RequestOverrides { top: Some(TOP.into()), ..overrides };
        let project = Project::file(&file)?;
        let spec = project.request(None, &overrides)?;
        SuiteDesigns::shared().session(&project, &spec, CompileCache::shared())
    }

    /// The table of one run, or why there is none.
    pub(crate) fn attempt(&self, overrides: RequestOverrides) -> Result<Table, Failure> {
        self.open(overrides)?.run(&mut Ignore)
    }

    /// The table of one run that ends.
    pub(crate) fn run(&self, overrides: RequestOverrides) -> GalleryReading {
        let table = self.attempt(overrides).unwrap_or_else(|failure| panic!("{failure}"));
        GalleryReading { table }
    }

    /// The overrides of the analysis `analysis` that prints `signals`.
    pub(crate) fn request(analysis: &str, signals: &[&str]) -> RequestOverrides {
        RequestOverrides { analysis: Some(analysis.into()), print: signals.iter().map(|signal| signal.to_string()).collect(), ..RequestOverrides::default() }
    }

    /// The operating point, with `signals`.
    pub(crate) fn operating_point(&self, signals: &[&str]) -> GalleryReading {
        self.run(GalleryBench::request("op", signals))
    }

    /// A transient to `stop` seconds with `signals`: a row at every accepted step, or on the grid of `print_step`.
    pub(crate) fn transient(&self, stop: f64, print_step: Option<f64>, signals: &[&str]) -> GalleryReading {
        self.run(RequestOverrides { stop: Some(stop), print_step, ..GalleryBench::request("transient", signals) })
    }

    /// A `dc` sweep of the param `sweep` from `from` to `to` by `step`, with `signals`.
    pub(crate) fn sweep(&self, sweep: &str, from: f64, to: f64, step: f64, signals: &[&str]) -> GalleryReading {
        self.run(RequestOverrides { sweep: Some(sweep.into()), from: Some(from), to: Some(to), step: Some(step), ..GalleryBench::request("dc", signals) })
    }

    /// The overrides of a small-signal or noise run from 1 MHz to 100 MHz, one point a decade: 1, 10 and 100 MHz.
    pub(crate) fn frequencies(analysis: &str, signals: &[&str]) -> RequestOverrides {
        RequestOverrides { from: Some(1e6), to: Some(1e8), per_decade: Some(1), ..GalleryBench::request(analysis, signals) }
    }

    /// An `ac` run over 1, 10 and 100 MHz: the columns `freq`, then magnitude and phase (degrees) of each of `signals`.
    pub(crate) fn small_signal(&self, signals: &[&str]) -> GalleryReading {
        self.run(GalleryBench::frequencies("ac", signals))
    }

    /// A `noise` run over 1, 10 and 100 MHz at the node `output`: the columns `freq` and `onoise`.
    pub(crate) fn noise(&self, output: &str) -> GalleryReading {
        self.run(RequestOverrides { output: Some(output.into()), ..GalleryBench::frequencies("noise", &[]) })
    }

    /// Why an analysis that must fail fails: the code and the text.
    pub(crate) fn failure_of(&self, overrides: RequestOverrides) -> (String, String) {
        match self.attempt(overrides) {
            Ok(table) => panic!("a failure, found the table {table:?}"),
            Err(failure) => (failure.code().map(|code| code.as_str().to_string()).unwrap_or_default(), failure.to_string()),
        }
    }
}

/// The table of one gallery run, read by column.
pub(crate) struct GalleryReading {
    /// The table.
    pub(crate) table: Table,
}

impl GalleryReading {
    /// The number of rows.
    pub(crate) fn len(&self) -> usize {
        self.table.rows.len()
    }

    /// The real of `cell`.
    fn real(cell: &TableCell) -> f64 {
        match cell {
            TableCell::Real(value) => *value,
            other => panic!("a real, found {other:?}"),
        }
    }

    /// The cell of row `row` and column `column`, counted from 0; column 0 of a transient is the time.
    pub(crate) fn cell(&self, row: usize, column: usize) -> &TableCell {
        &self.table.rows[row][column]
    }

    /// The real in row `row` of column `column`.
    pub(crate) fn number(&self, row: usize, column: usize) -> f64 {
        GalleryReading::real(self.cell(row, column))
    }

    /// The value an operating point gives the signal printed at place `place` of the print list.
    pub(crate) fn value(&self, place: usize) -> &TableCell {
        self.cell(place, 1)
    }

    /// The real value an operating point gives the signal printed at place `place`.
    pub(crate) fn voltage(&self, place: usize) -> f64 {
        GalleryReading::real(self.value(place))
    }

    /// The times of the rows of a transient.
    pub(crate) fn times(&self) -> Vec<f64> {
        (0..self.len()).map(|row| self.number(row, 0)).collect()
    }

    /// The first row at `time`, or late by no more than `slack`.
    pub(crate) fn row_at(&self, time: f64, slack: f64) -> usize {
        let found = self.times().iter().position(|held| *held >= time - TICK / 2.0 && *held <= time + slack);
        found.unwrap_or_else(|| panic!("no row at {time:e} s: {:?}", self.times()))
    }

    /// Whether no row is within `slack` of `time`.
    pub(crate) fn skips(&self, time: f64, slack: f64) -> bool {
        self.times().iter().all(|held| (held - time).abs() > slack)
    }

    /// The voltage `found` is the voltage `expected`, under the bound of the transient.
    pub(crate) fn assert_voltage(found: f64, expected: f64, what: &str) {
        assert!(ToleranceContract::TRAN_VOLTAGE.holds(expected, found), "{what} is {found}, expected {expected}");
    }
}

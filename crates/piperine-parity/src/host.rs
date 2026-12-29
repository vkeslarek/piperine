//! A twin run the way a user runs it: through the host library's
//! `Session`, with the run keys of `piperine run` (`temp`, `input`, `output`, `wrt`, `period`, ...),
//! so a parity target holds what the run keys do against ngspice and not only what the solver
//! gives a hand-built context.

use std::path::{Path, PathBuf};

use piperine_api::{TableCell, RequestOverrides, Project, Session, Table};
use piperine_transpile::Settings;

use crate::bench::Bench;
use crate::compile_cache::CompileCache;
use crate::sinks::Ignore;

/// One run of a twin through a `Session`.
pub struct HostRun {
    twin: String,
    /// The source the run opens.
    source: PathBuf,
    overrides: RequestOverrides,
}

impl HostRun {
    /// A run of `tests/e2e/twins/<twin>.msl` that takes `analysis`.
    pub fn new(twin: &str, analysis: &str) -> HostRun {
        HostRun::of(&Bench::twin_path(twin), twin, analysis)
    }

    /// A run of the source at `path` that takes `analysis`, reported under `name`.
    pub fn of(path: &Path, name: &str, analysis: &str) -> HostRun {
        HostRun { twin: name.to_string(), source: path.to_path_buf(), overrides: RequestOverrides { analysis: Some(analysis.to_string()), ..RequestOverrides::default() } }
    }

    /// The run keys, given by `set` on the request.
    pub fn keys(mut self, set: impl FnOnce(&mut RequestOverrides)) -> HostRun {
        set(&mut self.overrides);
        self
    }

    /// The table the run gives; a failure panics naming the twin and the failure.
    pub fn table(self) -> Table {
        let fail = |stage: &str, what: &dyn std::fmt::Display| -> ! { panic!("{}: {stage}: {what}", self.twin) };
        let project = Project::file(&self.source).unwrap_or_else(|f| fail("project", &f));
        let spec = project.request(None, &self.overrides).unwrap_or_else(|f| fail("request", &f));
        let mut session = Session::open(&project, &spec, &HostRun::settings()).unwrap_or_else(|f| fail("open", &f));
        session.run(&mut Ignore).unwrap_or_else(|f| fail("run", &f))
    }

    /// The compiler settings of every run of this process: the run's one compile cache under the
    /// target directory, so a test run never writes the user's own cache.
    pub fn settings() -> Settings {
        CompileCache::shared().settings()
    }

    /// The real number of `cell`; any other cell is a failure of the table's shape.
    pub fn real(cell: &TableCell) -> f64 {
        match cell {
            TableCell::Real(value) => *value,
            other => panic!("a real number, found {other:?}"),
        }
    }

    /// The row of `table` whose first cell is the text `key`.
    pub fn row<'t>(table: &'t Table, key: &str) -> &'t [TableCell] {
        table.rows.iter().find(|row| row[0] == TableCell::Text(key.to_string())).unwrap_or_else(|| panic!("no row `{key}` in {table:?}")).as_slice()
    }
}

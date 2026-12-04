//! The seven historical twins through the Rust host, as typed tables at full precision (PYH-07.2): the oracle of the
//! Python host's twin tests. Each twin runs with the request the Python test gives it; the table's columns and every
//! cell (a real as the shortest text that reads back to the same bits, a name as itself) and the number of records are
//! compared to the file `crates/piperine-python/tests/twins_typed/<twin>.typed`. `PIPERINE_BLESS=1` writes the files.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use piperine_api::{ApiProject, Record, RecordSink, RequestOverrides, Session, TableCell};
use piperine_transpile::Settings;

/// Counts the records a run delivers.
#[derive(Default)]
struct Counted(usize);

impl RecordSink for Counted {
    fn record(&mut self, _record: &Record) {
        self.0 += 1;
    }
}

/// One twin: its name and the request the Python test makes of it.
struct Twin {
    name: &'static str,
    overrides: RequestOverrides,
}

impl Twin {
    /// The seven twins with the requests of `piperine-cli/tests/twins.rs`.
    fn all() -> Vec<Twin> {
        let of = |analysis: &str| RequestOverrides { analysis: Some(analysis.to_string()), ..RequestOverrides::default() };
        let print = |signal: &str| vec![signal.to_string()];
        vec![
            Twin { name: "divider", overrides: of("op") },
            Twin { name: "isrc_r", overrides: of("op") },
            Twin { name: "diode_series", overrides: of("op") },
            Twin { name: "diode_iv", overrides: RequestOverrides { sweep: Some("v1.dc".into()), from: Some(-1.0), to: Some(0.8), step: Some(0.05), print: print("i(v1)"), ..of("dc") } },
            Twin { name: "diode_rev", overrides: RequestOverrides { sweep: Some("v1.dc".into()), from: Some(-1.0), to: Some(-20.0), step: Some(-1.0), print: print("i(v1)"), ..of("dc") } },
            Twin { name: "ac_rc", overrides: RequestOverrides { from: Some(1e3), to: Some(10e6), per_decade: Some(10), print: print("out"), ..of("ac") } },
            Twin { name: "tran_rc", overrides: RequestOverrides { stop: Some(10e-6), max_step: Some(1e-8), print_step: Some(1e-7), print: print("out"), ..of("transient") } },
        ]
    }

    /// The directory of the twins' sources.
    fn sources() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/e2e/twins")
    }

    /// The file of the typed oracle.
    fn oracle(&self) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../piperine-python/tests/twins_typed").join(format!("{}.typed", self.name))
    }

    /// The typed table at full precision, then the record count, as the oracle file holds them.
    fn rendered(&self, cache: &Path) -> String {
        let project = ApiProject::file(&Self::sources().join(format!("{}.msl", self.name))).unwrap_or_else(|failure| panic!("{failure}"));
        let spec = project.request(None, &self.overrides).unwrap_or_else(|failure| panic!("{failure}"));
        let mut session = Session::open(&project, &spec, &Settings { rustc: None, cache: cache.to_path_buf() }).unwrap_or_else(|failure| panic!("{failure}"));
        let records = Rc::new(RefCell::new(Counted::default()));
        let table = session.run(records.clone()).unwrap_or_else(|failure| panic!("{failure}"));
        let mut text = table.columns.join("\t") + "\n";
        for row in &table.rows {
            let cells: Vec<String> = row
                .iter()
                .map(|cell| match cell {
                    TableCell::Real(value) => format!("{value:?}"),
                    TableCell::Text(name) => name.clone(),
                    other => panic!("a twin holds only reals and names, not {other:?}"),
                })
                .collect();
            text += &(cells.join("\t") + "\n");
        }
        text + &format!("records\t{}\n", records.borrow().0)
    }
}

#[test]
fn every_twin_table_is_the_typed_oracle_the_python_host_is_held_to() {
    let cache = tempfile::tempdir().expect("a cache directory");
    for twin in Twin::all() {
        let rendered = twin.rendered(cache.path());
        if std::env::var_os("PIPERINE_BLESS").is_some() {
            std::fs::write(twin.oracle(), &rendered).expect("the oracle is written");
        }
        let held = std::fs::read_to_string(twin.oracle()).unwrap_or_else(|error| panic!("{}: {error}", twin.oracle().display()));
        assert_eq!(rendered, held, "the Rust host's typed table of `{}` is the oracle file (PIPERINE_BLESS=1 rewrites it)", twin.name);
    }
}

//! A model written in the test, run as a host runs it: the file, the request and the records and table of the run.

use std::cell::RefCell;
use std::rc::Rc;

use piperine_api::{ApiProject, ApiRecordField, Failure, Record, RequestOverrides, Session, Table, TransientStatistics};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Kept;

/// What one run left.
pub(super) struct SourceOutcome {
    /// The table of the analysis.
    pub(super) table: Table,
    /// Every record, in the order the run delivered them.
    pub(super) records: Vec<Record>,
    /// The counts of a transient.
    pub(super) statistics: Option<TransientStatistics>,
}

impl SourceOutcome {
    /// The run of `source`, whose top is `Top`, under `overrides`.
    pub(super) fn of(source: &str, overrides: RequestOverrides) -> Result<SourceOutcome, Failure> {
        let directory = tempfile::tempdir().expect("a temporary directory");
        let file = directory.path().join("model.msl");
        std::fs::write(&file, source).expect("write the model");
        let overrides = RequestOverrides { top: Some("Top".into()), ..overrides };
        let project = ApiProject::file(&file)?;
        let spec = project.request(None, &overrides)?;
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings())?;
        let kept = Rc::new(RefCell::new(Kept::default()));
        let table = session.run(kept.clone())?;
        let records = kept.borrow().0.clone();
        Ok(SourceOutcome { table, records, statistics: session.statistics().cloned() })
    }

    /// A transient of `source` to `stop` seconds.
    pub(super) fn transient(source: &str, stop: f64) -> Result<SourceOutcome, Failure> {
        let overrides = RequestOverrides { analysis: Some("transient".into()), stop: Some(stop), ..RequestOverrides::default() };
        SourceOutcome::of(source, overrides)
    }

    /// The records of the stream called `stream`, or of the instance streams that end in `.<stream>`, in order.
    pub(super) fn stream(&self, stream: &str) -> Vec<&Record> {
        let suffix = format!(".{stream}");
        self.records.iter().filter(|record| record.stream == stream || record.stream.ends_with(&suffix)).collect()
    }

    /// The times of the records of `stream`, in order.
    pub(super) fn times(&self, stream: &str) -> Vec<f64> {
        self.stream(stream).iter().map(|record| record.time).collect()
    }

    /// The real field `name` of `record`.
    pub(super) fn real(record: &Record, name: &str) -> f64 {
        match record.fields.iter().find(|(field, _)| field == name) {
            Some((_, ApiRecordField::Real(value))) => *value,
            other => panic!("no real field `{name}` in {record:?}: {other:?}"),
        }
    }

    /// The text field `name` of `record`.
    pub(super) fn text(record: &Record, name: &str) -> String {
        match record.fields.iter().find(|(field, _)| field == name) {
            Some((_, ApiRecordField::Text(value))) => value.clone(),
            other => panic!("no text field `{name}` in {record:?}: {other:?}"),
        }
    }
}

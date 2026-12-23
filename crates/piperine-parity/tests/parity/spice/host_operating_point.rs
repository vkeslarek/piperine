//! Scope: the operating point of a twin run as the host runs it, with the operating-point variables it prints and the
//! records its reactions write; the safe-operating-area records of the BSIM and BSIMSOI transistors held to the warnings
//! ngspice-47 prints for the same deck.

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use piperine_api::{ApiProject, ApiRecordField, Record, RequestOverrides, Session, Table, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::sinks::Kept;

/// The operating point of a twin of a matrix run as the host runs it: its table and the records its reactions wrote.
pub(super) struct HostOperatingPoint {
    /// The table of the run: a row per printed value.
    table: Table,
    /// Every record the run delivered, in order.
    records: Vec<Record>,
}

impl HostOperatingPoint {
    /// The operating point of the top `top` of the twin `case` in the directory `matrix`, printing `values` (paths below
    /// the top, an instance's operating-point variable as `m1.<let>`).
    pub(super) fn run(matrix: &Path, case: &str, top: &str, values: &[&str]) -> HostOperatingPoint {
        let path = matrix.join(format!("{case}.msl"));
        let project = ApiProject::file(&path).unwrap_or_else(|failure| panic!("{case}: {failure}"));
        let overrides = RequestOverrides {
            analysis: Some("op".to_string()),
            top: Some(top.to_string()),
            print: values.iter().map(|value| value.to_string()).collect(),
            ..RequestOverrides::default()
        };
        let spec = project.request(None, &overrides).unwrap_or_else(|failure| panic!("{case}: {failure}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|failure| panic!("{case}: {failure}"));
        let kept = Rc::new(RefCell::new(Kept::default()));
        let table = session.run(kept.clone()).unwrap_or_else(|failure| panic!("{case}: {failure}"));
        let records = kept.borrow().0.clone();
        HostOperatingPoint { table, records }
    }

    /// The value of the row `name` (a path from the top, `Top.m1.vth`) of the table.
    pub(super) fn value(&self, name: &str) -> f64 {
        let row = self.table.rows.iter().find(|row| row[0] == TableCell::Text(name.to_string())).unwrap_or_else(|| panic!("no row `{name}` in {:?}", self.table.rows));
        let column = self.table.columns.iter().position(|column| column == "value").expect("a column `value`");
        match &row[column] {
            TableCell::Real(value) => *value,
            other => panic!("`{name}` is no real: {other:?}"),
        }
    }
}

/// One limit of the safe operating area a transistor exceeds: ngspice's message `Instance: <instance> … <quantity>=<voltage>
/// has exceeded <limit_name>=<limit>`, and the record of the stream `over_voltage` the library writes for it.
#[derive(Clone, Copy, Debug)]
pub(super) struct ExceededLimit<'text> {
    /// The instance below the top.
    pub(super) instance: &'text str,
    /// The voltage checked, `vgs`.
    pub(super) quantity: &'text str,
    /// Its value [V].
    pub(super) voltage: f64,
    /// The parameter that limits it, `vgs_max`.
    pub(super) limit_name: &'text str,
    /// Its value [V].
    pub(super) limit: f64,
}

impl<'text> ExceededLimit<'text> {
    /// The same limit exceeded by the opposite voltage, on the transistor of the other polarity.
    pub(super) fn negated(&self) -> ExceededLimit<'text> {
        ExceededLimit { voltage: -self.voltage, ..*self }
    }

    /// The record `record` of an instance below `top`.
    fn read(record: &'text Record, top: &str) -> ExceededLimit<'text> {
        assert_eq!(record.stream, "over_voltage", "the safe operating area has one stream: {record:?}");
        ExceededLimit {
            instance: record.instance.strip_prefix(top).and_then(|below| below.strip_prefix('.')).unwrap_or(&record.instance),
            quantity: Self::text(record, "quantity"),
            voltage: Self::real(record, "voltage"),
            limit_name: Self::text(record, "limit_name"),
            limit: Self::real(record, "limit"),
        }
    }

    /// The real field `field` of `record`.
    fn real(record: &Record, field: &str) -> f64 {
        match record.fields.iter().find(|(name, _)| name == field) {
            Some((_, ApiRecordField::Real(value))) => *value,
            other => panic!("no real `{field}` in {record:?}: {other:?}"),
        }
    }

    /// The text field `field` of `record`.
    fn text(record: &'text Record, field: &str) -> &'text str {
        match record.fields.iter().find(|(name, _)| name == field) {
            Some((_, ApiRecordField::Text(value))) => value,
            other => panic!("no text `{field}` in {record:?}: {other:?}"),
        }
    }

    /// What tells one exceeded limit from another: the instance, the voltage and the parameter that limits it.
    fn key(&self) -> (&'text str, &'text str, &'text str) {
        (self.instance, self.quantity, self.limit_name)
    }

    /// The limits in the order of their keys, one written twice (ngspice prints a message from each of two blocks) once.
    fn ordered(mut limits: Vec<ExceededLimit<'text>>) -> Vec<ExceededLimit<'text>> {
        limits.sort_by_key(ExceededLimit::key);
        limits.dedup_by_key(|limit| limit.key());
        limits
    }

    /// Holds the records of the twin `case` (top `top`) in the directory `matrix` to `wanted`, ngspice's warnings for the
    /// same deck: the same limits and no other, each voltage within the contract and each limit the card's.
    pub(super) fn hold_all(matrix: &Path, case: &str, top: &str, wanted: &[ExceededLimit]) {
        let run = HostOperatingPoint::run(matrix, case, top, &[]);
        let written = ExceededLimit::ordered(run.records.iter().map(|record| ExceededLimit::read(record, top)).collect());
        let wanted = ExceededLimit::ordered(wanted.to_vec());
        let keys = |limits: &[ExceededLimit]| limits.iter().map(|limit| format!("{:?}", limit.key())).collect::<Vec<_>>();
        assert_eq!(keys(&written), keys(&wanted), "{case}: the records are those of ngspice's warnings: {written:?}");
        for (wanted, written) in wanted.iter().zip(&written) {
            let quantity = format!("{} {}", wanted.instance, wanted.quantity);
            ToleranceContract::DC_VOLTAGE.assert(&Point::new(case, &quantity, Coordinate::OperatingPoint), wanted.voltage, written.voltage);
            assert_eq!(written.limit, wanted.limit, "{case}: {quantity}: the limit is the card's `{}`", wanted.limit_name);
        }
    }
}

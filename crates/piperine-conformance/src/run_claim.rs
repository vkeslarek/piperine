//! What a header claims of a run beyond its checks: the value of a cell of the run's table, how many records of a stream the run wrote, and a field of one
//! of them. A real is claimed within a contract of [`ToleranceContract`], by its name: a case writes no tolerance.
//!
//! ```text
//! //! row: 11.1.6: mag(Top.y) at 2.5k is 0.6324555320336759 within AC_MAGNITUDE
//! //! row: 11.1.6: phase(Top.y) at 2.5k is -71.56505117707799 within AC_PHASE
//! //! record: 11/20: trace count 2
//! //! record: 11/20: trace[0].f is 0.0 within FUNCTION_GRID
//! ```

use piperine_api::{Record, RecordField, RenderNumber, Table, TableCell, Verdict};
use piperine_parity::contract::ToleranceContract;

use crate::case_file::CaseRun;

/// What a run gave.
#[derive(Clone, Debug, PartialEq)]
pub struct RunObservation {
    /// The table.
    pub table: Table,
    /// The records of the streams the claims name, in the order written.
    pub records: Vec<Record>,
    /// What its checks say, those of the streams no claim names included.
    pub verdict: Verdict,
}

/// The value a claim gives.
#[derive(Clone, Debug, PartialEq)]
pub enum ClaimValue {
    /// The text a table prints of a value that is no real: `true`, `5`, `Some(4)`.
    Exact(String),
    /// A real within a contract.
    Within {
        /// The value.
        wanted: f64,
        /// The name of the contract, a constant of [`ToleranceContract`].
        name: String,
        /// The contract.
        contract: ToleranceContract,
    },
}

impl ClaimValue {
    /// The contracts a header may name.
    const CONTRACTS: [(&str, ToleranceContract); 11] = [
        ("DC_VOLTAGE", ToleranceContract::DC_VOLTAGE),
        ("DC_CURRENT", ToleranceContract::DC_CURRENT),
        ("AC_MAGNITUDE", ToleranceContract::AC_MAGNITUDE),
        ("AC_PHASE", ToleranceContract::AC_PHASE),
        ("TRAN_VOLTAGE", ToleranceContract::TRAN_VOLTAGE),
        ("TF_RATIO", ToleranceContract::TF_RATIO),
        ("PZ_ROOT", ToleranceContract::PZ_ROOT),
        ("SENSITIVITY", ToleranceContract::SENSITIVITY),
        ("NOISE", ToleranceContract::NOISE),
        ("NOISE_CLOSED_FORM", ToleranceContract::NOISE_CLOSED_FORM),
        ("FUNCTION_GRID", ToleranceContract::FUNCTION_GRID),
    ];

    /// The value written `0.5 within AC_MAGNITUDE`, or `true`.
    fn parse(text: &str) -> Result<ClaimValue, String> {
        let Some((value, name)) = text.split_once(" within ") else { return Ok(ClaimValue::Exact(text.to_string())) };
        let known = || ClaimValue::CONTRACTS.map(|(name, _)| name).join(", ");
        let (name, contract) = ClaimValue::CONTRACTS.into_iter().find(|(known, _)| *known == name).ok_or_else(|| format!("`{name}` is no contract a case may name ({})", known()))?;
        Ok(ClaimValue::Within { wanted: CaseRun::real(value)?, name: name.to_string(), contract })
    }

    /// Whether the value is held as an angle.
    fn is_angle(&self) -> bool {
        matches!(self, ClaimValue::Within { contract, .. } if *contract == ToleranceContract::AC_PHASE)
    }

    /// Whether `cell` is this value; what it is otherwise.
    fn holds(&self, cell: &TableCell) -> Result<(), String> {
        let given = ClaimValue::shown(cell);
        match (self, ClaimValue::real_of(cell)) {
            (ClaimValue::Exact(_), Some(_)) => Err(format!("is the real {given}, which a claim gives within a contract")),
            (ClaimValue::Exact(wanted), None) if *wanted == given => Ok(()),
            (ClaimValue::Within { .. }, None) => Err(format!("is {given}, which is no real")),
            (ClaimValue::Within { wanted, contract, .. }, Some(actual)) if ClaimValue::meets(contract, *wanted, actual) => Ok(()),
            _ => Err(format!("is {given}, not {self}")),
        }
    }

    /// Whether `actual` is `wanted` within `contract`; two angles, in degrees as a table prints them, are compared on the turn where they are nearest.
    fn meets(contract: &ToleranceContract, wanted: f64, actual: f64) -> bool {
        if *contract != ToleranceContract::AC_PHASE {
            return contract.holds(wanted, actual);
        }
        let wanted = wanted.to_radians();
        contract.holds(wanted, ToleranceContract::phase_beside(wanted, actual.to_radians()))
    }

    /// The real a cell holds.
    fn real_of(cell: &TableCell) -> Option<f64> {
        match cell {
            TableCell::Real(value) => Some(*value),
            TableCell::Float(value) => Some(value.nearest_f64()),
            _ => None,
        }
    }

    /// The text of a cell, a real with every digit that tells it from another.
    fn shown(cell: &TableCell) -> String {
        match cell {
            TableCell::Real(value) => format!("{value:e}"),
            other => RenderNumber::text(other),
        }
    }
}

impl std::fmt::Display for ClaimValue {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ClaimValue::Exact(text) => formatter.write_str(text),
            ClaimValue::Within { wanted, name, .. } => write!(formatter, "{wanted:e} within {name}"),
        }
    }
}

/// What a claim is about.
#[derive(Clone, Debug, PartialEq)]
pub enum ClaimSubject {
    /// A cell of the table.
    Row {
        /// The name of its column.
        column: String,
        /// The first cell of its row: the frequency, the swept value or the time; the signal of an operating point, the param of a sensitivity.
        point: String,
        /// Its value.
        value: ClaimValue,
    },
    /// How many records of a stream the run wrote.
    RecordCount {
        /// The stream.
        stream: String,
        /// How many.
        count: usize,
    },
    /// A field of a record.
    RecordField {
        /// The stream.
        stream: String,
        /// The place of the record among those of its stream, from 0.
        place: usize,
        /// The name of the field.
        field: String,
        /// Its value.
        value: ClaimValue,
    },
}

/// A claim of a header: the item it proves, and what the run must have given.
#[derive(Clone, Debug, PartialEq)]
pub struct RunClaim {
    /// The item.
    pub item: String,
    /// What must be so.
    pub subject: ClaimSubject,
}

impl RunClaim {
    /// The claim of a `row:` entry, `11.1.6: mag(Top.y) at 2.5k is 0.6 within AC_MAGNITUDE`.
    pub fn of_row(text: &str) -> Result<RunClaim, String> {
        let fault = || format!("`{text}` is not `<item>: <column> at <point> is <value> [within <contract>]`");
        let (item, claim) = text.split_once(": ").ok_or_else(fault)?;
        let (column, rest) = claim.split_once(" at ").ok_or_else(fault)?;
        let (point, value) = rest.split_once(" is ").ok_or_else(fault)?;
        let (column, value) = (column.trim().to_string(), ClaimValue::parse(value.trim())?);
        if column.starts_with("phase(") != value.is_angle() {
            return Err(format!("`{text}`: a phase is held within AC_PHASE, and nothing else is"));
        }
        Ok(RunClaim { item: item.trim().to_string(), subject: ClaimSubject::Row { column, point: point.trim().to_string(), value } })
    }

    /// The claim of a `record:` entry, `11/20: trace count 2` or `11/20: trace[0].f is 0.0 within FUNCTION_GRID`.
    pub fn of_record(text: &str) -> Result<RunClaim, String> {
        let fault = || format!("`{text}` is not `<item>: <stream> count <number>` or `<item>: <stream>[<place>].<field> is <value> [within <contract>]`");
        let (item, claim) = text.split_once(": ").ok_or_else(fault)?;
        let subject = match claim.split_once(" count ") {
            Some((stream, count)) => ClaimSubject::RecordCount { stream: stream.trim().to_string(), count: count.trim().parse().map_err(|_| fault())? },
            None => RunClaim::field(claim)?.ok_or_else(fault)?,
        };
        if matches!(&subject, ClaimSubject::RecordField { value, .. } if value.is_angle()) {
            return Err(format!("`{text}`: a phase is held within AC_PHASE, and nothing else is"));
        }
        Ok(RunClaim { item: item.trim().to_string(), subject })
    }

    /// The field claimed as `trace[0].f is 0.0 within FUNCTION_GRID`; `None` for a text of another form.
    fn field(claim: &str) -> Result<Option<ClaimSubject>, String> {
        let parts = claim.split_once(" is ").and_then(|(place, value)| {
            let (stream, rest) = place.split_once('[')?;
            let (place, field) = rest.split_once("].")?;
            Some((stream.trim(), place.parse::<usize>().ok()?, field.trim(), value.trim()))
        });
        let Some((stream, place, field, value)) = parts else { return Ok(None) };
        Ok(Some(ClaimSubject::RecordField { stream: stream.to_string(), place, field: field.to_string(), value: ClaimValue::parse(value)? }))
    }

    /// The stream the claim is about, `None` for a claim on the table.
    pub fn stream(&self) -> Option<&str> {
        match &self.subject {
            ClaimSubject::Row { .. } => None,
            ClaimSubject::RecordCount { stream, .. } | ClaimSubject::RecordField { stream, .. } => Some(stream),
        }
    }

    /// What of the claim `run` does not hold; `None` when it does.
    pub fn fault(&self, run: &RunObservation) -> Option<String> {
        let held = match &self.subject {
            ClaimSubject::Row { column, point, value } => RunClaim::row(&run.table, column, point, value),
            ClaimSubject::RecordCount { stream, count } => match RunClaim::of_stream(&run.records, stream).len() {
                given if given == *count => Ok(()),
                given => Err(format!("the run wrote {given} records of `{stream}`, not {count}")),
            },
            ClaimSubject::RecordField { stream, place, field, value } => RunClaim::record(&run.records, stream, *place, field, value),
        };
        held.err().map(|fault| format!("{}: {fault}", self.item))
    }

    /// Whether the cell of `column` in the row at `point` is `value`.
    fn row(table: &Table, column: &str, point: &str, value: &ClaimValue) -> Result<(), String> {
        let cells = RunClaim::row_at(table, point)?;
        let given = value.holds(RunClaim::cell(table, cells, column)?).map_err(|fault| format!("`{column}` at {point} {fault}"));
        if let Some(probe) = column.strip_prefix("phase(") {
            let magnitude = ClaimValue::real_of(RunClaim::cell(table, cells, &format!("mag({probe}"))?).unwrap_or(f64::NAN);
            if !ToleranceContract::phase_applies(magnitude) {
                return Err(format!("`{column}` at {point} is of the magnitude {magnitude:e}, which has no phase"));
            }
        }
        given
    }

    /// The cell of `column` in `cells`, a row of `table`.
    fn cell<'t>(table: &Table, cells: &'t [TableCell], column: &str) -> Result<&'t TableCell, String> {
        let place = table.columns.iter().position(|name| name == column);
        place.and_then(|place| cells.get(place)).ok_or_else(|| format!("the table has no column `{column}` ({})", table.columns.join(", ")))
    }

    /// The one row of `table` whose first cell is `point`.
    fn row_at<'t>(table: &'t Table, point: &str) -> Result<&'t [TableCell], String> {
        let mut rows = table.rows.iter().filter(|row| row.first().is_some_and(|cell| RunClaim::is_at(cell, point)));
        match (rows.next(), rows.count()) {
            (Some(row), 0) => Ok(row),
            (Some(_), more) => Err(format!("{} rows are at {point}", more + 1)),
            (None, _) => {
                let points: Vec<String> = table.rows.iter().filter_map(|row| row.first()).map(ClaimValue::shown).collect();
                Err(format!("no row is at {point} ({})", points.join(", ")))
            }
        }
    }

    /// Whether `cell` is the point `point`: the same number but for the rounding of the grid that made it, or the same text.
    fn is_at(cell: &TableCell, point: &str) -> bool {
        match ClaimValue::real_of(cell) {
            Some(given) => CaseRun::real(point).is_ok_and(|point| ToleranceContract::FUNCTION_GRID.holds(point, given)),
            None => ClaimValue::shown(cell) == point,
        }
    }

    /// The records of `stream`, in the order written.
    fn of_stream<'r>(records: &'r [Record], stream: &str) -> Vec<&'r Record> {
        records.iter().filter(|record| record.stream == stream).collect()
    }

    /// Whether `field` of the record at `place` of `stream` is `value`.
    fn record(records: &[Record], stream: &str, place: usize, field: &str, value: &ClaimValue) -> Result<(), String> {
        let written = RunClaim::of_stream(records, stream);
        let record = written.get(place).ok_or_else(|| format!("the run wrote {} records of `{stream}`: none is `{stream}[{place}]`", written.len()))?;
        let (_, given) = record.fields.iter().find(|(name, _)| name == field).ok_or_else(|| {
            let names: Vec<&str> = record.fields.iter().map(|(name, _)| name.as_str()).collect();
            format!("`{stream}[{place}]` has no field `{field}` ({})", names.join(", "))
        })?;
        value.holds(&RunClaim::cell_of(given)).map_err(|fault| format!("`{stream}[{place}].{field}` {fault}"))
    }

    /// The value of a field as the cell of a table, which has the same kinds.
    fn cell_of(field: &RecordField) -> TableCell {
        match field {
            RecordField::Real(value) => TableCell::Real(*value),
            RecordField::Bool(value) => TableCell::Bool(*value),
            RecordField::Integer(value) => TableCell::Integer(*value),
            RecordField::Float(value) => TableCell::Float(*value),
            RecordField::Wide(value) => TableCell::Wide(value.clone()),
            RecordField::Text(value) | RecordField::Variant(value) => TableCell::Text(value.clone()),
            RecordField::Composite(value) => TableCell::Composite(value.clone()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Judges claims over a run made by hand.
    struct ObservedRun;

    impl ObservedRun {
        /// A sweep of two frequencies, the second with no signal, and three records of two streams.
        fn observed() -> RunObservation {
            let row = |cells: [f64; 3]| cells.map(TableCell::Real).to_vec();
            let columns = ["freq", "mag(Top.y)", "phase(Top.y)"].map(str::to_string).to_vec();
            let rows = [row([2500.0, 0.6324555, -179.999]), row([25000.0, 2.0e-16, -90.0])].into_iter().collect();
            let record = |stream: &str, fields: Vec<(&str, RecordField)>| Record {
                time: Some(0.0),
                point: None,
                microstep: 0,
                instance: "Top".to_string(),
                stream: stream.to_string(),
                fields: fields.into_iter().map(|(name, value)| (name.to_string(), value)).collect(),
                iteration: None,
                analysis: None,
            };
            let records = vec![record("trace", vec![("f", RecordField::Real(0.0))]), record("other", Vec::new()), record("trace", vec![("f", RecordField::Real(5.0)), ("on", RecordField::Bool(true))])];
            RunObservation { table: Table::new(columns, rows), records, verdict: Verdict::new() }
        }

        /// What of the `row:` entry the run does not hold.
        fn row(text: &str) -> Option<String> {
            RunClaim::of_row(text).unwrap_or_else(|fault| panic!("{fault}")).fault(&ObservedRun::observed())
        }

        /// What of the `record:` entry the run does not hold.
        fn record(text: &str) -> Option<String> {
            RunClaim::of_record(text).unwrap_or_else(|fault| panic!("{fault}")).fault(&ObservedRun::observed())
        }
    }

    #[test]
    fn a_row_within_its_contract_holds() {
        assert_eq!(ObservedRun::row("1.1: mag(Top.y) at 2.5k is 0.6324555320336759 within AC_MAGNITUDE"), None);
        assert_eq!(ObservedRun::row("1.1: phase(Top.y) at 2.5k is 180 within AC_PHASE"), None, "the same angle on the other side of the turn");
        assert_eq!(ObservedRun::row("1.1: mag(Top.y) at 25k is 0 within AC_MAGNITUDE"), None);
    }

    #[test]
    fn a_row_that_is_not_as_the_header_says_is_named() {
        assert_eq!(ObservedRun::row("1.1: mag(Top.y) at 2.5k is 0.64 within AC_MAGNITUDE").as_deref(), Some("1.1: `mag(Top.y)` at 2.5k is 6.324555e-1, not 6.4e-1 within AC_MAGNITUDE"));
        assert_eq!(ObservedRun::row("1.1: phase(Top.y) at 2.5k is 179 within AC_PHASE").as_deref(), Some("1.1: `phase(Top.y)` at 2.5k is -1.79999e2, not 1.79e2 within AC_PHASE"));
        assert_eq!(ObservedRun::row("1.1: phase(Top.y) at 25k is -90 within AC_PHASE").as_deref(), Some("1.1: `phase(Top.y)` at 25k is of the magnitude 2e-16, which has no phase"));
        assert_eq!(ObservedRun::row("1.1: mag(Top.y) at 3k is 0.6 within AC_MAGNITUDE").as_deref(), Some("1.1: no row is at 3k (2.5e3, 2.5e4)"));
        assert_eq!(ObservedRun::row("1.1: mag(Top.z) at 2.5k is 0.6 within AC_MAGNITUDE").as_deref(), Some("1.1: the table has no column `mag(Top.z)` (freq, mag(Top.y), phase(Top.y))"));
        assert_eq!(ObservedRun::row("1.1: mag(Top.y) at 2.5k is 0.6324555").as_deref(), Some("1.1: `mag(Top.y)` at 2.5k is the real 6.324555e-1, which a claim gives within a contract"));
    }

    #[test]
    fn two_rows_at_one_point_are_named() {
        let mut run = ObservedRun::observed();
        run.table.rows = [vec![TableCell::Text("Top.n".to_string()), TableCell::Integer(5)], vec![TableCell::Text("Top.n".to_string()), TableCell::Integer(5)]].into_iter().collect();
        run.table.columns = vec!["signal".to_string(), "value".to_string()];
        let claim = RunClaim::of_row("1.1: value at Top.n is 5").expect("a claim");
        assert_eq!(claim.fault(&run).as_deref(), Some("1.1: 2 rows are at Top.n"));
        run.table.rows = [vec![TableCell::Text("Top.n".to_string()), TableCell::Integer(5)]].into_iter().collect();
        assert_eq!(claim.fault(&run), None);
    }

    #[test]
    fn the_records_of_a_stream_hold_as_the_header_says() {
        assert_eq!(ObservedRun::record("1.1: trace count 2"), None);
        assert_eq!(ObservedRun::record("1.1: silent count 0"), None);
        assert_eq!(ObservedRun::record("1.1: trace[1].f is 5 within FUNCTION_GRID"), None);
        assert_eq!(ObservedRun::record("1.1: trace[1].on is true"), None);
    }

    #[test]
    fn a_record_that_is_not_as_the_header_says_is_named() {
        assert_eq!(ObservedRun::record("1.1: trace count 3").as_deref(), Some("1.1: the run wrote 2 records of `trace`, not 3"));
        assert_eq!(ObservedRun::record("1.1: trace[0].f is 5 within FUNCTION_GRID").as_deref(), Some("1.1: `trace[0].f` is 0e0, not 5e0 within FUNCTION_GRID"));
        assert_eq!(ObservedRun::record("1.1: trace[1].on is false").as_deref(), Some("1.1: `trace[1].on` is true, not false"));
        assert_eq!(ObservedRun::record("1.1: trace[1].on is 1 within FUNCTION_GRID").as_deref(), Some("1.1: `trace[1].on` is true, which is no real"));
        assert_eq!(ObservedRun::record("1.1: trace[2].f is 5 within FUNCTION_GRID").as_deref(), Some("1.1: the run wrote 2 records of `trace`: none is `trace[2]`"));
        assert_eq!(ObservedRun::record("1.1: trace[1].g is 5 within FUNCTION_GRID").as_deref(), Some("1.1: `trace[1]` has no field `g` (f, on)"));
    }

    #[test]
    fn a_claim_with_a_fault_is_refused() {
        let row = |text: &str| RunClaim::of_row(text).expect_err("the entry has a fault");
        let record = |text: &str| RunClaim::of_record(text).expect_err("the entry has a fault");
        assert_eq!(row("1.1: Top.y is 5"), "`1.1: Top.y is 5` is not `<item>: <column> at <point> is <value> [within <contract>]`");
        assert!(row("1.1: Top.y at 0 is 5 within 1e-3").starts_with("`1e-3` is no contract a case may name (DC_VOLTAGE, "), "a tolerance is never a number");
        assert!(row("1.1: Top.y at 0 is 5 within STATISTICAL").starts_with("`STATISTICAL` is no contract a case may name"), "it compares no point");
        assert_eq!(row("1.1: Top.y at 0 is high within DC_VOLTAGE"), "`high` is not a number");
        assert_eq!(row("1.1: phase(Top.y) at 1k is 5 within AC_MAGNITUDE"), "`1.1: phase(Top.y) at 1k is 5 within AC_MAGNITUDE`: a phase is held within AC_PHASE, and nothing else is");
        assert_eq!(row("1.1: mag(Top.y) at 1k is 5 within AC_PHASE"), "`1.1: mag(Top.y) at 1k is 5 within AC_PHASE`: a phase is held within AC_PHASE, and nothing else is");
        assert_eq!(record("1.1: trace 2"), "`1.1: trace 2` is not `<item>: <stream> count <number>` or `<item>: <stream>[<place>].<field> is <value> [within <contract>]`");
        assert!(record("1.1: trace count some").starts_with("`1.1: trace count some` is not"));
        assert!(record("1.1: trace[x].f is 5").starts_with("`1.1: trace[x].f is 5` is not"));
    }
}
